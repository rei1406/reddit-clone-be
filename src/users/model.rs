use chrono::{DateTime, Utc};
use garde::Validate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::storage::keys::{extension_for, UploadKind};

#[derive(Debug, Serialize, sqlx::FromRow)]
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

#[derive(Debug, Deserialize, Validate)]
pub struct CreateUser {
    #[garde(length(min = 1, max = 20))]
    pub username: String,
    #[garde(length(max = 255), email)]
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

#[derive(Debug, Deserialize, Validate)]
pub struct PresignUpload {
    /// One of `image/jpeg`, `image/png`, `image/webp`, `image/gif`.
    #[garde(custom(upload_image_type))]
    pub content_type: String,
}

#[derive(Debug, Deserialize, Validate)]
pub struct ConfirmUpload {
    /// The object key from the presign response (must be one we minted).
    #[garde(length(min = 1))]
    pub key: String,
}

/// Returned when minting a presigned PUT: upload to `upload_url`, then confirm
/// with `key`; `public_url` is the CloudFront link that will be stored.
#[derive(Debug, Serialize)]
pub struct UploadTicket {
    pub key: String,
    /// Presigned S3 PUT URL; upload the bytes here first.
    pub upload_url: String,
    /// Stable public URL (stored on the user) served via CloudFront.
    pub public_url: String,
    pub expires_in: u64,
}
