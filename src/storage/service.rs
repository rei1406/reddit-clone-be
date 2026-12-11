use std::time::Duration;

use aws_sdk_s3::presigning::PresigningConfig;
use aws_sdk_s3::Client;
use uuid::Uuid;

use crate::config::StorageConfig;
use crate::error::AppError;

use super::keys::{self, UploadKind};

/// Mints presigned PUT URLs into the private bucket and builds the public
/// CloudFront URL stored in the database. Cloning is cheap (the client is an Arc).
#[derive(Clone)]
pub struct StorageService {
    client: Client,
    bucket: String,
    cdn_base_url: String,
    expiry: Duration,
}

/// A presigned upload plus where the object will live once it is uploaded.
pub struct PresignedPut {
    pub key: String,
    pub upload_url: String,
    pub expires_in: u64,
}

impl StorageService {
    pub async fn new(config: &StorageConfig) -> Self {
        let sdk_config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(aws_sdk_s3::config::Region::new(config.region.clone()))
            .load()
            .await;
        Self {
            client: Client::new(&sdk_config),
            bucket: config.bucket.clone(),
            cdn_base_url: config.cdn_base_url.trim_end_matches('/').to_string(),
            expiry: Duration::from_secs(config.presign_expiry_secs),
        }
    }

    /// Mints a fresh key for `kind`/`owner_id` and returns a presigned PUT for it.
    pub async fn presign_put(
        &self,
        kind: UploadKind,
        owner_id: Uuid,
        content_type: &str,
    ) -> Result<PresignedPut, AppError> {
        let ext = keys::extension_for(kind, content_type).ok_or_else(|| {
            AppError::Validation(vec![crate::response::FieldError::new(
                "content_type",
                "content_type must be one of image/jpeg, image/png, image/webp or image/gif",
            )])
        })?;
        let key = kind.key(owner_id, ext);

        let presign_config = PresigningConfig::expires_in(self.expiry).map_err(|err| {
            tracing::error!("invalid presign expiry: {err}");
            AppError::internal("Upload configuration is invalid")
        })?;
        let request = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(&key)
            .content_type(content_type)
            .presigned(presign_config)
            .await
            .map_err(|err| {
                tracing::error!("failed to presign upload: {err}");
                AppError::internal("Could not create the upload URL")
            })?;

        Ok(PresignedPut {
            key,
            upload_url: request.uri().to_string(),
            expires_in: self.expiry.as_secs(),
        })
    }

    /// The fixed CDN URL to persist. CloudFront + OAC serve the private bucket.
    pub fn public_url(&self, key: &str) -> String {
        format!("{}/{}", self.cdn_base_url, key)
    }
}
