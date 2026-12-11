use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use chrono::{Duration, Utc};
use garde::Validate;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::config::GoogleOAuth;
use crate::error::AppError;
use crate::response::FieldError;

use super::google;
use super::guard::encode_token;
use super::model::{
    AuthResponse, ForgotPassword, Login, Register, RegisterResponse, ResetPassword, TokenResponse,
    VerifyEmail,
};
use super::repository::AuthRepository;

const KIND_EMAIL_VERIFICATION: &str = "email_verification";
const KIND_PASSWORD_RESET: &str = "password_reset";
const EMAIL_VERIFICATION_TTL_HOURS: i64 = 24;
const PASSWORD_RESET_TTL_HOURS: i64 = 1;

pub struct AuthService {
    repo: AuthRepository,
    jwt_secret: String,
    jwt_ttl_secs: i64,
    google_oauth: Option<GoogleOAuth>,
}

impl AuthService {
    pub fn new(
        db: PgPool,
        jwt_secret: String,
        jwt_ttl_secs: i64,
        google_oauth: Option<GoogleOAuth>,
    ) -> Self {
        Self {
            repo: AuthRepository::new(db),
            jwt_secret,
            jwt_ttl_secs,
            google_oauth,
        }
    }

    pub async fn register(&self, input: Register) -> Result<RegisterResponse, AppError> {
        input.validate()?;

        if self.repo.find_by_username(&input.username).await?.is_some() {
            return Err(duplicate("username", "username is already taken"));
        }
        if self.repo.find_by_email(&input.email).await?.is_some() {
            return Err(duplicate("email", "email is already registered"));
        }

        let hash = hash_password(&input.password)?;
        let user = self
            .repo
            .insert_user(&input.username, &input.display_name, &input.email, Some(&hash))
            .await?;

        let token = self
            .issue_stored_token(user.id, KIND_EMAIL_VERIFICATION, EMAIL_VERIFICATION_TTL_HOURS)
            .await?;

        Ok(RegisterResponse {
            user,
            email_verification_token: token,
        })
    }

    pub async fn login(&self, input: Login) -> Result<AuthResponse, AppError> {
        input.validate()?;

        let user = self
            .repo
            .find_by_email(&input.email)
            .await?
            .ok_or_else(|| {
                AppError::unauthorized("No account is registered with that email address")
            })?;

        let hash = user.password_hash.as_deref().ok_or_else(|| {
            AppError::unauthorized("This account has no password set; sign in with Google instead")
        })?;
        if !verify_password(&input.password, hash) {
            return Err(AppError::unauthorized("The password is incorrect for this account"));
        }
        if user.is_suspended {
            return Err(AppError::forbidden("This account is suspended"));
        }

        self.auth_response(user)
    }

    /// Builds the Google consent URL the browser should be redirected to.
    pub fn google_authorize_url(&self, state: &str) -> Result<String, AppError> {
        let oauth = self.google_oauth.as_ref().ok_or_else(|| {
            AppError::unauthorized("Google sign-in is not configured on this server")
        })?;
        Ok(google::authorize_url(
            &oauth.client_id,
            &oauth.redirect_uri,
            state,
        ))
    }

    /// Handles the OAuth callback: exchanges the code, links/creates the user, and
    /// returns our own access token.
    pub async fn google_callback(&self, code: &str) -> Result<AuthResponse, AppError> {
        let oauth = self.google_oauth.as_ref().ok_or_else(|| {
            AppError::unauthorized("Google sign-in is not configured on this server")
        })?;
        let google_user = google::exchange_code(
            code,
            &oauth.client_id,
            &oauth.client_secret,
            &oauth.redirect_uri,
        )
        .await?;

        let existing = self.repo.find_identity("google", &google_user.sub).await?;
        let user = match existing {
            Some(user_id) => self.repo.get_user(user_id).await?.ok_or_else(|| {
                AppError::unauthorized(
                    "The Google account is linked to a user that no longer exists",
                )
            })?,
            None => {
                let user = match self.repo.find_by_email(&google_user.email).await? {
                    Some(user) => user,
                    None => {
                        let username = self
                            .unique_username(&google_user.email)
                            .await?;
                        self.repo
                            .insert_user(&username, &username, &google_user.email, None)
                            .await?
                    }
                };
                self.repo
                    .insert_identity(user.id, "google", &google_user.sub)
                    .await?;
                if google_user.email_verified {
                    self.repo.mark_email_verified(user.id).await?;
                }
                user
            }
        };

        self.auth_response(user)
    }

    pub async fn forgot_password(&self, input: ForgotPassword) -> Result<TokenResponse, AppError> {
        input.validate()?;

        // Always the same message; only found addresses get a token. (While email
        // is stubbed the token is returned, so this does leak existence — acceptable
        // for dev, remove the token field once delivery lands.)
        let user = self.repo.find_by_email(&input.email).await?;
        let token = match user {
            Some(user) => Some(
                self.issue_stored_token(user.id, KIND_PASSWORD_RESET, PASSWORD_RESET_TTL_HOURS)
                    .await?,
            ),
            None => None,
        };

        let expires_at = token
            .as_ref()
            .map(|_| Utc::now() + Duration::hours(PASSWORD_RESET_TTL_HOURS));

        Ok(TokenResponse {
            message: "if the email is registered, a reset link has been sent",
            token,
            expires_at,
        })
    }

    pub async fn reset_password(&self, input: ResetPassword) -> Result<(), AppError> {
        input.validate()?;

        let user_id = self
            .repo
            .consume_token(KIND_PASSWORD_RESET, &hash_token(&input.token))
            .await?
            .ok_or_else(|| {
                AppError::unauthorized(
                    "The password reset token is invalid, expired, or already used",
                )
            })?;

        let hash = hash_password(&input.password)?;
        self.repo.set_password_hash(user_id, &hash).await?;
        Ok(())
    }

    pub async fn verify_email(&self, input: VerifyEmail) -> Result<(), AppError> {
        input.validate()?;

        let user_id = self
            .repo
            .consume_token(KIND_EMAIL_VERIFICATION, &hash_token(&input.token))
            .await?
            .ok_or_else(|| {
                AppError::unauthorized(
                    "The email verification token is invalid, expired, or already used",
                )
            })?;

        self.repo.mark_email_verified(user_id).await?;
        Ok(())
    }

    fn auth_response(&self, user: crate::users::model::User) -> Result<AuthResponse, AppError> {
        Ok(AuthResponse {
            access_token: encode_token(user.id, &self.jwt_secret, self.jwt_ttl_secs)?,
            token_type: "Bearer",
            expires_in: self.jwt_ttl_secs,
            user,
        })
    }

    async fn issue_stored_token(
        &self,
        user_id: Uuid,
        kind: &str,
        ttl_hours: i64,
    ) -> Result<String, AppError> {
        let token = random_token();
        self.repo
            .insert_token(user_id, kind, &hash_token(&token), Utc::now() + Duration::hours(ttl_hours))
            .await?;
        Ok(token)
    }

    /// Derives a username from the email local-part, adding a suffix until free.
    async fn unique_username(&self, email: &str) -> Result<String, AppError> {
        let local = email.split('@').next().unwrap_or("user");
        let base: String = local
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .take(15)
            .collect();
        let base = if base.is_empty() { "user".to_string() } else { base };

        let mut candidate = base.clone();
        let mut suffix = 1;
        while self.repo.find_by_username(&candidate).await?.is_some() {
            candidate = format!("{base}{suffix}");
            suffix += 1;
        }
        Ok(candidate)
    }
}

fn duplicate(field: &str, message: &str) -> AppError {
    AppError::Validation(vec![FieldError::new(field, message)])
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|err| {
            tracing::error!("failed to hash password: {err}");
            AppError::internal("Could not securely hash the password")
        })
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

pub fn random_token() -> String {
    use argon2::password_hash::rand_core::RngCore;
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_token(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hash_round_trip() {
        let hash = hash_password("Passw0rd!").unwrap();
        assert!(verify_password("Passw0rd!", &hash));
        assert!(!verify_password("wrong", &hash));
    }

    #[test]
    fn tokens_are_random_and_hash_is_stable() {
        assert_ne!(random_token(), random_token());
        assert_eq!(hash_token("abc"), hash_token("abc"));
    }
}
