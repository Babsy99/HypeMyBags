use std::sync::Arc;

use axum::{extract::State, response::IntoResponse, Json};
use tracing::instrument;

use risk_engine::{calculate, CalcRequest};

use crate::error::AppError;
use crate::state::AppState;

/// POST /api/calc
///
/// Body: `CalcRequest` JSON (all decimal amounts as strings).
/// Returns `CalcResponse` JSON with all outputs as strings.
/// Never returns 500 for invalid inputs — validation errors appear in `warnings`.
#[instrument(skip_all, fields(direction = ?req.direction))]
pub async fn handler(
    State(_state): State<Arc<AppState>>,
    Json(req): Json<CalcRequest>,
) -> Result<impl IntoResponse, AppError> {
    let response = calculate(&req);
    Ok(Json(response))
}
