//! Architectural dependency rules between layers, verified by `cargo test`:
//! - HTTP handlers live in `holds.rs` and error mapping in `error.rs`
//! - Domain types and use cases live in `domain.rs` and `service.rs`
//! - PostgreSQL adapters live in `store.rs` and the outbound Catalogue HTTP client in `catalogue_client.rs`
//!
//! A rule fails when a line of code (excluding comments) references a forbidden module or type.

fn check(files: &[(&str, &str)], forbidden: &[&str]) {
    let mut violations = Vec::new();
    for (file, source) in files {
        for (number, line) in source.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            let words = code.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'));
            for word in words.map(|w| w.trim_matches(':')) {
                let hit = forbidden.iter().find(|name| {
                    if name.contains("::") {
                        word == **name || word.starts_with(&format!("{name}::"))
                    } else {
                        word.split("::").any(|part| part == **name)
                    }
                });
                if let Some(name) = hit {
                    violations.push(format!("{file}, line {}, uses `{name}`: {}", number + 1, line.trim()));
                    break;
                }
            }
        }
    }
    assert!(violations.is_empty(), "the rule is broken by these lines:\n{}", violations.join("\n"));
}

#[test]
fn the_handlers_reach_the_data_only_through_the_services() {
    check(
        &[
            ("holds.rs", include_str!("holds.rs")),
            ("error.rs", include_str!("error.rs")),
        ],
        &["store", "HoldRepository", "catalogue_client", "CatalogueClient", "reqwest"],
    );
}

#[test]
fn the_services_and_the_domain_know_nothing_of_http() {
    check(
        &[("service.rs", include_str!("service.rs")), ("domain.rs", include_str!("domain.rs"))],
        &[
            "axum",
            "tower_http",
            "reqwest",
            "crate::holds",
            "crate::error",
            "crate::catalogue_client",
        ],
    );
}

#[test]
fn the_services_and_the_domain_know_nothing_of_the_database() {
    check(
        &[("service.rs", include_str!("service.rs")), ("domain.rs", include_str!("domain.rs"))],
        &["sqlx", "crate::store"],
    );
}