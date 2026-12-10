package it.polito.wa2.catalogue.events

import com.fasterxml.jackson.annotation.JsonInclude
import com.fasterxml.jackson.annotation.JsonProperty
import it.polito.wa2.catalogue.domain.EventDetails
import it.polito.wa2.catalogue.domain.EventId
import it.polito.wa2.catalogue.domain.EventPage
import it.polito.wa2.catalogue.domain.EventSummary
import it.polito.wa2.catalogue.domain.Money
import it.polito.wa2.catalogue.domain.SectorPrice
import it.polito.wa2.catalogue.errors.FieldProblem
import it.polito.wa2.catalogue.errors.InvalidFieldException
import it.polito.wa2.catalogue.errors.NotFoundException
import it.polito.wa2.catalogue.service.CatalogueService
import it.polito.wa2.catalogue.service.PageResult
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController
import java.time.format.DateTimeFormatter

private val LOCAL_DATE_TIME_FORMATTER: DateTimeFormatter =
    DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss")
    
@RestController
@RequestMapping("/api/v1/events")
class EventController(
    private val catalogue: CatalogueService
) {
    
    @GetMapping
    fun listEvents(
        @RequestParam(required = false) cursor: String?,
        @RequestParam(required = false) limit: Int?,
    ): EventListResponseDto = 
        when (val result = catalogue.listEvents(limit = limit, cursor = cursor)) {
            is PageResult.Page -> EventListResponseDto.from(result.value)
            is PageResult.LimitOutOfRange -> throw InvalidFieldException(
                FieldProblem(
                    field = "cursor",
                    code = "invalid_cursor",
                    detail = "Must be between ${CatalogueService.MIN_LIMIT} and ${CatalogueService.MAX_LIMIT}"
                )
            )
            is PageResult.UnknownCursor -> throw InvalidFieldException(
                FieldProblem(
                    field = "cursor",
                    code = "invalid_cursor",
                    detail = "Cursor '${result.cursor}' does not identify a known event"
                )
            )
        }
        
    @GetMapping("/{id_event}")
    fun getEventDetails(
        @PathVariable("id_event") idEvent: Long
    ): EventDetailsDto {
        if (idEvent <= 0L) {
            throw NotFoundException("Event with ID $idEvent not found in the catalogue")
        }
        val details = catalogue.getEventDetails(EventId(idEvent))
            ?: throw NotFoundException("Event with ID $idEvent not found in the catalogue")
        return EventDetailsDto.from(details)
    }
    
}

data class MoneyDto(
    val amount: String,
    val currency: String
) {
    companion object {
        fun from(money: Money): MoneyDto =
            MoneyDto(
                amount = money.formattedAmount(),
                currency = money.currency
            )
    }
}

data class SectorPriceDto(
    @JsonProperty("id_sector")
    val idSector: String,
    @JsonProperty("sector_label")
    val sectorLabel: String,
    val capacity: Int,
    val price: MoneyDto
) {
    companion object {
        fun from(sector: SectorPrice): SectorPriceDto =
            SectorPriceDto(
                idSector = sector.id.toString(),
                sectorLabel = sector.label,
                capacity = sector.capacity,
                price = MoneyDto.from(sector.price)
            )
    }
}

data class EventSummaryDto(
    @JsonProperty("id_event")
    val idEvent: String,
    val name: String,
    @JsonProperty("local_start_time")
    val localStartTime: String,
    @JsonProperty("venue_tz")
    val venueTz: String,
    @JsonProperty("thumbnail_path")
    val thumbnailPath: String
) {
    companion object {
        fun from(event: EventSummary): EventSummaryDto =
            EventSummaryDto(
                idEvent = event.id.toString(),
                name = event.name,
                localStartTime = event.localStartTime.format(LOCAL_DATE_TIME_FORMATTER),
                venueTz = event.venueTz,
                thumbnailPath = event.thumbnailPath,
            )
    }
}

data class EventListResponseDto(
    val items: List<EventSummaryDto>,
    @JsonProperty("next_cursor")
    @JsonInclude(JsonInclude.Include.ALWAYS)
    val nextCursor: String?,
    val limit: Int
) {
    companion object {
        fun from(page: EventPage): EventListResponseDto =
            EventListResponseDto(
                items = page.items.map(EventSummaryDto::from),
                nextCursor = page.nextCursor,
                limit = page.limit,
            )
    }
}

data class EventDetailsDto(
    @JsonProperty("id_event")
    val idEvent: String,
    val name: String,
    @JsonProperty("local_start_time")
    val localStartTime: String,
    @JsonProperty("venue_tz")
    val venueTz: String,
    @JsonProperty("venue_name")
    val venueName: String,
    @JsonProperty("venue_address")
    val venueAddress: String,
    @JsonProperty("thumbnail_path")
    val thumbnailPath: String,
    val sectors: List<SectorPriceDto>,
    @JsonProperty("release_timestamp")
    @JsonInclude(JsonInclude.Include.NON_NULL)
    val releaseTimestamp: String?,
) {
    companion object {
        fun from(details: EventDetails): EventDetailsDto =
            EventDetailsDto(
                idEvent = details.id.toString(),
                name = details.name,
                localStartTime = details.localStartTime.format(LOCAL_DATE_TIME_FORMATTER),
                venueTz = details.venueTz,
                venueName = details.venueName,
                venueAddress = details.venueAddress,
                thumbnailPath = details.thumbnailPath,
                sectors = details.sectors.map(SectorPriceDto::from),
                releaseTimestamp = details.releaseTimestamp?.let(DateTimeFormatter.ISO_INSTANT::format),
            )
    }
}