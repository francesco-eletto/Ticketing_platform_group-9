package it.polito.wa2.catalogue.events

import it.polito.wa2.catalogue.TestcontainersConfig
import org.junit.jupiter.api.BeforeEach
import org.junit.jupiter.api.Test
import org.springframework.beans.factory.annotation.Autowired
import org.springframework.boot.test.context.SpringBootTest
import org.springframework.context.annotation.Import
import org.springframework.http.MediaType
import org.springframework.jdbc.core.simple.JdbcClient
import org.springframework.test.web.servlet.MockMvc
import org.springframework.test.web.servlet.request.MockMvcRequestBuilders.get
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.content
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.jsonPath
import org.springframework.test.web.servlet.result.MockMvcResultMatchers.status
import org.springframework.test.web.servlet.setup.MockMvcBuilders
import org.springframework.web.context.WebApplicationContext

@SpringBootTest
@Import(TestcontainersConfig::class)
class EventApiIntegrationTest(
    @Autowired context: WebApplicationContext,
    @Autowired private val jdbc: JdbcClient,
) {

    private val mvc: MockMvc = MockMvcBuilders.webAppContextSetup(context).build()

    @BeforeEach
    fun resetAndSeedDatabase() {
        jdbc.sql("TRUNCATE TABLE pricetiers, events, sectors, seatingplans, venues RESTART IDENTITY CASCADE")
            .update()

        jdbc.sql(
            """
            INSERT INTO venues (id_venue, name, address, max_capacity)
            VALUES (1, 'Stadio Olimpico Grande Torino', 'Via Filadelfia 96, 10134 Torino TO, Italy', 28000)
            """.trimIndent(),
        ).update()

        jdbc.sql(
            """
            INSERT INTO seatingplans (id_seatingplan, id_venue, name)
            VALUES (10, 1, 'Configurazione Concerto')
            """.trimIndent(),
        ).update()

        jdbc.sql(
            """
            INSERT INTO sectors (id_sector, id_seatingplan, sector_label, capacity) VALUES
                (101, 10, 'Parterre in piedi', 5000),
                (102, 10, 'Tribuna numerata', 2500)
            """.trimIndent(),
        ).update()

        jdbc.sql(
            """
            INSERT INTO events (id_event, name, id_seatingplan, local_start_time, venue_tz, thumbnail_path, release_timestamp, status) VALUES
                (4711, 'Concerto Rock Live', 10, '2026-12-15 21:00:00', 'Europe/Rome', '/images/events/rock_live_4711.jpg', '2026-06-15 10:00:00+00', 'AVAILABLE'),
                (4712, 'Spettacolo Teatrale - Amleto', 10, '2026-12-20 20:30:00', 'Europe/Rome', '/images/events/amleto_4712.jpg', NULL, 'AVAILABLE'),
                (4713, 'Festival Elettronica 2027', 10, '2027-05-10 18:00:00', 'Europe/Rome', '/images/events/electro_4713.jpg', '2027-01-15 10:00:00+00', 'PUBLISHED')
            """.trimIndent(),
        ).update()

        jdbc.sql(
            """
            INSERT INTO pricetiers (id_pricetier, id_event, id_sector, price, currency) VALUES
                (1, 4711, 101, 4550, 'EUR'),
                (2, 4711, 102, 7500, 'EUR'),
                (3, 4712, 101, 3500, 'EUR')
            """.trimIndent(),
        ).update()
    }

    @Test
    fun `GET events paginates using keyset cursor and returns null cursor on final page`() {
        mvc.perform(get("/api/v1/events?limit=2"))
            .andExpect(status().isOk)
            .andExpect(content().contentTypeCompatibleWith(MediaType.APPLICATION_JSON))
            .andExpect(jsonPath("$.items.length()").value(2))
            .andExpect(jsonPath("$.items[0].id_event").value("4711"))
            .andExpect(jsonPath("$.items[0].name").value("Concerto Rock Live"))
            .andExpect(jsonPath("$.items[0].local_start_time").value("2026-12-15T21:00:00"))
            .andExpect(jsonPath("$.items[1].id_event").value("4712"))
            .andExpect(jsonPath("$.next_cursor").value("4712"))
            .andExpect(jsonPath("$.limit").value(2))

        mvc.perform(get("/api/v1/events?limit=2&cursor=4712"))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.items.length()").value(1))
            .andExpect(jsonPath("$.items[0].id_event").value("4713"))
            .andExpect(jsonPath("$.next_cursor").isEmpty)
            .andExpect(jsonPath("$.limit").value(2))
    }

    @Test
    fun `GET event details returns venue, sectors with decimal prices and optional release_timestamp`() {
        mvc.perform(get("/api/v1/events/4711"))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.id_event").value("4711"))
            .andExpect(jsonPath("$.venue_name").value("Stadio Olimpico Grande Torino"))
            .andExpect(jsonPath("$.venue_address").value("Via Filadelfia 96, 10134 Torino TO, Italy"))
            .andExpect(jsonPath("$.release_timestamp").value("2026-06-15T10:00:00Z"))
            .andExpect(jsonPath("$.sectors.length()").value(2))
            .andExpect(jsonPath("$.sectors[0].id_sector").value("101"))
            .andExpect(jsonPath("$.sectors[0].sector_label").value("Parterre in piedi"))
            .andExpect(jsonPath("$.sectors[0].capacity").value(5000))
            .andExpect(jsonPath("$.sectors[0].price.amount").value("45.50"))
            .andExpect(jsonPath("$.sectors[0].price.currency").value("EUR"))
            .andExpect(jsonPath("$.sectors[1].price.amount").value("75.00"))

        mvc.perform(get("/api/v1/events/4712"))
            .andExpect(status().isOk)
            .andExpect(jsonPath("$.id_event").value("4712"))
            .andExpect(jsonPath("$.release_timestamp").doesNotExist())
    }
}