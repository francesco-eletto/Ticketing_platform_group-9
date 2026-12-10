package it.polito.wa2.catalogue.store

import it.polito.wa2.catalogue.domain.EventDetails
import it.polito.wa2.catalogue.domain.EventId
import it.polito.wa2.catalogue.domain.EventStatus
import it.polito.wa2.catalogue.domain.EventSummary
import it.polito.wa2.catalogue.domain.Money
import it.polito.wa2.catalogue.domain.SectorId
import it.polito.wa2.catalogue.domain.SectorPrice
import it.polito.wa2.catalogue.service.EventRepository
import org.springframework.jdbc.core.simple.JdbcClient
import org.springframework.stereotype.Repository
import java.sql.ResultSet
import java.time.Instant
import java.time.LocalDateTime

@Repository
class JdbcEventRepository(
    private val jdbc: JdbcClient
) : EventRepository {

    override fun existsById(id: EventId): Boolean =
        jdbc.sql("SELECT 1 FROM events WHERE id_event = :id")
            .param("id", id.value)
            .query(Int::class.java)
            .optional()
            .isPresent

    override fun findPage(fetchSize: Int, afterId: EventId?): List<EventSummary> {
        val sql = if (afterId == null) {
            """
            SELECT id_event, name, local_start_time, venue_tz, thumbnail_path
            FROM events
            ORDER BY id_event ASC
            LIMIT :fetchSize
            """.trimIndent()
        } else {
            """
            SELECT id_event, name, local_start_time, venue_tz, thumbnail_path
            FROM events
            WHERE id_event > :afterId
            ORDER BY id_event ASC
            LIMIT :fetchSize
            """.trimIndent()
        }

        val statement = jdbc.sql(sql).param("fetchSize", fetchSize)
        if (afterId != null) {
            statement.param("afterId", afterId.value)
        }
        return statement.query(::mapSummary).list()
    }

    override fun findDetailsById(id: EventId): EventDetails? {
        val header = jdbc.sql(
            """
            SELECT e.id_event,
                   e.name,
                   e.local_start_time,
                   e.venue_tz,
                   v.name AS venue_name,
                   v.address AS venue_address,
                   e.thumbnail_path,
                   e.release_timestamp,
                   e.status
            FROM events e
            JOIN seatingplans sp ON sp.id_seatingplan = e.id_seatingplan
            JOIN venues v ON v.id_venue = sp.id_venue
            WHERE e.id_event = :id
            """.trimIndent(),
        )
            .param("id", id.value)
            .query(::mapEventHeader)
            .optional()
            .orElse(null)
            ?: return null

        val sectors = jdbc.sql(
            """
            SELECT s.id_sector,
                   s.sector_label,
                   s.capacity,
                   pt.price,
                   pt.currency
            FROM pricetiers pt
            JOIN sectors s ON s.id_sector = pt.id_sector
            WHERE pt.id_event = :id
            ORDER BY s.id_sector ASC
            """.trimIndent(),
        )
            .param("id", id.value)
            .query(::mapSectorPrice)
            .list()

        return EventDetails(
            id = header.id,
            name = header.name,
            localStartTime = header.localStartTime,
            venueTz = header.venueTz,
            venueName = header.venueName,
            venueAddress = header.venueAddress,
            thumbnailPath = header.thumbnailPath,
            sectors = sectors,
            releaseTimestamp = header.releaseTimestamp,
            status = header.status,
        )
    }
    
    private fun mapSummary(rs: ResultSet, @Suppress("UNUSED_PARAMETER") rowNum: Int): EventSummary =
        EventSummary(
            id = EventId(rs.getLong("id_event")),
            name = rs.getString("name"),
            localStartTime = rs.getObject("local_start_time", LocalDateTime::class.java),
            venueTz = rs.getString("venue_tz"),
            thumbnailPath = rs.getString("thumbnail_path")    
        )
        
    private fun mapEventHeader(rs: ResultSet, @Suppress("UNUSED_PARAMETER") rowNum: Int): EventHeaderRow =
        EventHeaderRow(
            id = EventId(rs.getLong("id_event")),
            name = rs.getString("name"),
            localStartTime = rs.getObject("local_start_time", LocalDateTime::class.java),
            venueTz = rs.getString("venue_tz"),
            venueName = rs.getString("venue_name"),
            venueAddress = rs.getString("venue_address"),
            thumbnailPath = rs.getString("thumbnail_path"),
            releaseTimestamp = rs.getTimestamp("release_timestamp")?.toInstant(),
            status = EventStatus.valueOf(rs.getString("status")),
        )

    private fun mapSectorPrice(rs: ResultSet, @Suppress("UNUSED_PARAMETER") rowNum: Int): SectorPrice =
        SectorPrice(
            id = SectorId(rs.getLong("id_sector")),
            label = rs.getString("sector_label"),
            capacity = rs.getInt("capacity"),
            price = Money(
                amountCents = rs.getInt("price"),
                currency = rs.getString("currency").trim(),
            ),
        )

    private data class EventHeaderRow(
        val id: EventId,
        val name: String,
        val localStartTime: LocalDateTime,
        val venueTz: String,
        val venueName: String,
        val venueAddress: String,
        val thumbnailPath: String,
        val releaseTimestamp: Instant?,
        val status: EventStatus,
    )
}