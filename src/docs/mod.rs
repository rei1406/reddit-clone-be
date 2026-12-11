//! API documentation: one hand-written OpenAPI document assembled from each
//! feature's contribution (`users::docs`, `auth::docs`) plus the guide in
//! `guide.md`.
//!
//! There is no code generation. Every path, schema and example is plain JSON,
//! kept in the owning feature's `docs.rs`; controllers and models carry none of
//! it. The helpers below are the shared building blocks both features use.
//!
//! Served over HTTP for both humans and external agents:
//!   - `GET /api/v1/openapi.json` — the machine-readable spec (fetch this for context)
//!   - `GET /api/v1/docs`         — Swagger UI (browse / try it out)
//!
//! To add a feature: give it a `docs.rs` exposing `paths()` and `schemas()` (each
//! a JSON object) and merge them in `openapi()` below.

use axum::Router;
use serde_json::{json, Map, Value};

use crate::app::AppState;

/// The assembled spec as plain JSON. Deterministic, so it can be asserted in tests.
pub fn openapi() -> Value {
    let mut schemas = Map::new();
    merge(&mut schemas, common_schemas());
    merge(&mut schemas, crate::users::docs::schemas());
    merge(&mut schemas, crate::auth::docs::schemas());

    let mut paths = Map::new();
    merge(&mut paths, crate::users::docs::paths());
    merge(&mut paths, crate::auth::docs::paths());

    json!({
        "openapi": "3.0.3",
        "info": {
            "title": "reddit-clone API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": include_str!("guide.md"),
        },
        // Paths are written without the prefix; the server carries it so Swagger UI
        // and agents resolve `/users` -> `/api/v1/users`.
        "servers": [{ "url": "/api/v1" }],
        "tags": [{ "name": "users" }, { "name": "auth" }],
        "components": {
            "securitySchemes": {
                "bearer": {
                    "type": "http",
                    "scheme": "bearer",
                    "bearerFormat": "JWT",
                    "description": "JWT from /auth/login or /auth/google. Send as `Authorization: Bearer <token>`."
                }
            },
            "schemas": Value::Object(schemas),
        },
        "paths": Value::Object(paths),
    })
}

/// Router serving the spec and Swagger UI. Merged into the app in `app.rs`.
pub fn router() -> Router<AppState> {
    Router::new().merge(
        utoipa_swagger_ui::SwaggerUi::new("/api/v1/docs")
            .external_url_unchecked("/api/v1/openapi.json", openapi()),
    )
}

// --- helpers shared by the feature docs files --------------------------------

/// Merge a feature's top-level JSON object into `map`.
pub fn merge(map: &mut Map<String, Value>, contribution: Value) {
    match contribution {
        Value::Object(entries) => map.extend(entries),
        other => panic!("a docs contribution must be a JSON object, got {other}"),
    }
}

/// `$ref` to a component schema by name.
pub fn schema_ref(name: &str) -> Value {
    json!({ "$ref": format!("#/components/schemas/{name}") })
}

/// The success/error envelope schema; `data` is the payload's schema.
pub fn envelope(data: Value) -> Value {
    json!({
        "type": "object",
        "required": ["status_code", "message", "data"],
        "properties": {
            "status_code": { "type": "integer", "format": "int32", "description": "Mirrors the HTTP status code." },
            "message": { "type": "string", "description": "Endpoint-specific, human-readable summary." },
            "data": data,
        }
    })
}

/// An array schema whose items `$ref` a component.
pub fn array_of(name: &str) -> Value {
    json!({ "type": "array", "items": schema_ref(name) })
}

/// A response with a JSON body built from `schema` and a hand-written `example`.
pub fn response(description: &str, schema: Value, example: Value) -> Value {
    json!({
        "description": description,
        "content": { "application/json": { "schema": schema, "example": example } }
    })
}

/// A JSON request body with a hand-written `example`.
pub fn request_body(schema: Value, description: &str, example: Value) -> Value {
    json!({
        "required": true,
        "description": description,
        "content": { "application/json": { "schema": schema, "example": example } }
    })
}

/// An `ApiError` response: the envelope with `data: null`.
pub fn error_response(description: &str, status: u16, message: &str) -> Value {
    response(
        description,
        schema_ref("ApiError"),
        json!({ "status_code": status, "message": message, "data": null }),
    )
}

/// An `ApiValidationError` (422) response carrying `errors`.
pub fn validation_response(description: &str, errors: Value) -> Value {
    response(
        description,
        schema_ref("ApiValidationError"),
        json!({
            "status_code": 422,
            "message": "Request validation failed; see the errors array for each invalid field",
            "data": null,
            "errors": errors,
        }),
    )
}

/// Schemas shared by every feature: the response envelope shapes.
fn common_schemas() -> Value {
    json!({
        "FieldError": {
            "type": "object",
            "required": ["field", "message"],
            "properties": {
                "field": { "type": "string", "description": "Name of the field that failed validation (e.g. `email`)." },
                "message": { "type": "string", "description": "The validator's message for that field." },
            }
        },
        "ApiError": {
            "type": "object",
            "required": ["status_code", "message", "data"],
            "description": "Error envelope for every non-422 failure: no `errors` field at all.",
            "properties": {
                "status_code": { "type": "integer", "format": "int32", "description": "Mirrors the HTTP status code." },
                "message": { "type": "string", "description": "Specific, human-readable reason (e.g. `No account is registered with that email address`, `The password is incorrect for this account`, `No user exists with the given id`)." },
                "data": { "nullable": true, "description": "Always `null` on errors." },
            }
        },
        "ApiValidationError": {
            "type": "object",
            "required": ["status_code", "message", "data", "errors"],
            "description": "The 422 envelope: the only response shape that carries `errors`.",
            "properties": {
                "status_code": { "type": "integer", "format": "int32", "description": "Mirrors the HTTP status code (always 422 here)." },
                "message": { "type": "string", "description": "Names the 422 cause and points at `errors`: `Request validation failed; see the errors array for each invalid field`." },
                "data": { "nullable": true, "description": "Always `null`." },
                "errors": { "type": "array", "items": schema_ref("FieldError"), "description": "One entry per failed field." },
            }
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_has_envelope_auth_paths_and_examples() {
        let doc = openapi();

        // The guide is embedded and the bearer scheme is declared.
        assert!(doc["info"]["description"]
            .as_str()
            .unwrap()
            .contains("Response envelope"));
        assert_eq!(
            doc["components"]["securitySchemes"]["bearer"]["scheme"],
            "bearer"
        );

        // Every feature's paths are linked in.
        let paths = doc["paths"].as_object().unwrap();
        assert!(paths.contains_key("/users"));
        assert!(paths.contains_key("/users/{id}"));
        assert!(paths.contains_key("/auth/login"));

        // Response example rendered, and the protected op carries its security requirement.
        assert!(doc["paths"]["/users"]["get"]["responses"]["200"]["content"]
            ["application/json"]["example"]
            .is_object());
        assert!(doc["paths"]["/users/profile"]["get"]["security"].is_array());

        // Schemas are shared by name across features (the `$ref` link).
        let schemas = doc["components"]["schemas"].as_object().unwrap();
        assert!(schemas.contains_key("User"));
        assert_eq!(
            doc["paths"]["/auth/login"]["post"]["responses"]["200"]["content"]["application/json"]
                ["schema"]["properties"]["data"]["$ref"],
            "#/components/schemas/AuthResponse"
        );

        // `errors` appears only on the 422 schema — success and other errors omit it.
        assert!(schemas["ApiError"]["properties"].get("errors").is_none());
        assert!(schemas["ApiValidationError"]["properties"]
            .get("errors")
            .is_some());
        assert!(schemas["User"]["properties"].get("password_hash").is_none());
    }
}
