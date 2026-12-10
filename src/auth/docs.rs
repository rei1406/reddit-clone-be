//! OpenAPI contribution for the `auth` feature. Merged into the root doc by
//! `crate::docs`. Reuses the `User` schema defined by the `users` feature.

use utoipa::OpenApi;

use crate::auth::model::{
    AuthResponse, ForgotPassword, GoogleCallbackQuery, Login, Register, RegisterResponse,
    ResetPassword, TokenResponse, VerifyEmail,
};
use crate::response::ApiResponse;

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::auth::controller::register,
        crate::auth::controller::login,
        crate::auth::controller::google_start,
        crate::auth::controller::google_callback,
        crate::auth::controller::forgot_password,
        crate::auth::controller::reset_password,
        crate::auth::controller::verify_email,
    ),
    components(schemas(
        Register,
        Login,
        GoogleCallbackQuery,
        ForgotPassword,
        ResetPassword,
        VerifyEmail,
        AuthResponse,
        RegisterResponse,
        TokenResponse,
        ApiResponse<AuthResponse>,
        ApiResponse<RegisterResponse>,
        ApiResponse<TokenResponse>,
        ApiResponse<serde_json::Value>,
    ))
)]
pub struct AuthApi;
