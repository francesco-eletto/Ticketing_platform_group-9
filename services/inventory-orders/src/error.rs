//! The single mapping point: every failure of the service becomes an RFC 9457
//! problem document here, and nowhere else.

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{FromRequest, Request};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use validator::{Validate, ValidationErrors};

use crate::service::StoreError;

/// A failure, classified by HTTP status and RFC 9457 problem type.
pub enum AppError {
    /// The request cannot be read: malformed body, unknown or missing field, wrong type (400).
    Malformed(String),
    /// The target resource does not exist (404).
    NotFound(String),
    /// The request is valid, but the current state of the resource forbids it (409).
    Conflict(String),
    /// The request is well formed, but a domain rule refuses a value (422).
    Invalid(String),
    /// One or more fields of the body failed validation (422 with `errors` array).
    InvalidFields(Vec<FieldError>),
    /// An upstream dependency (e.g. Catalogue) is unreachable or returned 5xx (503).
    UpstreamUnavailable(String),
    /// An upstream dependency did not respond within the configured timeout (504).
    UpstreamTimeout(String),
    /// Any other HTTP status (e.g. 405, 415, 500): problem `type` defaults to `about:blank`.
    Other(StatusCode, String),
}

/// Database failures become 500 responses; the underlying cause is logged only.
impl From<StoreError> for AppError {
    fn from(e: StoreError) -> AppError {
        tracing::error!("the database could not complete the request: {e:?}");
        AppError::Other(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the database could not complete the request".to_string(),
        )
    }
}

/// One entry of the `errors` array in a 422 validation response.
#[derive(Debug, Serialize)]
pub struct FieldError {
    pub field: String,
    pub code: String,
    pub detail: String,
}

impl AppError {
    /// Builds a 422 response for a single invalid field value.
    pub fn field(field: &str, detail: String) -> AppError {
        AppError::InvalidFields(vec![FieldError {
            field: field.to_string(),
            code: "invalid_format".to_string(),
            detail,
        }])
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        if let AppError::InvalidFields(mut errors) = self {
            errors.sort_by(|a, b| (&a.field, &a.code).cmp(&(&b.field, &b.code)));
            let mut fields: Vec<&str> = errors.iter().map(|e| e.field.as_str()).collect();
            fields.dedup();
            let body = json!({
                "type": "https://tickets.example.com/problems/validation",
                "title": "Validation failed",
                "status": 422,
                "detail": format!("invalid fields: {}", fields.join(", ")),
                "errors": errors,
            });
            let status = StatusCode::UNPROCESSABLE_ENTITY;
            return (status, [(header::CONTENT_TYPE, "application/problem+json")], body.to_string()).into_response();
        }

        let (status, slug, detail) = match self {
            AppError::Malformed(d) => (StatusCode::BAD_REQUEST, Some(("malformed-request", "Malformed request")), d),
            AppError::NotFound(d) => (StatusCode::NOT_FOUND, Some(("not-found", "Not found")), d),
            AppError::Conflict(d) => (StatusCode::CONFLICT, Some(("conflict", "Conflict")), d),
            AppError::Invalid(d) => (StatusCode::UNPROCESSABLE_ENTITY, Some(("validation", "Validation failed")), d),
            AppError::UpstreamUnavailable(d) => (
                StatusCode::SERVICE_UNAVAILABLE,
                Some(("upstream-unavailable", "Upstream service unavailable")),
                d,
            ),
            AppError::UpstreamTimeout(d) => (
                StatusCode::GATEWAY_TIMEOUT,
                Some(("upstream-timeout", "Upstream service timed out")),
                d,
            ),
            AppError::Other(status, d) => (status, None, d),
            AppError::InvalidFields(_) => unreachable!("handled above"),
        };

        let body = match slug {
            Some((slug, title)) => json!({
                "type": format!("https://tickets.example.com/problems/{slug}"),
                "title": title,
                "status": status.as_u16(),
                "detail": detail,
            }),
            None => json!({
                "title": status.canonical_reason().unwrap_or("Error"),
                "status": status.as_u16(),
                "detail": detail,
            }),
        };

        (status, [(header::CONTENT_TYPE, "application/problem+json")], body.to_string()).into_response()
    }
}

impl From<JsonRejection> for AppError {
    fn from(rejection: JsonRejection) -> AppError {
        match rejection {
            JsonRejection::MissingJsonContentType(r) => {
                AppError::Other(StatusCode::UNSUPPORTED_MEDIA_TYPE, r.body_text())
            }
            other => AppError::Malformed(other.body_text()),
        }
    }
}

impl From<ValidationErrors> for AppError {
    fn from(errors: ValidationErrors) -> AppError {
        let mut list = Vec::new();
        for (field, violations) in errors.field_errors() {
            for violation in violations {
                list.push(FieldError {
                    field: field.to_string(),
                    code: violation.code.to_string(),
                    detail: violation.message.as_deref().unwrap_or("is not valid").to_string(),
                });
            }
        }
        AppError::InvalidFields(list)
    }
}

/// Extractor that deserializes a JSON body and runs `validator` rules,
/// mapping failures directly to `AppError` (400 or 422).
pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
{
    type Rejection = AppError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state).await?;
        value.validate()?;
        Ok(ValidatedJson(value))
    }
}

impl From<QueryRejection> for AppError {
    fn from(rejection: QueryRejection) -> AppError {
        AppError::Malformed(rejection.body_text())
    }
}

impl From<PathRejection> for AppError {
    fn from(rejection: PathRejection) -> AppError {
        AppError::Malformed(rejection.body_text())
    }
}

pub async fn no_route() -> AppError {
    AppError::NotFound("no resource at this path".to_string())
}

pub async fn wrong_method() -> AppError {
    AppError::Other(StatusCode::METHOD_NOT_ALLOWED, "method not supported on this path".to_string())
}