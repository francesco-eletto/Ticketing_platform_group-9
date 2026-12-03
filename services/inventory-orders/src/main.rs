mod config;
mod domain;
mod error;
mod holds;
mod service;
mod store;

#[cfg(test)]
mod architecture;
#[cfg(test)]
mod contract_tests;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{HeaderValue, Method, header};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower_http::cors::CorsLayer;

use service::{HoldRepository, HoldService};

/// What every handler can reach through `State`.
pub struct AppState {
    pub holds: HoldService
}

#[tokio::main]
async fn main() {
    // .env is a development convenience; real deployments set the environment.
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    // Configuration errors stop the process here, with a message.
    let cfg = match config::Config::from_env() {
        Ok(cfg) => cfg,
        Err(msg) => {
            eprintln!("configuration error: {msg}");
            std::process::exit(1);
        }
    };

    // The connections to PostgreSQL, shared by all requests: ten, all opened at
    // start-up, as the pool of Spring Boot does.
    let pool = match PgPoolOptions::new()
        .max_connections(10)
        .min_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&cfg.database_url)
        .await
    {
        Ok(pool) => pool,
        Err(e) => {
            eprintln!("cannot connect to the database: {e}");
            eprintln!("is the course stack running? (handout, section 2)");
            std::process::exit(1);
        }
    };

    // The migrations that the database does not have yet, in the order of their versions
    if let Err(e) = store::migrator().run(&pool).await {
        eprintln!("the migrations failed: {}", store::migration_failure(&e));
        std::process::exit(1);
    }
    match store::schema_version(&pool).await {
        Ok(version) => tracing::info!("migrations checked, the database is at version {version}"),
        Err(e) => tracing::warn!("cannot read the version of the database: {e}"),
    }

    let app_state = app_state(&cfg, pool);

    // A second entry point of HoldService: every 5 seconds, it expires
    // the holds whose time is over.
    let sweeper = app_state.clone();
    tokio::spawn(async move {
        let mut every = tokio::time::interval(Duration::from_secs(5));
        loop {
            every.tick().await;
            match sweeper.holds.expire_due().await {
                Ok(0) => {}
                Ok(expired) => tracing::info!("expired {expired} holds"),
                // The database is not reachable, or it has no table holds yet: try again later.
                Err(e) => tracing::warn!("could not expire the holds: {e:?}"),
            }
        }
    });

    let app = router(app_state, cfg.cors_origins.clone());

    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], cfg.port));
    let listener = tokio::net::TcpListener::bind(addr).await.expect("bind failed");
    tracing::info!("listening on http://{addr}");
    axum::serve(listener, app).await.expect("server failed");
}


/// Builds the application services backed by PostgreSQL adapters.
fn app_state(cfg: &config::Config, pool: PgPool) -> Arc<AppState> {
    let holds: Arc<dyn HoldRepository> = Arc::new(store::PgHolds::new(pool));
    Arc::new(AppState {
        holds: HoldService::new(
            holds,
            Arc::new(service::SystemClock),
            cfg.hold_ttl_seconds,
            cfg.max_holds_per_customer,
        ),
    })
}

/// The routes of the contract, with CORS for the client in spa/.
fn router(app_state: Arc<AppState>, cors_origins: Vec<HeaderValue>) -> Router {
    // CORS for the client in spa/. The page is served from another origin and
    // calls this service, so the browser reads a response only if the service
    // allows that origin. By default a script can read only a few response
    // headers: expose_headers adds Location and ETag to them.
    let cors = CorsLayer::new()
        .allow_origin(cors_origins)
        .allow_methods([Method::GET, Method::POST])
        .allow_headers([header::CONTENT_TYPE])
        .expose_headers([header::LOCATION, header::ETAG])
        .allow_credentials(true);

    Router::new()
        .route("/api/v1/events/{id}/holds", post(holds::create_hold))
        .route("/api/v1/holds/{hold_id}", get(holds::get_hold).delete(holds::release_hold))
        .route("/health", get(health))
        .fallback(error::no_route)
        .method_not_allowed_fallback(error::wrong_method)
        .layer(cors)
        .with_state(app_state)
}

/// Same `status` field as Spring Actuator's /actuator/health.
async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "UP" }))
}
