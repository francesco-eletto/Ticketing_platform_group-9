package it.polito.wa2.catalogue.domain

import java.math.BigDecimal
import java.time.Instant
import java.time.LocalDateTime

@JvmInline
value class EventId(val value: Long) {
    override fun toString(): String = value.toString()
}

@JvmInline
value class SectorId(val value: Long) {
    override fun toString(): String = value.toString()
}

enum class EventStatus {
    PUBLISHED,
    AVAILABLE,
    SOLDOUT,
    CONCLUDED
}

data class Money(
    val amountCents: Int,
    val currency: String
) {
    fun formattedAmount(): String = BigDecimal.valueOf(amountCents.toLong(), 2).toPlainString()
}

data class EventSummary(
    val id: EventId,
    val name: String,
    val localStartTime: LocalDateTime,
    val venueTz: String,
    val thumbnailPath: String
)

data class SectorPrice(
    val id: SectorId,
    val label: String,
    val capacity: Int,
    val price: Money
)

data class EventDetails(
    val id: EventId,
    val name: String,
    val localStartTime: LocalDateTime,
    val venueTz: String,
    val venueName: String,
    val venueAddress: String,
    val thumbnailPath: String,
    val sectors: List<SectorPrice>,
    val releaseTimestamp: Instant?,
    val status: EventStatus
)

data class EventPage(
    val items: List<EventSummary>,
    val nextCursor: String?,
    val limit: Int
)