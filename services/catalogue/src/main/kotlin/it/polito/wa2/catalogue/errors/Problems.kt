package it.polito.wa2.catalogue.errors

import org.springframework.dao.DataAccessException
import org.springframework.http.HttpHeaders
import org.springframework.http.HttpStatus
import org.springframework.http.HttpStatusCode
import org.springframework.http.ProblemDetail
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.MethodArgumentNotValidException
import org.springframework.web.bind.annotation.ExceptionHandler
import org.springframework.web.bind.annotation.RestControllerAdvice
import org.springframework.web.context.request.WebRequest
import org.springframework.web.servlet.mvc.method.annotation.ResponseEntityExceptionHandler
import java.net.URI

/** A failure detected by a handler. The handler throws it; [ProblemHandler] answers it. */
sealed class ApiException(val status: HttpStatus, message: String) : RuntimeException(message)

class NotFoundException(message: String) : ApiException(HttpStatus.NOT_FOUND, message)
class ConflictException(message: String) : ApiException(HttpStatus.CONFLICT, message)
class InvalidValueException(message: String) : ApiException(HttpStatus.UNPROCESSABLE_CONTENT, message)

/** One value of the request that a type refused: a 422 whose `errors` names the field. */
class InvalidFieldException(val problem: FieldProblem) :
    ApiException(HttpStatus.UNPROCESSABLE_CONTENT, "invalid fields: ${problem.field}")

/** One entry of the member `errors` of a 422 (L16, slide 12). */
data class FieldProblem(val field: String, val code: String, val detail: String)

/** Builds the value of a field with [parse]; a refused value becomes an [InvalidFieldException]. */
fun <T> parseField(field: String, parse: () -> T): T =
    try {
        parse()
    } catch (e: IllegalArgumentException) {
        throw InvalidFieldException(FieldProblem(field, "invalid_format", e.message ?: "is not valid"))
    }

/** The stable code of each constraint of Bean Validation used by the request bodies. */
private fun codeOf(constraint: String?): String = when (constraint) {
    "NotBlank", "NotNull" -> "required"
    "Size" -> "too_long"
    else -> "invalid_format"
}

private fun ProblemDetail.withErrors(errors: List<FieldProblem>): ProblemDetail = apply {
    detail = "invalid fields: " + errors.map { it.field }.distinct().joinToString(", ")
    setProperty("errors", errors)
}

/** The problem types of the contract: one per status class of the policy table. */
fun ProblemDetail.classify(status: HttpStatusCode): ProblemDetail = apply {
    val (slug, name) = when (status.value()) {
        400 -> "malformed-request" to "Malformed request"
        404 -> "not-found" to "Not found"
        409 -> "conflict" to "Conflict"
        422 -> "validation" to "Validation failed"
        else -> null to null
    }
    if (slug != null) {
        type = URI.create("https://tickets.example.com/problems/$slug")
        title = name
    }
}

/**
 * The single mapping point. The failures of the handlers arrive as [ApiException];
 * those detected by Spring MVC before a handler runs (unreadable body, wrong type,
 * unknown path, unsupported method or media type) arrive through the methods of
 * [ResponseEntityExceptionHandler], which all end in [createResponseEntity].
 */
@RestControllerAdvice
class ProblemHandler : ResponseEntityExceptionHandler() {

    @ExceptionHandler(ApiException::class)
    fun onApiException(ex: ApiException): ProblemDetail {
        val problem = ProblemDetail.forStatusAndDetail(ex.status, ex.message ?: ex.status.reasonPhrase).classify(ex.status)
        return if (ex is InvalidFieldException) problem.withErrors(listOf(ex.problem)) else problem
    }

    /** The database refused a statement, or could not be reached: a 500, with the cause in the log only. */
    @ExceptionHandler(DataAccessException::class)
    fun onDataAccessException(ex: DataAccessException): ProblemDetail {
        logger.error("the database could not complete the request", ex)
        return ProblemDetail.forStatusAndDetail(HttpStatus.INTERNAL_SERVER_ERROR, "the database could not complete the request")
    }

    /** Bean Validation on a @Valid body: every violation, in one 422. */
    override fun handleMethodArgumentNotValid(
        ex: MethodArgumentNotValidException,
        headers: HttpHeaders,
        status: HttpStatusCode,
        request: WebRequest,
    ): ResponseEntity<Any>? {
        val errors = ex.fieldErrors
            .map { FieldProblem(it.field, codeOf(it.code), it.defaultMessage ?: "is not valid") }
            .sortedWith(compareBy({ it.field }, { it.code }))
        val problem = ProblemDetail.forStatus(HttpStatus.UNPROCESSABLE_CONTENT).withErrors(errors)
        return createResponseEntity(problem, headers, HttpStatus.UNPROCESSABLE_CONTENT, request)
    }

    override fun createResponseEntity(
        body: Any?,
        headers: HttpHeaders,
        statusCode: HttpStatusCode,
        request: WebRequest,
    ): ResponseEntity<Any> {
        val problem = (body as? ProblemDetail ?: ProblemDetail.forStatus(statusCode)).classify(statusCode)
        return ResponseEntity(problem, headers, statusCode)
    }
}
