use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::users::model::User;

const COLUMNS: &str = "id, username, email, password_hash, email_verified_at, display_name, \
     bio, avatar_url, banner_url, post_karma, comment_karma, award_karma, role, \
     is_suspended, suspended_until, is_shadowbanned, created_at, updated_at, deleted_at";

pub struct AuthRepository {
    db: PgPool,
}

impl AuthRepository {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn find_by_email(&self, email: &str) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "SELECT {COLUMNS} FROM users WHERE LOWER(email) = LOWER($1) AND deleted_at IS NULL"
        ))
        .bind(email)
        .fetch_optional(&self.db)
        .await
    }

    pub async fn find_by_username(&self, username: &str) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "SELECT {COLUMNS} FROM users WHERE LOWER(username) = LOWER($1) AND deleted_at IS NULL"
        ))
        .bind(username)
        .fetch_optional(&self.db)
        .await
    }

    /// Inserts a user. `password_hash` is `None` for OAuth-only accounts.
    pub async fn insert_user(
        &self,
        username: &str,
        display_name: &str,
        email: &str,
        password_hash: Option<&str>,
    ) -> Result<User, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "INSERT INTO users (username, display_name, email, password_hash)
             VALUES ($1, $2, $3, $4) RETURNING {COLUMNS}"
        ))
        .bind(username)
        .bind(display_name)
        .bind(email)
        .bind(password_hash)
        .fetch_one(&self.db)
        .await
    }

    pub async fn set_password_hash(&self, user_id: Uuid, hash: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE users SET password_hash = $2, updated_at = NOW() WHERE id = $1")
            .bind(user_id)
            .bind(hash)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    pub async fn mark_email_verified(&self, user_id: Uuid) -> Result<(), sqlx::Error> {
        sqlx::query(
            "UPDATE users SET email_verified_at = COALESCE(email_verified_at, NOW()), \
             updated_at = NOW() WHERE id = $1",
        )
        .bind(user_id)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn find_identity(
        &self,
        provider: &str,
        provider_user_id: &str,
    ) -> Result<Option<Uuid>, sqlx::Error> {
        sqlx::query_scalar::<_, Uuid>(
            "SELECT user_id FROM user_identities WHERE provider = $1 AND provider_user_id = $2",
        )
        .bind(provider)
        .bind(provider_user_id)
        .fetch_optional(&self.db)
        .await
    }

    pub async fn insert_identity(
        &self,
        user_id: Uuid,
        provider: &str,
        provider_user_id: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO user_identities (user_id, provider, provider_user_id) VALUES ($1, $2, $3)
             ON CONFLICT (provider, provider_user_id) DO NOTHING",
        )
        .bind(user_id)
        .bind(provider)
        .bind(provider_user_id)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub async fn insert_token(
        &self,
        user_id: Uuid,
        kind: &str,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO auth_tokens (user_id, kind, token_hash, expires_at) VALUES ($1, $2, $3, $4)",
        )
        .bind(user_id)
        .bind(kind)
        .bind(token_hash)
        .bind(expires_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    /// Marks the token used and returns its owner, or `None` if it is unknown,
    /// already used or expired. The single UPDATE keeps it race-free.
    pub async fn consume_token(
        &self,
        kind: &str,
        token_hash: &str,
    ) -> Result<Option<Uuid>, sqlx::Error> {
        sqlx::query_scalar::<_, Uuid>(
            "UPDATE auth_tokens SET used_at = NOW() \
             WHERE kind = $1 AND token_hash = $2 AND used_at IS NULL AND expires_at > NOW() \
             RETURNING user_id",
        )
        .bind(kind)
        .bind(token_hash)
        .fetch_optional(&self.db)
        .await
    }

    pub async fn get_user(&self, id: Uuid) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "SELECT {COLUMNS} FROM users WHERE id = $1 AND deleted_at IS NULL"
        ))
        .bind(id)
        .fetch_optional(&self.db)
        .await
    }
}
