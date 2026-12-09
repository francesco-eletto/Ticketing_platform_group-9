package it.polito.wa2.catalogue.service

import it.polito.wa2.catalogue.domain.EventDetails
import it.polito.wa2.catalogue.domain.EventId
import it.polito.wa2.catalogue.domain.EventSummary

interface EventRepository {
    fun existsById(id: EventId): Boolean
    fun findPage(fetchSize: Int, afterId: EventId?): List<EventSummary>
    fun findDetailsById(id: EventId): EventDetails?
}