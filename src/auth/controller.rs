use axum::extract::{Query, State};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::app::AppState;
use crate::error::AppError;
use crate::response::Api;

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

async fn register(
    State(state): State<AppState>,
    Json(input): Json<Register>,
) -> Result<Api<RegisterResponse>, AppError> {
    Ok(Api::created(
        "User registered successfully; verify the email with the returned token",
        service(&state).register(input).await?,
    ))
}

async fn login(
    State(state): State<AppState>,
    Json(input): Json<Login>,
) -> Result<Api<AuthResponse>, AppError> {
    Ok(Api::ok(
        "Logged in successfully; use the access token as a Bearer token on protected routes",
        service(&state).login(input).await?,
    ))
}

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
        HeaderValue::from_str(&cookie)
            .map_err(|_| AppError::internal("Could not set the Google sign-in cookie"))?,
    );
    Ok(response)
}

async fn google_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<GoogleCallbackQuery>,
) -> Result<Api<AuthResponse>, AppError> {
    let code = query.code.ok_or_else(|| {
        AppError::unauthorized("Google sign-in was cancelled or returned no authorization code")
    })?;
    let returned_state = query
        .state
        .ok_or_else(|| AppError::unauthorized("Google sign-in is missing its state parameter"))?;
    let cookie_state = cookie_value(&headers, STATE_COOKIE).ok_or_else(|| {
        AppError::unauthorized(
            "Google sign-in lost its CSRF cookie (it may have expired); please start again",
        )
    })?;
    if cookie_state != returned_state {
        return Err(AppError::unauthorized(
            "Google sign-in state does not match the cookie; please start again",
        ));
    }

    Ok(Api::ok(
        "Signed in with Google successfully",
        service(&state).google_callback(&code).await?,
    ))
}

async fn forgot_password(
    State(state): State<AppState>,
    Json(input): Json<ForgotPassword>,
) -> Result<Api<TokenResponse>, AppError> {
    Ok(Api::ok(
        "If the email is registered, a password reset link has been sent",
        service(&state).forgot_password(input).await?,
    ))
}

async fn reset_password(
    State(state): State<AppState>,
    Json(input): Json<ResetPassword>,
) -> Result<Api<()>, AppError> {
    service(&state).reset_password(input).await?;
    Ok(Api::ok(
        "Password reset successfully; log in with your new password",
        (),
    ))
}

async fn verify_email(
    State(state): State<AppState>,
    Json(input): Json<VerifyEmail>,
) -> Result<Api<()>, AppError> {
    service(&state).verify_email(input).await?;
    Ok(Api::ok("Email address verified successfully", ()))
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
