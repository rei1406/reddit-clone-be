use chrono::{DateTime, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::storage::keys::{extension_for, UploadKind};

/// Representative `User` for the OpenAPI schema (used by the docs only).
pub fn user_example() -> serde_json::Value {
    serde_json::json!({
        "id": "3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f",
        "username": "eko",
        "email": "eko@example.com",
        "email_verified_at": null,
        "display_name": "Eko",
        "bio": null,
        "avatar_url": null,
        "banner_url": null,
        "post_karma": 0,
        "comment_karma": 0,
        "award_karma": 0,
        "role": "user",
        "is_suspended": false,
        "suspended_until": null,
        "is_shadowbanned": false,
        "created_at": "2026-01-01T00:00:00Z",
        "updated_at": "2026-01-01T00:00:00Z",
        "deleted_at": null
    })
}

#[derive(Debug, Serialize, sqlx::FromRow, ToSchema)]
#[schema(example = user_example)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: Option<String>,
    pub email_verified_at: Option<DateTime<Utc>>,
    pub display_name: Option<String>,
    pub bio: Option<String>,
    pub avatar_url: Option<String>,
    pub banner_url: Option<String>,
    pub post_karma: i32,
    pub comment_karma: i32,
    pub award_karma: i32,
    pub role: String,
    pub is_suspended: bool,
    pub suspended_until: Option<DateTime<Utc>>,
    pub is_shadowbanned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct CreateUser {
    #[garde(length(min = 1, max = 20))]
    #[schema(min_length = 1, max_length = 20, example = "eko")]
    pub username: String,
    #[garde(length(max = 255), email)]
    #[schema(max_length = 255, example = "eko@example.com")]
    pub email: String,
}

/// Garde rule for avatar/banner uploads: only image types we accept. Shares the
/// allowlist with the storage key builder.
pub fn upload_image_type(value: &str, _: &()) -> garde::Result {
    if extension_for(UploadKind::Avatar, value).is_some() {
        Ok(())
    } else {
        Err(garde::Error::new("unsupported image content type"))
    }
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct PresignUpload {
    /// One of `image/jpeg`, `image/png`, `image/webp`, `image/gif`.
    #[garde(custom(upload_image_type))]
    #[schema(pattern = r"^image/(jpeg|png|webp|gif)$", example = "image/png")]
    pub content_type: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ConfirmUpload {
    /// The object key from the presign response (must be one we minted).
    #[garde(length(min = 1))]
    #[schema(min_length = 1, example = "avatars/3f1c.../a1b2....png")]
    pub key: String,
}

/// Returned when minting a presigned PUT: upload to `upload_url`, then confirm
/// with `key`; `public_url` is the CloudFront link that will be stored.
#[derive(Debug, Serialize, ToSchema)]
pub struct UploadTicket {
    #[schema(example = "avatars/3f1c.../a1b2....png")]
    pub key: String,
    /// Presigned S3 PUT URL; upload the bytes here first.
    #[schema(example = "https://bucket.s3.amazonaws.com/...")]
    pub upload_url: String,
    /// Stable public URL (stored on the user) served via CloudFront.
    #[schema(example = "https://cdn.example.com/avatars/3f1c.../a1b2....png")]
    pub public_url: String,
    #[schema(example = 900)]
    pub expires_in: u64,
}
