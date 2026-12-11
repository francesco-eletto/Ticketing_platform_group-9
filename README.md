# Ticketing platform - Group9
Implementing a multi-services ticketing platform

## Remote resources:
* Architectural Overview: https://docs.google.com/document/d/1uA-oUCr_dEw63BgsRJScMfuBQPmLvL0Bx_E9iSB-il0/edit?usp=sharing
* API Contracts and Data Architecture: https://docs.google.com/document/d/1FZpXHLWt3d8BN3E0zJ3zfPD-uro0eYro4nAL-lDvujw/edit?usp=sharing
* Data Structure: https://docs.google.com/document/d/10FAcSEY8-E4KZP435TUxfQ9Q6dL8dGm5X9qd730sWeM/edit?usp=sharing

## Milestone 3 — Feature End-to-End

Per la Milestone 3 implementiamo un flusso end-to-end completo che attraversa i due stack tecnologici: **Catalogue** (Kotlin/Spring Boot) e **Inventory & Orders** (Rust/Axum).

### Scenario E2E (M3): Prenotazione Posto (Seat Hold)

> **Prerequisito M3:** la creazione dinamica degli eventi (`POST /api/v1/events`) è rimandata alla milestone successiva. Per la M3 si assumono eventi, settori, prezzi e posti già presenti nei rispettivi database (caricati in locale tramite `compose/seed/` e creati per singolo caso nei test automatici).

1. **Richiesta di Hold (`Inventory & Orders` — Rust/Axum):**
   Il customer invia `POST /api/v1/holds` indicando evento, posto e dati cliente.
2. **Validazione Sincrona Cross-Stack (`Inventory & Orders` → `Catalogue`):**
   `Inventory & Orders` interroga `GET /api/v1/events/{id_event}` su `Catalogue` (`reqwest` con timeout espliciti di connect e read) per verificare che l'evento esista, sia pubblicabile/prenotabile e recuperare settori e prezzi.
   - `404` o evento non prenotabile → errore **RFC 9457** (`404` / `409` / `422`).
   - Timeout o `5xx` di `Catalogue` → errore **RFC 9457** (`503` / `504`).
3. **Acquisizione Atomica Anti-Overselling (`Inventory & Orders`):**
   In una singola transazione su `inventory_db`, il servizio controlla il limite per customer, aggiorna il posto `FREE → HELD` e registra l'`Hold` con TTL. Il vincolo `UNIQUE` su PostgreSQL garantisce che sotto concorrenza sullo stesso posto passi una sola richiesta (`201 Created`) e tutte le altre ricevano `409 Conflict`.
4. **Consultazione, Rilascio e Scadenza:**
   `GET` / `DELETE /api/v1/holds/{hold_id}` e sweeper periodico per liberare i posti degli hold scaduti (`HELD → FREE`).

```text
[Prerequisito: eventi e posti pre-caricati via seed su catalogue_db e inventory_db]

Customer                       Inventory & Orders (:8082)           Catalogue (:8081)
   |  POST /api/v1/holds                  |                                 |
   |------------------------------------->|                                 |
   |                                      |  GET /api/v1/events/{id_event}  |
   |                                      |-------------------------------->| (reqwest + timeout)
   |                                      |  200 OK (stato, settori, prezzi)|
   |                                      |<--------------------------------|
   |                                      | TX su inventory_db:             |
   |                                      | FREE -> HELD + UNIQUE           |
   |  201 Created (o 409 Conflict)        |                                 |
   |<-------------------------------------|                                 |
```

### Microservizio `Catalogue`

Microservizio in sola lettura sviluppato in **Kotlin 2.3 / Spring Boot 4.1 (JDK 21)** con persistenza su **PostgreSQL 18**. Gestisce il catalogo pubblico degli eventi, le location (*venues*), la configurazione dei settori e i listini prezzi.

### Architettura interna (Ports & Adapters)

Il servizio adotta un'architettura esagonale verificata automaticamente a tempo di build tramite **ArchUnit** (`ArchitectureTest`):

* **`domain` (`Domain.kt`)**: modelli immutabili di dominio (`EventSummary`, `EventDetails`, `EventPage`, `SectorPrice`, `Money`) e *inline value classes* (`EventId`, `SectorId`), privi di dipendenze da framework web o database.
* **`service` (`Ports.kt`, `CatalogueService.kt`)**: logica applicativa per la paginazione *keyset* (`limit` in `1..200`, cursore basato su `id_event`) e il recupero del dettaglio evento. Comunica con l'esterno esclusivamente tramite l'interfaccia `EventRepository`.
* **`store` (`JdbcEventRepository.kt`)**: adapter di persistenza basato su **`JdbcClient`** con query SQL esplicite e proiezioni dirette sui tipi di dominio (nessun ORM/lazy loading, zero rischio di query $N+1$).
* **`events` (`EventApi.kt`)**: controller REST (`EventController`) e DTO di trasporto (*wire types*) allineati allo schema JSON di `openapi_catalogue.yml` (identificativi serializzati come stringhe, importi monetari formattati con precisione decimale fissa a due cifre, gestione esplicita di campi opzionali e `next_cursor: null`).
* **`errors` (`Problems.kt`)**: gestione centralizzata degli errori (`@RestControllerAdvice`) conforme allo standard **RFC 9457** (`application/problem+json`), con prevenzione della fuga di stack trace o dettagli interni.
* **`config` (`CatalogueProperties.kt`, `CorsConfig.kt`)**: binding tipizzato e validazione *fail-fast* all'avvio (`@ConfigurationProperties`, `@Validated`) per dimensione pagina di default e origini CORS consentite.

### Database e Migrazioni (`catalogue_db`)

Lo schema è gestito tramite **Flyway** (`src/main/resources/db/migration/V1__init.sql`) e comprende 5 tabelle:

* `venues`: anagrafica e capienza massima delle location.
* `seatingplans`: configurazioni di sala associate a una venue.
* `sectors`: settori e relative capienze per ciascun *seating plan*.
* `events`: eventi con orario locale (`local_start_time`), fuso orario IANA (`venue_tz`), stato (`PUBLISHED`, `AVAILABLE`, `SOLDOUT`, `CONCLUDED`) e timestamp UTC opzionale di apertura vendite (`release_timestamp`).
* `pricetiers`: prezzi in centesimi interi (`price`, `currency`) associati alla coppia `(id_event, id_sector)`.

### API REST esposte

Prefisso base: `/api/v1` (porta di default `8081`).

| Metodo | Endpoint | Descrizione | Codici HTTP |
| :--- | :--- | :--- | :--- |
| `GET` | `/api/v1/events` | Restituisce l'elenco paginato degli eventi (`cursor`, `limit` 1..200). | `200`, `400`, `422`, `500` |
| `GET` | `/api/v1/events/{id_event}` | Restituisce i dettagli completi di un evento, la venue e i settori con i rispettivi prezzi. | `200`, `400`, `404`, `500` |

### Esecuzione e Test

```bash
# Avvio del servizio in locale (richiede PostgreSQL attivo con catalogue_db)
./gradlew :services:catalogue:bootRun

# Esecuzione dell'intera suite di test (ArchUnit, Unit Test, Contract Test e Integration Test su Testcontainers)
./gradlew :services:catalogue:test

