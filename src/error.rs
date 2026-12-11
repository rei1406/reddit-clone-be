use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::response::{ApiResponse, FieldError};

/// The single error type crossing layer boundaries. HTTP status codes are
/// resolved here, once, so controllers and services never build responses.
///
/// Each variant carries a message written for the client: it names the concrete
/// failure ("No account is registered with that email address") instead of the generic
/// ("unauthorized"), so a caller is never left guessing. Use the constructor
/// helpers below rather than building the variant by hand.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Unauthorized(String),
    #[error("{0}")]
    Forbidden(String),
    #[error("{0}")]
    Unavailable(String),
    #[error("validation failed")]
    Validation(Vec<FieldError>),
    #[error("{0}")]
    Internal(String),
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

impl AppError {
    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn unauthorized(message: impl Into<String>) -> Self {
        Self::Unauthorized(message.into())
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::Forbidden(message.into())
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::Unavailable(message.into())
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }

    fn parts(&self) -> (StatusCode, &str, Vec<FieldError>) {
        match self {
            AppError::NotFound(message) => (StatusCode::NOT_FOUND, message, vec![]),
            AppError::Unauthorized(message) => (StatusCode::UNAUTHORIZED, message, vec![]),
            AppError::Forbidden(message) => (StatusCode::FORBIDDEN, message, vec![]),
            AppError::Unavailable(message) => {
                (StatusCode::SERVICE_UNAVAILABLE, message, vec![])
            }
            AppError::Validation(errors) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "Request validation failed; see the errors array for each invalid field",
                errors.clone(),
            ),
            AppError::Internal(message) => (StatusCode::INTERNAL_SERVER_ERROR, message, vec![]),
            // The real sqlx error is logged in `into_response`, never returned.
            AppError::Database(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "An unexpected database error occurred; the request could not be completed. Please try again later.",
                vec![],
            ),
        }
    }
}

impl From<garde::Report> for AppError {
    fn from(report: garde::Report) -> Self {
        let errors = report
            .iter()
            .map(|(path, error)| FieldError::new(path.to_string(), error.to_string()))
            .collect();
        AppError::Validation(errors)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        // Log the real cause of a 500; keep it out of the response body.
        if let AppError::Database(err) = &self {
            tracing::error!("database error: {err}");
        }
        let (status, message, errors) = self.parts();
        let body = ApiResponse::error(status.as_u16(), message, errors);
        (status, Json(body)).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users::model::CreateUser;
    use garde::Validate;

    #[test]
    fn validation_report_becomes_field_errors() {
        let input = CreateUser {
            username: String::new(),
            email: "not-an-email".into(),
        };
        let err = AppError::from(input.validate().unwrap_err());
        let AppError::Validation(errors) = err else {
            panic!("expected Validation");
        };
        let fields: Vec<_> = errors.iter().map(|e| e.field.as_str()).collect();
        assert!(fields.contains(&"username"), "fields: {fields:?}");
        assert!(fields.contains(&"email"), "fields: {fields:?}");
    }
}
