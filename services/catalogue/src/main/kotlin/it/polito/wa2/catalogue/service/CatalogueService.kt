package it.polito.wa2.catalogue.service

import it.polito.wa2.catalogue.config.CatalogueProperties
import it.polito.wa2.catalogue.domain.EventDetails
import it.polito.wa2.catalogue.domain.EventId
import it.polito.wa2.catalogue.domain.EventPage
import org.springframework.stereotype.Service

sealed interface PageResult {
    data class Page(val value: EventPage) : PageResult
    data class LimitOutOfRange(val requested: Int) : PageResult
    data class UnknownCursor(val cursor: String) : PageResult
}

@Service
class CatalogueService(
    private val events: EventRepository,
    private val props: CatalogueProperties
) {
    companion object {
        const val MIN_LIMIT = 1
        const val MAX_LIMIT = 200
    }
    
    fun listEvents(limit: Int?, cursor: String?): PageResult {
        val effectiveLimit = limit ?: props.catalogue.pageSize
        if (effectiveLimit !in MIN_LIMIT..MAX_LIMIT) {
            return PageResult.LimitOutOfRange(effectiveLimit)
        }
        
        val afterId = if (cursor == null) {
            null
        } else {
            val parsed = cursor.toLongOrNull()
            if (parsed == null || parsed <= 0L) {
                return PageResult.UnknownCursor(cursor)
            }
            val eventId = EventId(parsed)
            if (!events.existsById(eventId)) {
                return PageResult.UnknownCursor(cursor)
            }
            eventId
        }
        
        val rows = events.findPage(fetchSize = effectiveLimit + 1, afterId = afterId)
        val pageItems = if (rows.size > effectiveLimit) rows.take(effectiveLimit) else rows
        val nextCursor = if (rows.size > effectiveLimit) pageItems.last().id.toString() else null
        
        return PageResult.Page(
            EventPage(
                items = pageItems,
                nextCursor = nextCursor,
                limit = effectiveLimit
            )
        )
    }
    
    fun getEventDetails(id: EventId): EventDetails? = events.findDetailsById(id)
}