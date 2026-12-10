use axum::extract::{Query, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::app::AppState;
use crate::docs::{ApiError, ApiValidationError};
use crate::error::AppError;
use crate::response::{Api, ApiResponse};

use super::model::{
    AuthResponse, ForgotPassword, GoogleCallbackQuery, Login, Register, RegisterResponse,
    ResetPassword, TokenResponse, VerifyEmail,
};
use super::service::{random_token, AuthService};

const STATE_COOKIE: &str = "oauth_state";
const STATE_COOKIE_MAX_AGE: u32 = 600;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/google", get(google_start))
        .route("/auth/google/callback", get(google_callback))
        .route("/auth/forgot-password", post(forgot_password))
        .route("/auth/reset-password", post(reset_password))
        .route("/auth/verify-email", post(verify_email))
}

fn service(state: &AppState) -> AuthService {
    AuthService::new(
        state.db.clone(),
        state.jwt_secret.clone(),
        state.jwt_ttl_secs,
        state.google_oauth.clone(),
    )
}

#[utoipa::path(
    post, path = "/auth/register", tag = "auth",
    request_body(content = Register, description = "New account. Username 3-20 chars, display_name 1-30, valid email, and a password of 8+ chars with an uppercase letter, a number and a special character.",
        example = json!({
            "username": "eko",
            "display_name": "Eko",
            "email": "eko@example.com",
            "password": "Hunter2!"
        })),
    responses(
        (status = 201, description = "User registered. While email delivery is stubbed, the verification token is returned here instead of being emailed.",
         body = ApiResponse<RegisterResponse>,
         example = json!({
            "status_code": 201,
            "message": "User registered",
            "data": {
                "user": crate::users::model::user_example(),
                "email_verification_token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6"
            }
         })),
        (status = 422, description = "Field validation failed, or the username/email is already taken (errors on `username`/`email`)",
         body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "username", "message": "length is lower than 3" },
                { "field": "email", "message": "not a valid email: value is missing `@`" },
                { "field": "password", "message": "password must be at least 8 characters and include an uppercase letter, a number, and a special character" }
            ]
         }))
    )
)]
async fn register(
    State(state): State<AppState>,
    Json(input): Json<Register>,
) -> Result<Api<RegisterResponse>, AppError> {
    Ok(Api::created("User registered", service(&state).register(input).await?))
}

#[utoipa::path(
    post, path = "/auth/login", tag = "auth",
    request_body(content = Login, description = "Existing account credentials",
        example = json!({ "email": "eko@example.com", "password": "Hunter2!" })),
    responses(
        (status = 200, description = "Logged in; `data.access_token` is the bearer token to use on protected routes",
         body = ApiResponse<AuthResponse>,
         example = json!({
            "status_code": 200,
            "message": "Logged in",
            "data": {
                "access_token": "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIzZjFjOWIyZS02YjFhLTRjMmQtOGUzZi0xYTJiM2M0ZDVlNmYiLCJleHAiOjE3NzAwMDAwMDB9.3vQ8k...",
                "token_type": "Bearer",
                "expires_in": 3600,
                "user": crate::users::model::user_example()
            }
         })),
        (status = 401, description = "Unknown email or wrong password", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         })),
        (status = 403, description = "Account is suspended", body = ApiError,
         example = json!({
            "status_code": 403, "message": "forbidden", "data": null
         })),
        (status = 422, description = "Email or password failed validation", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "email", "message": "not a valid email: value is missing `@`" },
                { "field": "password", "message": "length is lower than 1" }
            ]
         }))
    )
)]
async fn login(
    State(state): State<AppState>,
    Json(input): Json<Login>,
) -> Result<Api<AuthResponse>, AppError> {
    Ok(Api::ok("Logged in", service(&state).login(input).await?))
}

/// Starts the Google OAuth code flow: redirects to Google and stores the CSRF
/// `state` in a short-lived HttpOnly cookie, checked again on the callback.
#[utoipa::path(
    get, path = "/auth/google", tag = "auth",
    responses(
        (status = 307, description = "Redirects the browser to Google's consent screen. No body; the CSRF state travels in the `oauth_state` cookie, not the URL.",
         headers(
            ("Location" = String, description = "Google consent URL (https://accounts.google.com/o/oauth2/v2/auth?...)"),
            ("Set-Cookie" = String, description = "oauth_state=<random hex>; HttpOnly; Path=/; Max-Age=600; SameSite=Lax")
         )),
        (status = 401, description = "Google login is not configured on this server", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         }))
    )
)]
async fn google_start(State(state): State<AppState>) -> Result<Response, AppError> {
    let oauth_state = random_token();
    let url = service(&state).google_authorize_url(&oauth_state)?;

    let secure = state
        .google_oauth
        .as_ref()
        .map(|oauth| oauth.redirect_uri.starts_with("https://"))
        .unwrap_or(false);
    let cookie = format!(
        "{STATE_COOKIE}={oauth_state}; HttpOnly; Path=/; Max-Age={STATE_COOKIE_MAX_AGE}; SameSite=Lax{}",
        if secure { "; Secure" } else { "" }
    );

    let mut response = Redirect::temporary(&url).into_response();
    response.headers_mut().insert(
        SET_COOKIE,
        HeaderValue::from_str(&cookie).map_err(|_| AppError::Internal)?,
    );
    Ok(response)
}

#[utoipa::path(
    get, path = "/auth/google/callback", tag = "auth",
    params(
        ("code" = Option<String>, Query, description = "OAuth code; absent if the user cancelled"),
        ("state" = Option<String>, Query, description = "CSRF state, must match the `oauth_state` cookie")
    ),
    responses(
        (status = 200, description = "Signed in via Google; links or creates the user, then issues our own bearer token",
         body = ApiResponse<AuthResponse>,
         example = json!({
            "status_code": 200,
            "message": "Signed in with Google",
            "data": {
                "access_token": "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIzZjFjOWIyZS02YjFhLTRjMmQtOGUzZi0xYTJiM2M0ZDVlNmYiLCJleHAiOjE3NzAwMDAwMDB9.3vQ8k...",
                "token_type": "Bearer",
                "expires_in": 3600,
                "user": crate::users::model::user_example()
            }
         })),
        (status = 401, description = "Consent cancelled, missing/mismatched state cookie, or Google login not configured",
         body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         }))
    )
)]
async fn google_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<GoogleCallbackQuery>,
) -> Result<Api<AuthResponse>, AppError> {
    let code = query.code.ok_or(AppError::Unauthorized)?;
    let returned_state = query.state.ok_or(AppError::Unauthorized)?;
    let cookie_state = cookie_value(&headers, STATE_COOKIE).ok_or(AppError::Unauthorized)?;
    if cookie_state != returned_state {
        return Err(AppError::Unauthorized);
    }

    Ok(Api::ok(
        "Signed in with Google",
        service(&state).google_callback(&code).await?,
    ))
}

#[utoipa::path(
    post, path = "/auth/forgot-password", tag = "auth",
    request_body(content = ForgotPassword, description = "Email address to send a reset link to",
        example = json!({ "email": "eko@example.com" })),
    responses(
        (status = 200, description = "Always returns 200 so it does not reveal whether the email exists. While email delivery is stubbed, `data.token` is returned for a known address (null otherwise).",
         body = ApiResponse<TokenResponse>,
         example = json!({
            "status_code": 200,
            "message": "Password reset link sent",
            "data": {
                "message": "if the email is registered, a reset link has been sent",
                "token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6",
                "expires_at": "2026-01-01T01:00:00Z"
            }
         })),
        (status = 422, description = "Email failed validation", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "email", "message": "not a valid email: value is missing `@`" }
            ]
         }))
    )
)]
async fn forgot_password(
    State(state): State<AppState>,
    Json(input): Json<ForgotPassword>,
) -> Result<Api<TokenResponse>, AppError> {
    Ok(Api::ok(
        "Password reset link sent",
        service(&state).forgot_password(input).await?,
    ))
}

#[utoipa::path(
    post, path = "/auth/reset-password", tag = "auth",
    request_body(content = ResetPassword, description = "The reset token from the email, and the new password (8+ chars, uppercase, number, special)",
        example = json!({
            "token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6",
            "password": "Hunter2!"
        })),
    responses(
        (status = 200, description = "Password replaced; no body data", body = ApiResponse<serde_json::Value>,
         example = json!({
            "status_code": 200, "message": "Password reset", "data": null
         })),
        (status = 401, description = "Reset token is unknown, already used, or expired", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         })),
        (status = 422, description = "Token or new password failed validation", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "token", "message": "length is lower than 1" },
                { "field": "password", "message": "password must be at least 8 characters and include an uppercase letter, a number, and a special character" }
            ]
         }))
    )
)]
async fn reset_password(
    State(state): State<AppState>,
    Json(input): Json<ResetPassword>,
) -> Result<Api<()>, AppError> {
    service(&state).reset_password(input).await?;
    Ok(Api::ok("Password reset", ()))
}

#[utoipa::path(
    post, path = "/auth/verify-email", tag = "auth",
    request_body(content = VerifyEmail, description = "The verification token returned by register (or emailed once delivery is wired up)",
        example = json!({ "token": "9f2c1e7a4b8d6053c1a9e2f7b4d0836a5c9e1f2a7b3d4058c6e9a1f2b7d4058c6" })),
    responses(
        (status = 200, description = "Email marked verified; no body data", body = ApiResponse<serde_json::Value>,
         example = json!({
            "status_code": 200, "message": "Email verified", "data": null
         })),
        (status = 401, description = "Verification token is unknown, already used, or expired", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         })),
        (status = 422, description = "Token failed validation", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "token", "message": "length is lower than 1" }
            ]
         }))
    )
)]
async fn verify_email(
    State(state): State<AppState>,
    Json(input): Json<VerifyEmail>,
) -> Result<Api<()>, AppError> {
    service(&state).verify_email(input).await?;
    Ok(Api::ok("Email verified", ()))
}

fn cookie_value(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get(COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .find_map(|part| {
            let (key, value) = part.trim().split_once('=')?;
            (key == name).then(|| value.to_string())
        })
}