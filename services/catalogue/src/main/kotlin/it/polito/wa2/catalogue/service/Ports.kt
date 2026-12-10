package it.polito.wa2.catalogue.service

import it.polito.wa2.catalogue.domain.EventDetails
import it.polito.wa2.catalogue.domain.EventId
import it.polito.wa2.catalogue.domain.EventSummary


interface EventRepository {

    /**
     * Used to validate that a client-supplied pagination `cursor` refers to a real event before querying the next page
     */
    fun existsById(id: EventId): Boolean

    /**
     * Fetches a slice of events ordered by ascending `id_event` for keyset pagination (Cursor-based Pagination)
     *
     * @param fetchSize Maximum number of rows to retrieve. The service passes `limit + 1`
     *                  so it can detect whether another page exists without a separate `COUNT(*)` query.
     * @param afterId   This is teh cursor - ID of the last event on the previous page. If it is null, it means we are requesting the first page,
     *                  If it contains an ID, it means we want to retrieve the next page
     */
    fun findPage(fetchSize: Int, afterId: EventId?): List<EventSummary>

    /**
     * Loads the full details of a single event (including venue info and priced sectors),
     * or returns `null` if no event matches id.
     */
    fun findDetailsById(id: EventId): EventDetails?
}