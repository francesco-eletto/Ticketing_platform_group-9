package it.polito.wa2.catalogue.errors

import it.polito.wa2.catalogue.TestcontainersConfig
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.Disabled
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.context.annotation.Import
import org.springframework.http.MediaType
import org.springframework.test.web.servlet.MockMvc
import org.springframework.test.web.servlet.ResultActions
import org.springframework.test.web.servlet.request.MockHttpServletRequestBuilder
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.delete
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.content
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.web.context.WebApplicationContext

/**
 * RFC 9457 Problem Details contract tests through the Spring MVC stack.
 * Ensures every failure class returns `application/problem+json` without leaking stack traces.
 */
@SpringBootTest
@Import(TestcontainersConfig::class)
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
    fun `a value that the service cannot process is a 422`() {
        problem(get("/api/v1/events?limit=0"), 422, "validation")
    }
}