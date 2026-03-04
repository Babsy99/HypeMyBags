//! Axum-compatible error type.

use axum::{http::StatusCode, response::IntoResponse, Json};
use serde_json::json;

#[derive(Debug)]
#[allow(dead_code)] // BadRequest used by future route handlers
pub enum AppError {
    BadRequest(String),
    Internal(String),
    ServiceUnavailable(String),
    TooManyRequests(String),
}


impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, message) = match self {
            AppError::BadRequest(m)        => (StatusCode::BAD_REQUEST,           m),
            AppError::Internal(m)          => (StatusCode::INTERNAL_SERVER_ERROR, m),
            AppError::ServiceUnavailable(m) => (StatusCode::SERVICE_UNAVAILABLE,  m),
            AppError::TooManyRequests(m)    => (StatusCode::TOO_MANY_REQUESTS,    m),
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}
