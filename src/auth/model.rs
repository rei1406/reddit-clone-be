use chrono::{DateTime, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::users::model::User;

/// Password policy: at least 8 chars with an uppercase letter, a number and a
/// special character. Used as a garde `custom` rule so the failure surfaces as a
/// normal 422 field error.
pub const PASSWORD_RULE: &str = "password must be at least 8 characters and include an uppercase letter, a number, and a special character";

pub fn strong_password(value: &str, _: &()) -> garde::Result {
    let has_upper = value.chars().any(char::is_uppercase);
    let has_digit = value.chars().any(|c| c.is_ascii_digit());
    let has_special = value.chars().any(|c| !c.is_alphanumeric());
    if value.len() >= 8 && has_upper && has_digit && has_special {
        Ok(())
    } else {
        Err(garde::Error::new(PASSWORD_RULE))
    }
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct Register {
    #[garde(length(min = 3, max = 20))]
    #[schema(min_length = 3, max_length = 20, example = "eko")]
    pub username: String,
    #[garde(length(min = 1, max = 30))]
    #[schema(min_length = 1, max_length = 30, example = "Eko")]
    pub display_name: String,
    #[garde(length(max = 255), email)]
    #[schema(max_length = 255, example = "eko@example.com")]
    pub email: String,
    /// Password policy: 8+ chars with an uppercase letter, a number and a special character.
    #[garde(custom(strong_password))]
    #[schema(min_length = 8, example = "Hunter2!")]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct Login {
    #[garde(length(max = 255), email)]
    #[schema(max_length = 255, example = "eko@example.com")]
    pub email: String,
    #[garde(length(min = 1))]
    #[schema(min_length = 1, example = "Hunter2!")]
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct GoogleCallbackQuery {
    /// Present unless the user cancelled the consent screen (then `error` is set).
    pub code: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ForgotPassword {
    #[garde(length(max = 255), email)]
    #[schema(max_length = 255, example = "eko@example.com")]
    pub email: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ResetPassword {
    #[garde(length(min = 1))]
    #[schema(min_length = 1, example = "6f1c...")]
    pub token: String,
    /// Password policy: 8+ chars with an uppercase letter, a number and a special character.
    #[garde(custom(strong_password))]
    #[schema(min_length = 8, example = "Hunter2!")]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct VerifyEmail {
    #[garde(length(min = 1))]
    #[schema(min_length = 1, example = "6f1c...")]
    pub token: String,
}

/// Issued after login / Google sign-in.
#[derive(Debug, Serialize, ToSchema)]
pub struct AuthResponse {
    #[schema(example = "eyJhbGciOi...")]
    pub access_token: String,
    #[schema(example = "Bearer")]
    pub token_type: &'static str,
    #[schema(example = 3600)]
    pub expires_in: i64,
    pub user: User,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct RegisterResponse {
    pub user: User,
    /// Returned here because email delivery is not wired up yet; the client should
    /// otherwise receive this by email only.
    #[schema(example = "6f1c...")]
    pub email_verification_token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct TokenResponse {
    #[schema(example = "OK")]
    pub message: &'static str,
    /// Present only while email delivery is stubbed (see the service).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
}
