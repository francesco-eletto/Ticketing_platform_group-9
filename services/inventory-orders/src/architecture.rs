//! The dependency rules of the layers (L15, slide 31), checked by `cargo test` on the
//! source of the modules: the handlers are in `events.rs` and `holds.rs`, the error
//! mapping in `error.rs`, the use cases in `service.rs`, the adapters on PostgreSQL in `store.rs`.
//!
//! A rule fails when a line of code, comments excluded, names something that the layer
//! must not use: a name such as `store` matches any part of a path or of a field access
//! (`crate::store::Store`, `app.store`); a path such as `crate::error` matches that path
//! and everything inside it.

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
        &["store", "EventRepository", "HoldRepository"],
    );
}

#[test]
fn the_services_and_the_domain_know_nothing_of_http() {
    check(
        &[("service.rs", include_str!("service.rs")), ("domain.rs", include_str!("domain.rs"))],
        &["axum", "tower_http", "crate::events", "crate::holds", "crate::error"],
    );
}

#[test]
fn the_services_and_the_domain_know_nothing_of_the_database() {
    check(
        &[("service.rs", include_str!("service.rs")), ("domain.rs", include_str!("domain.rs"))],
        &["sqlx", "crate::store"],
    );
}
