use sqlx::PgPool;
use uuid::Uuid;

use super::model::{CreateUser, User};

const COLUMNS: &str = "id, username, email, password_hash, email_verified_at, display_name, \
     bio, avatar_url, banner_url, post_karma, comment_karma, award_karma, role, \
     is_suspended, suspended_until, is_shadowbanned, created_at, updated_at, deleted_at";

pub struct UserRepository {
    db: PgPool,
}

impl UserRepository {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn list(&self) -> Result<Vec<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "SELECT {COLUMNS} FROM users WHERE deleted_at IS NULL ORDER BY created_at"
        ))
        .fetch_all(&self.db)
        .await
    }

    pub async fn find(&self, id: Uuid) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "SELECT {COLUMNS} FROM users WHERE id = $1 AND deleted_at IS NULL"
        ))
        .bind(id)
        .fetch_optional(&self.db)
        .await
    }

    pub async fn create(&self, input: &CreateUser) -> Result<User, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "INSERT INTO users (username, email) VALUES ($1, $2) RETURNING {COLUMNS}"
        ))
        .bind(&input.username)
        .bind(&input.email)
        .fetch_one(&self.db)
        .await
    }

    /// Sets a profile image URL (`avatar_url` or `banner_url`). The column name is
    /// a compile-time constant chosen by the caller, never user input.
    pub async fn set_image_url(
        &self,
        id: Uuid,
        column: &str,
        url: &str,
    ) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(&format!(
            "UPDATE users SET {column} = $2, updated_at = NOW() WHERE id = $1 AND deleted_at IS NULL \
             RETURNING {COLUMNS}"
        ))
        .bind(id)
        .bind(url)
        .fetch_optional(&self.db)
        .await
    }
}
