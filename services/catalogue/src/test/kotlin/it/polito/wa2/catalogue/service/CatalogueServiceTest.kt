package it.polito.wa2.catalogue.service

import it.polito.wa2.catalogue.config.CatalogueProperties
import it.polito.wa2.catalogue.domain.EventDetails
import it.polito.wa2.catalogue.domain.EventId
import it.polito.wa2.catalogue.domain.EventStatus
import it.polito.wa2.catalogue.domain.EventSummary
import it.polito.wa2.catalogue.domain.Money
import it.polito.wa2.catalogue.domain.SectorId
import it.polito.wa2.catalogue.domain.SectorPrice
import org.assertj.core.api.Assertions.assertThat
import org.junit.jupiter.api.Test
import java.time.Instant
import java.time.LocalDateTime

class CatalogueServiceTest {

    private val defaultProps = CatalogueProperties(
        catalogue = CatalogueProperties.Catalogue(pageSize = 2),
        cors = CatalogueProperties.Cors(allowedOrigins = listOf("http://localhost:5173")),
    )

    private fun sampleEvent(id: Long, releaseTimestamp: Instant? = null): EventDetails =
        EventDetails(
            id = EventId(id),
            name = "Evento $id",
            localStartTime = LocalDateTime.of(2026, 12, 15, 21, 0),
            venueTz = "Europe/Rome",
            venueName = "Stadio Olimpico",
            venueAddress = "Via Filadelfia 96, Torino",
            thumbnailPath = "/images/events/$id.jpg",
            sectors = listOf(
                SectorPrice(
                    id = SectorId(100 + id),
                    label = "Parterre",
                    capacity = 1000,
                    price = Money(amountCents = 4550, currency = "EUR"),
                ),
            ),
            releaseTimestamp = releaseTimestamp,
            status = EventStatus.AVAILABLE,
        )

    @Test
    fun `money formats integer cents to exact two-decimal string`() {
        assertThat(Money(4550, "EUR").formattedAmount()).isEqualTo("45.50")
        assertThat(Money(7500, "EUR").formattedAmount()).isEqualTo("75.00")
        assertThat(Money(5, "EUR").formattedAmount()).isEqualTo("0.05")
        assertThat(Money(0, "EUR").formattedAmount()).isEqualTo("0.00")
    }

    @Test
    fun `listEvents uses configured default page size and emits nextCursor when more items exist`() {
        val repo = FakeEventRepository(listOf(sampleEvent(10), sampleEvent(20), sampleEvent(30)))
        val service = CatalogueService(repo, defaultProps)

        val result = service.listEvents(limit = null, cursor = null)

        assertThat(result).isInstanceOf(PageResult.Page::class.java)
        val page = (result as PageResult.Page).value
        assertThat(page.limit).isEqualTo(2)
        assertThat(page.items.map { it.id.value }).containsExactly(10L, 20L)
        assertThat(page.nextCursor).isEqualTo("20")
    }

    @Test
    fun `listEvents resumes after cursor and returns null nextCursor on the last page`() {
        val repo = FakeEventRepository(listOf(sampleEvent(10), sampleEvent(20), sampleEvent(30)))
        val service = CatalogueService(repo, defaultProps)

        val result = service.listEvents(limit = 5, cursor = "20")

        assertThat(result).isInstanceOf(PageResult.Page::class.java)
        val page = (result as PageResult.Page).value
        assertThat(page.limit).isEqualTo(5)
        assertThat(page.items.map { it.id.value }).containsExactly(30L)
        assertThat(page.nextCursor).isNull()
    }

    @Test
    fun `listEvents rejects limit outside 1 to 200 range`() {
        val service = CatalogueService(FakeEventRepository(emptyList()), defaultProps)

        assertThat(service.listEvents(limit = 0, cursor = null))
            .isEqualTo(PageResult.LimitOutOfRange(0))
        assertThat(service.listEvents(limit = -3, cursor = null))
            .isEqualTo(PageResult.LimitOutOfRange(-3))
        assertThat(service.listEvents(limit = 201, cursor = null))
            .isEqualTo(PageResult.LimitOutOfRange(201))
    }

    @Test
    fun `listEvents rejects non-numeric, non-positive or unknown cursor`() {
        val repo = FakeEventRepository(listOf(sampleEvent(10)))
        val service = CatalogueService(repo, defaultProps)

        assertThat(service.listEvents(limit = 10, cursor = "abc"))
            .isEqualTo(PageResult.UnknownCursor("abc"))
        assertThat(service.listEvents(limit = 10, cursor = "0"))
            .isEqualTo(PageResult.UnknownCursor("0"))
        assertThat(service.listEvents(limit = 10, cursor = "999"))
            .isEqualTo(PageResult.UnknownCursor("999"))
    }

    @Test
    fun `getEventDetails returns details when present and null when missing`() {
        val event = sampleEvent(4711, Instant.parse("2026-06-15T10:00:00Z"))
        val service = CatalogueService(FakeEventRepository(listOf(event)), defaultProps)

        assertThat(service.getEventDetails(EventId(4711))).isEqualTo(event)
        assertThat(service.getEventDetails(EventId(9999))).isNull()
    }
}

private class FakeEventRepository(
    events: List<EventDetails>,
) : EventRepository {

    private val byId = events.associateBy { it.id }

    override fun existsById(id: EventId): Boolean =
        byId.containsKey(id)

    override fun findPage(fetchSize: Int, afterId: EventId?): List<EventSummary> =
        byId.values
            .sortedBy { it.id.value }
            .filter { afterId == null || it.id.value > afterId.value }
            .take(fetchSize)
            .map {
                EventSummary(
                    id = it.id,
                    name = it.name,
                    localStartTime = it.localStartTime,
                    venueTz = it.venueTz,
                    thumbnailPath = it.thumbnailPath,
                )
            }

    override fun findDetailsById(id: EventId): EventDetails? =
        byId[id]
}