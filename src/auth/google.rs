use serde::Deserialize;

use crate::error::AppError;

pub struct GoogleUser {
    pub sub: String,
    pub email: String,
    pub email_verified: bool,
}

/// Google's OAuth consent screen for the authorization-code flow.
pub fn authorize_url(client_id: &str, redirect_uri: &str, state: &str) -> String {
    let mut url = url::Url::parse("https://accounts.google.com/o/oauth2/v2/auth")
        .expect("static Google auth URL is valid");
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", state)
        .append_pair("access_type", "online")
        .append_pair("prompt", "select_account");
    url.into()
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct UserInfo {
    sub: String,
    email: Option<String>,
    email_verified: Option<bool>,
}

/// Exchanges an authorization code for tokens (server-to-server, authenticated
/// with the client secret), then fetches the profile from Google's userinfo API.
pub async fn exchange_code(
    code: &str,
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
) -> Result<GoogleUser, AppError> {
    let client = reqwest::Client::new();

    let token_response = client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await
        .map_err(|err| {
            tracing::error!("google token exchange request failed: {err}");
            AppError::unauthorized("Could not reach Google to complete sign-in; please try again")
        })?;

    if !token_response.status().is_success() {
        tracing::warn!("google token exchange rejected: {}", token_response.status());
        return Err(AppError::unauthorized(
            "Google rejected the sign-in attempt; please start again",
        ));
    }

    let token: TokenResponse = token_response.json().await.map_err(|err| {
        tracing::error!("google token exchange decode failed: {err}");
        AppError::unauthorized("Google returned an unreadable token response; please try again")
    })?;

    let info: UserInfo = client
        .get("https://www.googleapis.com/oauth2/v3/userinfo")
        .bearer_auth(&token.access_token)
        .send()
        .await
        .map_err(|err| {
            tracing::error!("google userinfo request failed: {err}");
            AppError::unauthorized("Could not fetch your Google profile; please try again")
        })?
        .error_for_status()
        .map_err(|err| {
            tracing::error!("google userinfo rejected: {err}");
            AppError::unauthorized("Google refused to share your profile; please try again")
        })?
        .json()
        .await
        .map_err(|err| {
            tracing::error!("google userinfo decode failed: {err}");
            AppError::unauthorized("Google returned an unreadable profile; please try again")
        })?;

    Ok(GoogleUser {
        sub: info.sub,
        email: info
            .email
            .ok_or_else(|| AppError::unauthorized("Your Google account has no email address"))?,
        email_verified: info.email_verified.unwrap_or(false),
    })
}
