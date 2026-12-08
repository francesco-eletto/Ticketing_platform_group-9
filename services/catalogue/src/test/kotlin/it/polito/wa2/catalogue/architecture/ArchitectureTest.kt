package it.polito.wa2.catalogue.architecture

import com.tngtech.archunit.core.importer.ClassFileImporter
import com.tngtech.archunit.core.importer.ImportOption
import com.tngtech.archunit.lang.syntax.ArchRuleDefinition.noClasses
import org.junit.jupiter.api.Test

class ArchitectureTest {

    private val classes = ClassFileImporter()
        .withImportOption(ImportOption.DoNotIncludeTests())
        .importPackages("it.polito.wa2.catalogue")

    @Test
    fun `the handlers reach the data only through the services`() {
        noClasses()
            .that().resideInAnyPackage("..events..", "..venues..", "..errors..")
            .should().dependOnClassesThat().resideInAnyPackage("..store..")
            .allowEmptyShould(true)
            .check(classes)
    }

    @Test
    fun `the services and the domain know nothing of HTTP`() {
        noClasses()
            .that().resideInAnyPackage("..service..", "..domain..")
            .should().dependOnClassesThat().resideInAnyPackage(
                "org.springframework.web..",
                "org.springframework.http..",
                "jakarta.servlet..",
                "..events..",
                "..venues..",
                "..errors..",
            )
            .allowEmptyShould(true)
            .check(classes)
    }

    @Test
    fun `the services and the domain know nothing of the database`() {
        noClasses()
            .that().resideInAnyPackage("..service..", "..domain..")
            .should().dependOnClassesThat().resideInAnyPackage(
                "org.springframework.jdbc..",
                "java.sql..",
                "..store..",
            )
            .allowEmptyShould(true)
            .check(classes)
    }
}