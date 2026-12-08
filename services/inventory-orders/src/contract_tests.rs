//! RFC 9457 Problem Details contract tests on the Axum router.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

/// Builds the router with a lazy pool (no live DB required for routing/validation tests).
fn app() -> axum::Router {
    let _ = dotenvy::dotenv();
    let cfg = crate::config::Config::from_env().expect("valid test configuration");
    let pool = PgPoolOptions::new()
        .connect_lazy(&cfg.database_url)
        .expect("valid database URL");
    let state = crate::app_state(&cfg, pool);
    crate::router(state, cfg.cors_origins)
}

/// Sends one request and verifies that the response is an RFC 9457 problem document
/// without leaking internal code details.
async fn problem(method: &str, uri: &str, json: Option<&str>, status: u16, slug: Option<&str>) -> Value {
    let mut request = Request::builder().method(method).uri(uri);
    if json.is_some() {
        request = request.header(header::CONTENT_TYPE, "application/json");
    }
    let body = Body::from(json.unwrap_or("").to_string());
    let response = app().oneshot(request.body(body).unwrap()).await.unwrap();
    assert_eq!(response.status(), StatusCode::from_u16(status).unwrap(), "{method} {uri}");
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/problem+json", "{method} {uri}");
    let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    for leak in ["panicked", ".rs:", "src/", "backtrace"] {
        assert!(!text.contains(leak), "{method} {uri} leaks {leak:?}: {text}");
    }
    let document: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(document["status"], status, "{text}");
    assert!(document["title"].is_string() && document["detail"].is_string(), "{text}");
    if let Some(slug) = slug {
        assert_eq!(document["type"], format!("https://tickets.example.com/problems/{slug}"), "{text}");
    }
    document
}

#[tokio::test]
async fn a_body_that_is_not_json_is_a_400() {
    problem("POST", "/api/v1/events/4711/holds", Some(r#"{"seat":"#), 400, Some("malformed-request")).await;
}

#[tokio::test]
async fn a_path_that_names_nothing_is_a_404() {
    problem("GET", "/api/v1/no-such-path", None, 404, Some("not-found")).await;
}

#[tokio::test]
async fn a_method_that_the_path_does_not_support_is_a_405() {
    problem("DELETE", "/api/v1/events/4711/holds", None, 405, None).await;
}

#[tokio::test]
async fn a_body_that_is_not_sent_as_json_is_a_415() {
    problem("POST", "/api/v1/events/4711/holds", None, 415, None).await;
}

#[tokio::test]
async fn invalid_fields_are_a_422_that_lists_them_all() {
    let document =
        problem("POST", "/api/v1/events/4711/holds", Some(r#"{"seat":"","customer":"anna"}"#), 422, Some("validation"))
            .await;
    let pairs: Vec<(String, String)> = document["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["field"].as_str().unwrap().to_string(), e["code"].as_str().unwrap().to_string()))
        .collect();
    assert_eq!(
        pairs,
        [("customer".to_string(), "invalid_format".to_string()), ("seat".to_string(), "required".to_string())]
    );
}

#[tokio::test]
async fn a_value_refused_by_a_type_is_a_422_that_names_its_field() {
    let document =
        problem("POST", "/api/v1/events/4711/holds", Some(r#"{"seat":"E014"}"#), 422, Some("validation")).await;
    assert_eq!(document["errors"][0]["field"], "seat");
    assert_eq!(document["errors"][0]["code"], "invalid_format");
}

#[tokio::test]
#[ignore = "Pending M2 schema migration (0001_init.sql)"]
async fn a_seat_that_is_not_free_is_a_409() {
    problem("POST", "/api/v1/events/4711/holds", Some(r#"{"seat":"A1"}"#), 409, Some("conflict")).await;
}