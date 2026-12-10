use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;

use crate::response::{ApiResponse, FieldError};

/// The single error type crossing layer boundaries. HTTP status codes are
/// resolved here, once, so controllers and services never build responses.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("not found")]
    NotFound,
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden")]
    Forbidden,
    #[error("service unavailable")]
    Unavailable,
    #[error("validation failed")]
    Validation(Vec<FieldError>),
    #[error("internal server error")]
    Internal,
    #[error("internal server error")]
    Database(#[from] sqlx::Error),
}

impl AppError {
    fn parts(&self) -> (StatusCode, &'static str, Vec<FieldError>) {
        match self {
            AppError::NotFound => (StatusCode::NOT_FOUND, "not found", vec![]),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized", vec![]),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "forbidden", vec![]),
            AppError::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "service unavailable",
                vec![],
            ),
            AppError::Validation(errors) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation failed",
                errors.clone(),
            ),
            AppError::Database(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal server error",
                vec![],
            ),
            AppError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal server error",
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
