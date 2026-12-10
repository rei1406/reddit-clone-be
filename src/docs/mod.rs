//! API documentation: one OpenAPI document assembled from each feature's
//! contribution (`users::docs`, `auth::docs`) plus the guide in `guide.md`.
//!
//! Served over HTTP for both humans and external agents:
//!   - `GET /api/v1/openapi.json` — the machine-readable spec (fetch this for context)
//!   - `GET /api/v1/docs`         — Swagger UI (browse / try it out)
//!
//! To add a feature: give it a `docs.rs` exposing a `#[derive(OpenApi)]` type and
//! `merge` its `openapi()` here. Shared schemas link automatically by name.

use axum::Router;
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::openapi::{ComponentsBuilder, InfoBuilder, OpenApi, Paths, Server};
use utoipa::OpenApi as _;

use crate::app::AppState;
use crate::response::FieldError;

/// Error envelope for every non-422 failure: no `errors` field at all.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct ApiError {
    /// Mirrors the HTTP status code.
    pub status_code: u16,
    /// The `AppError` message (e.g. `not found`, `unauthorized`, `service unavailable`).
    pub message: String,
    /// Always `null` on errors.
    pub data: Option<serde_json::Value>,
}

/// The 422 envelope: the only response shape that carries `errors`.
#[derive(utoipa::ToSchema)]
#[allow(dead_code)]
pub struct ApiValidationError {
    /// Mirrors the HTTP status code (always 422 here).
    pub status_code: u16,
    /// Always `validation failed`.
    pub message: String,
    /// Always `null`.
    pub data: Option<serde_json::Value>,
    /// One entry per failed field.
    pub errors: Vec<FieldError>,
}

/// The assembled spec. Deterministic, so it can also be asserted in tests.
pub fn openapi() -> OpenApi {
    let components = ComponentsBuilder::new()
        .security_scheme(
            "bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .description(Some(
                        "JWT from /auth/login or /auth/google. Send as `Authorization: Bearer <token>`.",
                    ))
                    .build(),
            ),
        )
        .schema_from::<ApiError>()
        .schema_from::<ApiValidationError>()
        .build();

    let mut doc = OpenApi::new(
        InfoBuilder::new()
            .title("reddit-clone API")
            .version(env!("CARGO_PKG_VERSION"))
            .description(Some(include_str!("guide.md")))
            .build(),
        Paths::default(),
    );
    doc.components = Some(components);
    // Paths in the spec are written without the prefix; the server carries it so
    // Swagger UI and agents resolve `/users` -> `/api/v1/users`.
    doc.servers = Some(vec![Server::new("/api/v1")]);
    doc.merge(crate::users::docs::UsersApi::openapi());
    doc.merge(crate::auth::docs::AuthApi::openapi());
    doc.tags = Some(vec![
        utoipa::openapi::tag::Tag::new("users"),
        utoipa::openapi::tag::Tag::new("auth"),
    ]);
    doc
}

/// Router serving the spec and Swagger UI. Merged into the app in `app.rs`.
pub fn router() -> Router<AppState> {
    Router::new().merge(
        utoipa_swagger_ui::SwaggerUi::new("/api/v1/docs")
            .url("/api/v1/openapi.json", openapi()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_has_envelope_auth_paths_and_examples() {
        let doc = serde_json::to_value(openapi()).unwrap();

        // The guide is embedded and the bearer scheme is declared.
        assert!(doc["info"]["description"].as_str().unwrap().contains("Response envelope"));
        assert_eq!(
            doc["components"]["securitySchemes"]["bearer"]["scheme"],
            "bearer"
        );

        // Every feature's paths are linked in.
        let paths = doc["paths"].as_object().unwrap();
        assert!(paths.contains_key("/users"));
        assert!(paths.contains_key("/users/{id}"));
        assert!(paths.contains_key("/auth/login"));

        // Response example rendered, and protected op carries the security requirement.
        assert!(doc["paths"]["/users"]["get"]["responses"]["200"]["content"]["application/json"]
            ["example"]
            .is_object());
        assert!(doc["paths"]["/users/profile"]["get"]["security"].is_array());

        // Schemas are shared by name across features (the `$ref` link).
        let schemas = doc["components"]["schemas"].as_object().unwrap();
        assert!(schemas.contains_key("User"));
        assert!(schemas.keys().any(|k| k.starts_with("ApiResponse")));

        // `errors` appears only on the 422 schema — success and other errors omit it.
        assert!(schemas["ApiResponse_User"]["properties"].get("errors").is_none());
        assert!(schemas["ApiError"]["properties"].get("errors").is_none());
        assert!(schemas["ApiValidationError"]["properties"]
            .get("errors")
            .is_some());
    }
}
