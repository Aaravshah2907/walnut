//! One error type for the whole API, and how each variant becomes an HTTP response.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use walnut_core::repo::RepoError;
use walnut_core::validate::ValidationErrors;

// ANCHOR: error
#[derive(Debug)]
pub enum ApiError {
    BadRequest(&'static str, String),
    Validation(ValidationErrors),
    Unauthorized(&'static str, &'static str),
    Forbidden(&'static str, &'static str),
    NotFound,
    Conflict(&'static str, &'static str),
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            ApiError::BadRequest(code, msg) => (
                StatusCode::BAD_REQUEST,
                json!({ "error": code, "message": msg }),
            ),
            ApiError::Validation(errs) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                json!({ "error": "validation_failed", "message": "Check the submitted fields.", "fields": errs.0 }),
            ),
            ApiError::Unauthorized(code, msg) => (
                StatusCode::UNAUTHORIZED,
                json!({ "error": code, "message": msg }),
            ),
            ApiError::Forbidden(code, msg) => (
                StatusCode::FORBIDDEN,
                json!({ "error": code, "message": msg }),
            ),
            ApiError::NotFound => (
                StatusCode::NOT_FOUND,
                json!({ "error": "not_found", "message": "No such record" }),
            ),
            ApiError::Conflict(code, msg) => (
                StatusCode::CONFLICT,
                json!({ "error": code, "message": msg }),
            ),
            ApiError::Internal(detail) => {
                // Log the detail for the operator; tell the client nothing that could help an attacker.
                tracing::error!("internal error: {detail}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "internal", "message": "Something went wrong" }),
                )
            }
        };
        (status, Json(body)).into_response()
    }
}

impl From<RepoError> for ApiError {
    fn from(e: RepoError) -> Self {
        match e {
            RepoError::NotFound(_) => ApiError::NotFound,
            RepoError::Invalid(msg) => ApiError::BadRequest("invalid", msg),
            RepoError::Storage(msg) => ApiError::Internal(msg),
        }
    }
}

impl From<crate::store::StoreError> for ApiError {
    fn from(e: crate::store::StoreError) -> Self {
        match e {
            crate::store::StoreError::EmailTaken => {
                ApiError::Conflict("email_taken", "That email address is already registered")
            }
            other => ApiError::Internal(other.to_string()),
        }
    }
}
// ANCHOR_END: error
