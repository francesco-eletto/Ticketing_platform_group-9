package it.polito.wa2.catalogue.config

import jakarta.validation.Valid
import jakarta.validation.constraints.Min
import jakarta.validation.constraints.NotEmpty
import org.springframework.boot.context.properties.ConfigurationProperties
import org.springframework.validation.annotation.Validated

@ConfigurationProperties(prefix = "ticketing")
@Validated
data class CatalogueProperties(
    @field:Valid val catalogue: Catalogue,
    @field:Valid val cors: Cors,
) {
    data class Catalogue(
        @field:Min(1) val pageSize: Int,
    )

    data class Cors(
        @field:NotEmpty val allowedOrigins: List<String>,
    )
}