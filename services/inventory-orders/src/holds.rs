//! POST /api/v1/events/{id}/holds, GET and DELETE /api/v1/holds/{hold_id}.

use std::sync::Arc;

use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Json, Response};
use serde::{Deserialize, Serialize};
use validator::Validate;

use crate::AppState;
use crate::domain::{Email, HoldRecord, SeatId};
use crate::error::{AppError, ValidatedJson};
use crate::service::{HoldError, ReleaseError};

/// The request body: {"seat":"E14","customer":"anna@example.test"}, without `customer` for a
/// hold that belongs to nobody.
#[derive(Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct HoldRequest {
    #[validate(length(min = 1, code = "required", message = "must not be empty"))]
    pub seat: String,
    #[validate(
        email(code = "invalid_format", message = "must be an e-mail address"),
        length(max = 254, code = "too_long", message = "must have at most 254 characters")
    )]
    pub customer: Option<String>,
}

/// The representation of a hold.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldResponse {
    pub hold_id: i64,
    pub event_id: i64,
    pub seat: String,
    pub expires_at: String,
}

impl From<HoldRecord> for HoldResponse {
    fn from(h: HoldRecord) -> HoldResponse {
        HoldResponse {
            hold_id: h.hold_id,
            event_id: h.event_id,
            seat: h.seat,
            expires_at: h.expires_at.format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        }
    }
}

/// POST /api/v1/events/{id}/holds
pub async fn create_hold(
    State(app): State<Arc<AppState>>,
    id: Result<Path<i64>, PathRejection>,
    ValidatedJson(req): ValidatedJson<HoldRequest>,
) -> Result<Response, AppError> {
    let Path(id) = id?;
    let seat = SeatId::try_from(req.seat.clone()).map_err(|detail| AppError::field("seat", detail))?;
    let customer = match req.customer {
        Some(address) => Some(Email::try_from(address).map_err(|detail| AppError::field("customer", detail))?),
        None => None,
    };
    match app.holds.place_hold(id, &seat, customer.as_ref()).await {
        Ok(hold) => {
            let location = format!("/api/v1/holds/{}", hold.hold_id);
            Ok((StatusCode::CREATED, [(header::LOCATION, location)], Json(HoldResponse::from(hold)))
                .into_response())
        }
        Err(HoldError::UnknownSeat) => {
            Err(AppError::Invalid(format!("event {id} has no seat {}", req.seat)))
        }
        Err(HoldError::SeatNotFree) => {
            Err(AppError::Conflict(format!("seat {} of event {id} is not free", req.seat)))
        }
        Err(HoldError::TooManyHolds(limit)) => Err(AppError::Conflict(format!(
            "customer {} already has {limit} active holds",
            customer.as_ref().map_or("", |c| c.as_str())
        ))),
        Err(HoldError::Store(e)) => Err(AppError::from(e)),
    }
}

/// GET /api/v1/holds/{hold_id}, the URL sent in Location.
pub async fn get_hold(
    State(app): State<Arc<AppState>>,
    hold_id: Result<Path<i64>, PathRejection>,
) -> Result<Json<HoldResponse>, AppError> {
    let Path(hold_id) = hold_id?;
    match app.holds.hold(hold_id).await? {
        Some(hold) => Ok(Json(HoldResponse::from(hold))),
        None => Err(AppError::NotFound(format!("no hold with id {hold_id}"))),
    }
}

/// DELETE /api/v1/holds/{hold_id}
pub async fn release_hold(
    State(app): State<Arc<AppState>>,
    hold_id: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, AppError> {
    let Path(hold_id) = hold_id?;
    match app.holds.release_hold(hold_id).await {
        Ok(_) => Ok(StatusCode::NO_CONTENT),
        Err(ReleaseError::UnknownHold) => Err(AppError::NotFound(format!("no hold with id {hold_id}"))),
        Err(ReleaseError::Refused(state)) => {
            Err(AppError::Conflict(format!("hold {hold_id} is {state:?} and cannot be released")))
        }
        Err(ReleaseError::Store(e)) => Err(AppError::from(e)),
    }
}
