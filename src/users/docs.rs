//! Hand-written OpenAPI for the `users` feature.
//!
//! `paths()` and `schemas()` are the documentation; `crate::docs` merges them
//! into the single spec. The `User` schema is shared by name, so the `auth`
//! feature `$ref`s the same `User` for its responses.

use serde_json::{json, Value};

use crate::docs::{
    array_of, envelope, error_response, request_body, response, schema_ref, validation_response,
};

/// Representative `User` for every example that returns one (and the `User` schema).
pub fn user_example() -> Value {
    json!({
        "id": "3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f",
        "username": "eko",
        "email": "eko@example.com",
        "email_verified_at": null,
        "display_name": "Eko",
        "bio": null,
        "avatar_url": null,
        "banner_url": null,
        "post_karma": 0,
        "comment_karma": 0,
        "award_karma": 0,
        "role": "user",
        "is_suspended": false,
        "suspended_until": null,
        "is_shadowbanned": false,
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "deleted_at": null
    })
}

/// A representative presign ticket for the given object prefix and extension.
fn upload_ticket_example(prefix: &str, ext: &str) -> Value {
    let key = format!("{prefix}/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/9d2e7a41c8b34f60a5e1.{ext}");
    json!({
        "key": key,
        "upload_url": format!("https://reddit-clone-media.s3.us-east-1.amazonaws.com/{key}?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Expires=900&X-Amz-Signature=..."),
        "public_url": format!("https://d111111abcdef8.cloudfront.net/{key}"),
        "expires_in": 900
    })
}

/// Component schemas owned by this feature.
pub fn schemas() -> Value {
    json!({
        "User": {
            "type": "object",
            "required": [
                "id", "username", "email", "email_verified_at", "display_name", "bio",
                "avatar_url", "banner_url", "post_karma", "comment_karma", "award_karma",
                "role", "is_suspended", "suspended_until", "is_shadowbanned",
                "created_at", "updated_at", "deleted_at"
            ],
            "properties": {
                "id": { "type": "string", "format": "uuid" },
                "username": { "type": "string" },
                "email": { "type": "string" },
                "email_verified_at": { "type": "string", "format": "date-time", "nullable": true },
                "display_name": { "type": "string", "nullable": true },
                "bio": { "type": "string", "nullable": true },
                "avatar_url": { "type": "string", "nullable": true },
                "banner_url": { "type": "string", "nullable": true },
                "post_karma": { "type": "integer", "format": "int32" },
                "comment_karma": { "type": "integer", "format": "int32" },
                "award_karma": { "type": "integer", "format": "int32" },
                "role": { "type": "string" },
                "is_suspended": { "type": "boolean" },
                "suspended_until": { "type": "string", "format": "date-time", "nullable": true },
                "is_shadowbanned": { "type": "boolean" },
                "created_at": { "type": "string", "format": "date-time" },
                "updated_at": { "type": "string", "format": "date-time" },
                "deleted_at": { "type": "string", "format": "date-time", "nullable": true }
            },
            "example": user_example()
        },
        "CreateUser": {
            "type": "object",
            "required": ["username", "email"],
            "properties": {
                "username": { "type": "string", "minLength": 1, "maxLength": 20, "example": "eko" },
                "email": { "type": "string", "maxLength": 255, "example": "eko@example.com" }
            }
        },
        "PresignUpload": {
            "type": "object",
            "required": ["content_type"],
            "properties": {
                "content_type": {
                    "type": "string", "pattern": "^image/(jpeg|png|webp|gif)$", "example": "image/png",
                    "description": "One of `image/jpeg`, `image/png`, `image/webp`, `image/gif`."
                }
            }
        },
        "ConfirmUpload": {
            "type": "object",
            "required": ["key"],
            "properties": {
                "key": {
                    "type": "string", "minLength": 1, "example": "avatars/3f1c.../a1b2....png",
                    "description": "The object key from the presign response (must be one we minted)."
                }
            }
        },
        "UploadTicket": {
            "type": "object",
            "required": ["key", "upload_url", "public_url", "expires_in"],
            "description": "Returned when minting a presigned PUT: upload to `upload_url`, then confirm with `key`; `public_url` is the CloudFront link that will be stored.",
            "properties": {
                "key": { "type": "string", "example": "avatars/3f1c.../a1b2....png" },
                "upload_url": { "type": "string", "description": "Presigned S3 PUT URL; upload the bytes here first.", "example": "https://bucket.s3.amazonaws.com/..." },
                "public_url": { "type": "string", "description": "Stable public URL (stored on the user) served via CloudFront.", "example": "https://cdn.example.com/avatars/3f1c.../a1b2....png" },
                "expires_in": { "type": "integer", "format": "int64", "example": 900 }
            }
        },
    })
}

/// Path items owned by this feature.
pub fn paths() -> Value {
    json!({
        "/users": {
            "get": {
                "tags": ["users"],
                "summary": "List all users",
                "responses": {
                    "200": response(
                        "All users",
                        envelope(array_of("User")),
                        json!({ "status_code": 200, "message": "All users retrieved successfully", "data": [user_example()] })
                    )
                }
            },
            "post": {
                "tags": ["users"],
                "summary": "Create a user",
                "requestBody": request_body(
                    schema_ref("CreateUser"),
                    "New account: 1-20 char username, valid email",
                    json!({ "username": "eko", "email": "eko@example.com" })
                ),
                "responses": {
                    "201": response(
                        "User created successfully; the response carries the new account",
                        envelope(schema_ref("User")),
                        json!({ "status_code": 201, "message": "User account created successfully", "data": user_example() })
                    ),
                    "422": validation_response(
                        "Username or email failed validation",
                        json!([
                            { "field": "username", "message": "length is lower than 1" },
                            { "field": "email", "message": "not a valid email: value is missing `@`" }
                        ])
                    )
                }
            }
        },
        "/users/{id}": {
            "get": {
                "tags": ["users"],
                "summary": "Get a user by id",
                "parameters": [{
                    "name": "id", "in": "path", "required": true,
                    "schema": { "type": "string", "format": "uuid" },
                    "description": "User id"
                }],
                "responses": {
                    "200": response(
                        "The user with the requested id",
                        envelope(schema_ref("User")),
                        json!({ "status_code": 200, "message": "User retrieved successfully", "data": user_example() })
                    ),
                    "404": error_response("No user exists with the given id", 404, "No user exists with the given id")
                }
            }
        },
        "/users/profile": {
            "get": {
                "tags": ["users"],
                "summary": "Get the current user",
                "description": "The current user, resolved from the bearer token (401 if missing/invalid).",
                "security": [{ "bearer": [] }],
                "responses": {
                    "200": response(
                        "The current user, resolved from the bearer token",
                        envelope(schema_ref("User")),
                        json!({ "status_code": 200, "message": "Your profile retrieved successfully", "data": user_example() })
                    ),
                    "401": error_response("Missing or invalid token", 401, "Authentication required: send an `Authorization: Bearer <token>` header")
                }
            }
        },
        "/users/profile/avatar/presign": {
            "post": {
                "tags": ["users"],
                "summary": "Presign an avatar upload",
                "security": [{ "bearer": [] }],
                "requestBody": request_body(
                    schema_ref("PresignUpload"),
                    "Content type of the image to upload; must be image/jpeg, image/png, image/webp or image/gif",
                    json!({ "content_type": "image/png" })
                ),
                "responses": {
                    "200": response(
                        "Presigned PUT for the avatar; upload the bytes to `upload_url`, then confirm with `key`",
                        envelope(schema_ref("UploadTicket")),
                        json!({ "status_code": 200, "message": "Avatar upload URL created; upload the image bytes to upload_url, then confirm with the returned key", "data": upload_ticket_example("avatars", "png") })
                    ),
                    "401": error_response("Missing or invalid token", 401, "Authentication required: send an `Authorization: Bearer <token>` header"),
                    "422": validation_response(
                        "Unsupported image content type",
                        json!([{ "field": "content_type", "message": "content_type must be one of image/jpeg, image/png, image/webp or image/gif" }])
                    ),
                    "503": error_response("File uploads are disabled (S3/CDN not configured)", 503, "File uploads are disabled because S3/CDN storage is not configured")
                }
            }
        },
        "/users/profile/avatar": {
            "put": {
                "tags": ["users"],
                "summary": "Store the uploaded avatar",
                "security": [{ "bearer": [] }],
                "requestBody": request_body(
                    schema_ref("ConfirmUpload"),
                    "The `key` returned by the matching presign endpoint, after the bytes were PUT to `upload_url`",
                    json!({ "key": "avatars/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/9d2e7a41c8b34f60a5e1.png" })
                ),
                "responses": {
                    "200": response(
                        "Avatar stored; returns the updated user",
                        envelope(schema_ref("User")),
                        json!({ "status_code": 200, "message": "Avatar updated successfully", "data": user_example() })
                    ),
                    "401": error_response("Missing or invalid token", 401, "Authentication required: send an `Authorization: Bearer <token>` header"),
                    "422": validation_response(
                        "Key is empty or was not minted for this user",
                        json!([{ "field": "key", "message": "key does not match a pending upload for this user" }])
                    )
                }
            }
        },
        "/users/profile/banner/presign": {
            "post": {
                "tags": ["users"],
                "summary": "Presign a banner upload",
                "security": [{ "bearer": [] }],
                "requestBody": request_body(
                    schema_ref("PresignUpload"),
                    "Content type of the image to upload; must be image/jpeg, image/png, image/webp or image/gif",
                    json!({ "content_type": "image/png" })
                ),
                "responses": {
                    "200": response(
                        "Presigned PUT for the banner; upload the bytes to `upload_url`, then confirm with `key`",
                        envelope(schema_ref("UploadTicket")),
                        json!({ "status_code": 200, "message": "Banner upload URL created; upload the image bytes to upload_url, then confirm with the returned key", "data": upload_ticket_example("banners", "jpg") })
                    ),
                    "401": error_response("Missing or invalid token", 401, "Authentication required: send an `Authorization: Bearer <token>` header"),
                    "422": validation_response(
                        "Unsupported image content type",
                        json!([{ "field": "content_type", "message": "content_type must be one of image/jpeg, image/png, image/webp or image/gif" }])
                    ),
                    "503": error_response("File uploads are disabled (S3/CDN not configured)", 503, "File uploads are disabled because S3/CDN storage is not configured")
                }
            }
        },
        "/users/profile/banner": {
            "put": {
                "tags": ["users"],
                "summary": "Store the uploaded banner",
                "security": [{ "bearer": [] }],
                "requestBody": request_body(
                    schema_ref("ConfirmUpload"),
                    "The `key` returned by the matching presign endpoint, after the bytes were PUT to `upload_url`",
                    json!({ "key": "banners/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/2a7f0c93d5b84e119c3a.jpg" })
                ),
                "responses": {
                    "200": response(
                        "Banner stored; returns the updated user",
                        envelope(schema_ref("User")),
                        json!({ "status_code": 200, "message": "Banner updated successfully", "data": user_example() })
                    ),
                    "401": error_response("Missing or invalid token", 401, "Authentication required: send an `Authorization: Bearer <token>` header"),
                    "422": validation_response(
                        "Key is empty or was not minted for this user",
                        json!([{ "field": "key", "message": "key does not match a pending upload for this user" }])
                    )
                }
            }
        },
    })
}
