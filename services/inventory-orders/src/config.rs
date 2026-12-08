//! Typed configuration, read once at start-up. An invalid value stops the
//! process with a clear error message.

use std::time::Duration;

use axum::http::HeaderValue;

pub struct Config {
    pub port: u16,
    /// Connection string for the isolated PostgreSQL database (`inventory_db`).
    pub database_url: String,
    /// How long a hold lasts, used to compute `expires_at`.
    pub hold_ttl_seconds: i64,
    /// Maximum number of active holds a single customer can own concurrently.
    pub max_holds_per_customer: usize,
    /// Exact origins allowed to call this service with credentials.
    pub cors_origins: Vec<HeaderValue>,
    /// Base URL of the Catalogue service (e.g. `http://localhost:8081`).
    pub catalogue_base_url: String,
    /// TCP connection timeout when calling Catalogue.
    pub catalogue_connect_timeout: Duration,
    /// End-to-end request timeout when calling Catalogue.
    pub catalogue_request_timeout: Duration,
}

impl Config {
    /// Reads `TICKETING_PORT`, `DATABASE_URL`, `TICKETING_HOLD_TTL_SECONDS`,
    /// `TICKETING_HOLD_MAX_PER_CUSTOMER`, `TICKETING_CORS_ORIGINS`,
    /// `CATALOGUE_BASE_URL`, `CATALOGUE_CONNECT_TIMEOUT_MS`, and
    /// `CATALOGUE_REQUEST_TIMEOUT_MS` from the environment
    pub fn from_env() -> Result<Config, String> {
        let port = match std::env::var("TICKETING_PORT") {
            Ok(raw) => raw
                .parse::<u16>()
                .map_err(|_| format!("TICKETING_PORT is not a valid port: {raw:?}"))?,
            Err(_) => 8082,
        };

        let database_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
            "postgres://ticketing:ticketing-dev-secret@localhost:5434/inventory_db".to_string()
        });

        let hold_ttl_seconds = match std::env::var("TICKETING_HOLD_TTL_SECONDS") {
            Ok(raw) => {
                let ttl = raw.parse::<i64>().map_err(|_| {
                    format!("TICKETING_HOLD_TTL_SECONDS is not a number: {raw:?}")
                })?;
                if !(10..=3600).contains(&ttl) {
                    return Err(format!(
                        "TICKETING_HOLD_TTL_SECONDS must be within 10..=3600, got {ttl}"
                    ));
                }
                ttl
            }
            Err(_) => 120,
        };

        let max_holds_per_customer = match std::env::var("TICKETING_HOLD_MAX_PER_CUSTOMER") {
            Ok(raw) => {
                let max = raw.parse::<usize>().map_err(|_| {
                    format!("TICKETING_HOLD_MAX_PER_CUSTOMER is not a number: {raw:?}")
                })?;
                if !(1..=20).contains(&max) {
                    return Err(format!(
                        "TICKETING_HOLD_MAX_PER_CUSTOMER must be within 1..=20, got {max}"
                    ));
                }
                max
            }
            Err(_) => 4,
        };

        let raw = std::env::var("TICKETING_CORS_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173".to_string());
        let mut cors_origins = Vec::new();
        for origin in raw.split(',').map(str::trim).filter(|o| !o.is_empty()) {
            if origin == "*" {
                return Err("TICKETING_CORS_ORIGINS cannot be * with credentials".to_string());
            }
            let value = origin
                .parse::<HeaderValue>()
                .map_err(|_| format!("TICKETING_CORS_ORIGINS has an invalid origin: {origin:?}"))?;
            cors_origins.push(value);
        }
        if cors_origins.is_empty() {
            return Err("TICKETING_CORS_ORIGINS is empty".to_string());
        }

        let catalogue_base_url = std::env::var("CATALOGUE_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:8081".to_string())
            .trim_end_matches('/')
            .to_string();
        if !(catalogue_base_url.starts_with("http://") || catalogue_base_url.starts_with("https://")) {
            return Err(format!(
                "CATALOGUE_BASE_URL must start with http:// or https://, got {catalogue_base_url:?}"
            ));
        }

        let catalogue_connect_timeout = parse_timeout_ms("CATALOGUE_CONNECT_TIMEOUT_MS", 1_000, 100..=10_000)?;
        let catalogue_request_timeout = parse_timeout_ms("CATALOGUE_REQUEST_TIMEOUT_MS", 2_000, 100..=30_000)?;

        Ok(Config {
            port,
            database_url,
            hold_ttl_seconds,
            max_holds_per_customer,
            cors_origins,
            catalogue_base_url,
            catalogue_connect_timeout,
            catalogue_request_timeout,
        })
    }
}

fn parse_timeout_ms(
    var_name: &str,
    default_ms: u64,
    allowed_range: std::ops::RangeInclusive<u64>,
) -> Result<Duration, String> {
    match std::env::var(var_name) {
        Ok(raw) => {
            let ms = raw
                .parse::<u64>()
                .map_err(|_| format!("{var_name} is not a valid number of milliseconds: {raw:?}"))?;
            if !allowed_range.contains(&ms) {
                return Err(format!(
                    "{var_name} must be within {}..={} ms, got {ms}",
                    allowed_range.start(),
                    allowed_range.end()
                ));
            }
            Ok(Duration::from_millis(ms))
        }
        Err(_) => Ok(Duration::from_millis(default_ms)),
    }
}