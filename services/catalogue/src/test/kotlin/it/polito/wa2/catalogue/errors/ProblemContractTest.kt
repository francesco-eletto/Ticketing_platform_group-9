package it.polito.wa2.catalogue.errors

import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.Disabled
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.http.MediaType
import org.springframework.test.web.servlet.MockMvc
import org.springframework.test.web.servlet.ResultActions
import org.springframework.test.web.servlet.request.MockHttpServletRequestBuilder
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.delete
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.post
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.content
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.web.context.WebApplicationContext

/**
 * The mapping point, tested through the whole application (L13, slide 19): one test for each
 * class of failure, checking the status, the Content-Type, the members of the problem
 * document, and that nothing of the code leaks into the body (L13, slide 16).
 */
@Disabled("Pending first catalogue endpoint")
@SpringBootTest
class ProblemContractTest(@Autowired context: WebApplicationContext) {

    private val mvc: MockMvc = MockMvcBuilders.webAppContextSetup(context).build()

    private fun problem(request: MockHttpServletRequestBuilder, status: Int, slug: String?): ResultActions {
        val result = mvc.perform(request)
            .andExpect(status().`is`(status))
            .andExpect(content().contentTypeCompatibleWith(MediaType.APPLICATION_PROBLEM_JSON))
            .andExpect(jsonPath("$.status").value(status))
            .andExpect(jsonPath("$.title").isString)
            .andExpect(jsonPath("$.detail").isString)
        if (slug != null) result.andExpect(jsonPath("$.type").value("https://tickets.example.com/problems/$slug"))
        val body = result.andReturn().response.contentAsString
        for (leak in listOf("Exception", "at it.polito", "trace", ".kt:")) {
            assertThat(body).describedAs("the body of a %d", status).doesNotContain(leak)
        }
        return result
    }

    private fun hold(body: String) =
        post("/api/v1/events/4711/holds").contentType(MediaType.APPLICATION_JSON).content(body)

    @Test
    fun `a body that is not JSON is a 400`() {
        problem(hold("""{"seat":"""), 400, "malformed-request")
    }

    @Test
    fun `a query value of the wrong type is a 400`() {
        problem(get("/api/v1/events?limit=abc"), 400, "malformed-request")
    }

    @Test
    fun `an unknown event is a 404`() {
        problem(get("/api/v1/events/9999"), 404, "not-found")
    }

    @Test
    fun `a path that names nothing is a 404`() {
        problem(get("/api/v1/no-such-path"), 404, "not-found")
    }

    @Test
    fun `a method that the path does not support is a 405`() {
        problem(delete("/api/v1/events"), 405, null)
    }

    @Test
    fun `a seat that is not free is a 409`() {
        problem(hold("""{"seat":"A1"}"""), 409, "conflict")
    }

    @Test
    fun `a body that is not sent as JSON is a 415`() {
        problem(post("/api/v1/events/4711/holds").content("""{"seat":"E14"}"""), 415, null)
    }

    @Test
    fun `invalid fields are a 422 that lists them all`() {
        problem(hold("""{"seat":"","customer":"anna"}"""), 422, "validation")
            .andExpect(jsonPath("$.errors.length()").value(2))
            .andExpect(jsonPath("$.errors[0].field").value("customer"))
            .andExpect(jsonPath("$.errors[0].code").value("invalid_format"))
            .andExpect(jsonPath("$.errors[1].field").value("seat"))
            .andExpect(jsonPath("$.errors[1].code").value("required"))
    }

    @Test
    fun `a value refused by a type is a 422 that names its field`() {
        problem(hold("""{"seat":"E014"}"""), 422, "validation")
            .andExpect(jsonPath("$.errors[0].field").value("seat"))
            .andExpect(jsonPath("$.errors[0].code").value("invalid_format"))
    }

    @Test
    fun `a value that the service cannot process is a 422`() {
        problem(get("/api/v1/events?limit=0"), 422, "validation")
    }
}
