use chrono::{DateTime, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Deserialize, Validate)]
pub struct Register {
    #[garde(length(min = 3, max = 20))]
    pub username: String,
    #[garde(length(min = 1, max = 30))]
    pub display_name: String,
    #[garde(length(max = 255), email)]
    pub email: String,
    /// Password policy: 8+ chars with an uppercase letter, a number and a special character.
    #[garde(custom(strong_password))]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct Login {
    #[garde(length(max = 255), email)]
    pub email: String,
    #[garde(length(min = 1))]
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct GoogleCallbackQuery {
    /// Present unless the user cancelled the consent screen (then `error` is set).
    pub code: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ForgotPassword {
    #[garde(length(max = 255), email)]
    pub email: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ResetPassword {
    #[garde(length(min = 1))]
    pub token: String,
    /// Password policy: 8+ chars with an uppercase letter, a number and a special character.
    #[garde(custom(strong_password))]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct VerifyEmail {
    #[garde(length(min = 1))]
    pub token: String,
}

/// Issued after login / Google sign-in.
#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub user: User,
}

#[derive(Debug, Serialize)]
pub struct RegisterResponse {
    pub user: User,
    /// Returned here because email delivery is not wired up yet; the client should
    /// otherwise receive this by email only.
    pub email_verification_token: String,
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub message: &'static str,
    /// Present only while email delivery is stubbed (see the service).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
}
