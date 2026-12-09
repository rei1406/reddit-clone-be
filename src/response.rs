use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

/// The single response envelope: `{ status_code, message, data, errors }`.
///
/// `data` is always present (null when absent). `errors` is omitted unless there
/// is at least one field error (validation failures, HTTP 422).
#[derive(Debug, Serialize)]
pub struct ApiResponse<T> {
    pub status_code: u16,
    pub message: String,
    pub data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<Vec<FieldError>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

impl ApiResponse<()> {
    /// Envelope for an error; `data` is null.
    pub fn error(status_code: u16, message: impl Into<String>, errors: Vec<FieldError>) -> Self {
        Self {
            status_code,
            message: message.into(),
            data: None,
            errors: if errors.is_empty() { None } else { Some(errors) },
        }
    }
}

/// Wrap a controller's success value. Handlers return `Api<T>` and the envelope
/// (200/201, message, `data`) is added here, like a NestJS interceptor.
pub struct Api<T>(ApiResponse<T>);

impl<T> Api<T> {
    pub fn ok(data: T) -> Self {
        Self(ApiResponse {
            status_code: StatusCode::OK.as_u16(),
            message: "OK".to_string(),
            data: Some(data),
            errors: None,
        })
    }

    pub fn created(data: T) -> Self {
        Self(ApiResponse {
            status_code: StatusCode::CREATED.as_u16(),
            message: "Created".to_string(),
            data: Some(data),
            errors: None,
        })
    }
}

impl<T: Serialize> IntoResponse for Api<T> {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.status_code).unwrap_or(StatusCode::OK);
        (status, Json(self.0)).into_response()
    }
}
