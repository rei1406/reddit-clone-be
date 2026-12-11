//! Hand-written OpenAPI for the `auth` feature.
//!
//! `paths()` and `schemas()` are the documentation; `crate::docs` merges them
//! into the single spec. Responses `$ref` the `User` schema owned by `users`.

use serde_json::{json, Value};

use crate::docs::{
    envelope, error_response, request_body, response, schema_ref, validation_response,
};
use crate::users::docs::user_example;

/// `data` schema for the endpoints that return no payload (always `null`).
fn no_data() -> Value {
    json!({ "nullable": true, "description": "Always `null` here." })
}

/// A representative `AuthResponse` example body.
fn auth_response_example() -> Value {
    json!({
        "access_token": "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIzZjFjOWIyZS02YjFhLTRjMmQtOGUzZi0xYTJiM2M0ZDVlNmYiLCJleHAiOjE3NzAwMDAwMDB9.3vQ8k...",
        "token_type": "Bearer",
        "expires_in": 3600,
        "user": user_example()
    })
}

/// Component schemas owned by this feature.
pub fn schemas() -> Value {
    json!({
        "Register": {
            "type": "object",
            "required": ["username", "display_name", "email", "password"],
            "properties": {
                "username": { "type": "string", "minLength": 3, "maxLength": 20, "example": "eko" },
                "display_name": { "type": "string", "minLength": 1, "maxLength": 30, "example": "Eko" },
                "email": { "type": "string", "maxLength": 255, "example": "eko@example.com" },
                "password": {
                    "type": "string", "minLength": 8, "example": "Hunter2!",
                    "description": "Password policy: 8+ chars with an uppercase letter, a number and a special character."
                }
            }
        },
        "Login": {
            "type": "object",
            "required": ["email", "password"],
            "properties": {
                "email": { "type": "string", "maxLength": 255, "example": "eko@example.com" },
                "password": { "type": "string", "minLength": 1, "example": "Hunter2!" }
            }
        },
        "GoogleCallbackQuery": {
            "type": "object",
            "properties": {
                "code": { "type": "string", "nullable": true, "description": "Present unless the user cancelled the consent screen (then `error` is set)." },
                "state": { "type": "string", "nullable": true }
            }
        },
        "ForgotPassword": {
            "type": "object",
            "required": ["email"],
            "properties": {
                "email": { "type": "string", "maxLength": 255, "example": "eko@example.com" }
            }
        },
        "ResetPassword": {
            "type": "object",
            "required": ["token", "password"],
            "properties": {
                "token": { "type": "string", "minLength": 1, "example": "6f1c..." },
                "password": {
                    "type": "string", "minLength": 8, "example": "Hunter2!",
                    "description": "Password policy: 8+ chars with an uppercase letter, a number and a special character."
                }
            }
        },
        "VerifyEmail": {
            "type": "object",
            "required": ["token"],
            "properties": {
                "token": { "type": "string", "minLength": 1, "example": "6f1c..." }
            }
        },
        "AuthResponse": {
            "type": "object",
            "required": ["access_token", "token_type", "expires_in", "user"],
            "description": "Issued after login / Google sign-in.",
            "properties": {
                "access_token": { "type": "string", "example": "eyJhbGciOi..." },
                "token_type": { "type": "string", "example": "Bearer" },
                "expires_in": { "type": "integer", "format": "int64", "example": 3600 },
                "user": schema_ref("User")
            }
        },
        "RegisterResponse": {
            "type": "object",
            "required": ["user", "email_verification_token"],
            "properties": {
                "user": schema_ref("User"),
                "email_verification_token": {
                    "type": "string", "example": "6f1c...",
                    "description": "Returned here because email delivery is not wired up yet; the client should otherwise receive this by email only."
                }
            }
        },
        "TokenResponse": {
            "type": "object",
            "required": ["message"],
            "properties": {
                "message": { "type": "string", "example": "if the email is registered, a reset link has been sent" },
                "token": { "type": "string", "nullable": true, "description": "Present only while email delivery is stubbed (see the service)." },
                "expires_at": { "type": "string", "format": "date-time", "nullable": true }
            }
        },
    })
}

/// Path items owned by this feature.
pub fn paths() -> Value {
    json!({
        "/auth/register": {
            "post": {
                "tags": ["auth"],
                "summary": "Register a new account",
                "requestBody": request_body(
                    schema_ref("Register"),
                    "New account. Username 3-20 chars, display_name 1-30, valid email, and a password of 8+ chars with an uppercase letter, a number and a special character.",
                    json!({ "username": "eko", "display_name": "Eko", "email": "eko@example.com", "password": "Hunter2!" })
                ),
                "responses": {
                    "201": response(
                        "User registered. While email delivery is stubbed, the verification token is returned here instead of being emailed.",
                        envelope(schema_ref("RegisterResponse")),
                        json!({
                            "status_code": 201,
                            "message": "User registered successfully; verify the email with the returned token",
                            "data": {
                                "user": user_example(),
                                "email_verification_token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6"
                            }
                        })
                    ),
                    "422": validation_response(
                        "Field validation failed, or the username/email is already taken (errors on `username`/`email`)",
                        json!([
                            { "field": "username", "message": "length is lower than 3" },
                            { "field": "email", "message": "not a valid email: value is missing `@`" },
                            { "field": "password", "message": "password must be at least 8 characters and include an uppercase letter, a number, and a special character" }
                        ])
                    )
                }
            }
        },
        "/auth/login": {
            "post": {
                "tags": ["auth"],
                "summary": "Log in",
                "requestBody": request_body(
                    schema_ref("Login"),
                    "Existing account credentials",
                    json!({ "email": "eko@example.com", "password": "Hunter2!" })
                ),
                "responses": {
                    "200": response(
                        "Logged in; `data.access_token` is the bearer token to use on protected routes",
                        envelope(schema_ref("AuthResponse")),
                        json!({ "status_code": 200, "message": "Logged in successfully; use the access token as a Bearer token on protected routes", "data": auth_response_example() })
                    ),
                    "401": error_response(
                        "Authentication failed. The message is specific: `No account is registered with that email address` when the email is unknown, or `The password is incorrect for this account` when the email exists but the password is wrong.",
                        401,
                        "The password is incorrect for this account"
                    ),
                    "403": error_response("Account is suspended", 403, "This account is suspended"),
                    "422": validation_response(
                        "Email or password failed validation",
                        json!([
                            { "field": "email", "message": "not a valid email: value is missing `@`" },
                            { "field": "password", "message": "length is lower than 1" }
                        ])
                    )
                }
            }
        },
        "/auth/google": {
            "get": {
                "tags": ["auth"],
                "summary": "Start Google sign-in",
                "description": "Starts the Google OAuth code flow: redirects to Google and stores the CSRF `state` in a short-lived HttpOnly cookie, checked again on the callback.",
                "responses": {
                    "307": {
                        "description": "Redirects the browser to Google's consent screen. No body; the CSRF state travels in the `oauth_state` cookie, not the URL.",
                        "headers": {
                            "Location": { "description": "Google consent URL (https://accounts.google.com/o/oauth2/v2/auth?...)",
                                "schema": { "type": "string" } },
                            "Set-Cookie": { "description": "oauth_state=<random hex>; HttpOnly; Path=/; Max-Age=600; SameSite=Lax",
                                "schema": { "type": "string" } }
                        }
                    },
                    "401": error_response("Google login is not configured on this server", 401, "Google sign-in is not configured on this server")
                }
            }
        },
        "/auth/google/callback": {
            "get": {
                "tags": ["auth"],
                "summary": "Google OAuth callback",
                "parameters": [
                    { "name": "code", "in": "query", "required": false, "schema": { "type": "string" },
                      "description": "OAuth code; absent if the user cancelled" },
                    { "name": "state", "in": "query", "required": false, "schema": { "type": "string" },
                      "description": "CSRF state, must match the `oauth_state` cookie" }
                ],
                "responses": {
                    "200": response(
                        "Signed in via Google; links or creates the user, then issues our own bearer token",
                        envelope(schema_ref("AuthResponse")),
                        json!({ "status_code": 200, "message": "Signed in with Google successfully", "data": auth_response_example() })
                    ),
                    "401": error_response("Consent cancelled, missing/mismatched state cookie, or Google login not configured", 401, "Google sign-in was cancelled or returned no authorization code")
                }
            }
        },
        "/auth/forgot-password": {
            "post": {
                "tags": ["auth"],
                "summary": "Request a password reset link",
                "requestBody": request_body(
                    schema_ref("ForgotPassword"),
                    "Email address to send a reset link to",
                    json!({ "email": "eko@example.com" })
                ),
                "responses": {
                    "200": response(
                        "Always returns 200 so it does not reveal whether the email exists. While email delivery is stubbed, `data.token` is returned for a known address (null otherwise).",
                        envelope(schema_ref("TokenResponse")),
                        json!({
                            "status_code": 200,
                            "message": "If the email is registered, a password reset link has been sent",
                            "data": {
                                "message": "if the email is registered, a reset link has been sent",
                                "token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6",
                                "expires_at": "2026-01-01T01:00:00Z"
                            }
                        })
                    ),
                    "422": validation_response(
                        "Email failed validation",
                        json!([{ "field": "email", "message": "not a valid email: value is missing `@`" }])
                    )
                }
            }
        },
        "/auth/reset-password": {
            "post": {
                "tags": ["auth"],
                "summary": "Reset a password",
                "requestBody": request_body(
                    schema_ref("ResetPassword"),
                    "The reset token from the email, and the new password (8+ chars, uppercase, number, special)",
                    json!({ "token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6", "password": "Hunter2!" })
                ),
                "responses": {
                    "200": response(
                        "Password replaced; no body data",
                        envelope(no_data()),
                        json!({ "status_code": 200, "message": "Password reset successfully; log in with your new password", "data": null })
                    ),
                    "401": error_response("Reset token is unknown, already used, or expired", 401, "The password reset token is invalid, expired, or already used"),
                    "422": validation_response(
                        "Token or new password failed validation",
                        json!([
                            { "field": "token", "message": "length is lower than 1" },
                            { "field": "password", "message": "password must be at least 8 characters and include an uppercase letter, a number, and a special character" }
                        ])
                    )
                }
            }
        },
        "/auth/verify-email": {
            "post": {
                "tags": ["auth"],
                "summary": "Verify an email address",
                "requestBody": request_body(
                    schema_ref("VerifyEmail"),
                    "The verification token returned by register (or emailed once delivery is wired up)",
                    json!({ "token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6" })
                ),
                "responses": {
                    "200": response(
                        "Email marked verified; no body data",
                        envelope(no_data()),
                        json!({ "status_code": 200, "message": "Email address verified successfully", "data": null })
                    ),
                    "401": error_response("Verification token is unknown, already used, or expired", 401, "The email verification token is invalid, expired, or already used"),
                    "422": validation_response(
                        "Token failed validation",
                        json!([{ "field": "token", "message": "length is lower than 1" }])
                    )
                }
            }
        },
    })
}
