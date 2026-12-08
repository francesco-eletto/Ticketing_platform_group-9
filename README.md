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