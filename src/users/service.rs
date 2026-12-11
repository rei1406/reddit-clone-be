use garde::Validate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::response::FieldError;
use crate::storage::keys::{is_valid_key, UploadKind};
use crate::storage::service::StorageService;

use super::model::{ConfirmUpload, CreateUser, PresignUpload, UploadTicket, User};
use super::repository::UserRepository;

pub struct UserService {
    repo: UserRepository,
    storage: Option<StorageService>,
}

impl UserService {
    pub fn new(db: PgPool, storage: Option<StorageService>) -> Self {
        Self {
            repo: UserRepository::new(db),
            storage,
        }
    }

    pub async fn list(&self) -> Result<Vec<User>, AppError> {
        Ok(self.repo.list().await?)
    }

    pub async fn get(&self, id: Uuid) -> Result<User, AppError> {
        self.repo
            .find(id)
            .await?
            .ok_or_else(|| AppError::not_found("No user exists with the given id"))
    }

    pub async fn create(&self, input: CreateUser) -> Result<User, AppError> {
        input.validate()?;
        Ok(self.repo.create(&input).await?)
    }

    /// Mints a presigned PUT for the user's own avatar/banner. The client uploads
    /// to `upload_url`, then calls `confirm_image` with the returned `key`.
    pub async fn presign_image(
        &self,
        kind: UploadKind,
        user_id: Uuid,
        input: PresignUpload,
    ) -> Result<UploadTicket, AppError> {
        input.validate()?;
        let storage = self.storage()?;
        let put = storage.presign_put(kind, user_id, &input.content_type).await?;
        Ok(UploadTicket {
            public_url: storage.public_url(&put.key),
            key: put.key,
            upload_url: put.upload_url,
            expires_in: put.expires_in,
        })
    }

    /// Persists the CloudFront URL after a successful upload. The key must be one
    /// we could have minted for this user, so a client cannot store a URL for
    /// someone else's object or an arbitrary path.
    pub async fn confirm_image(
        &self,
        kind: UploadKind,
        user_id: Uuid,
        input: ConfirmUpload,
    ) -> Result<User, AppError> {
        input.validate()?;
        let storage = self.storage()?;
        if !is_valid_key(kind, user_id, &input.key) {
            return Err(AppError::Validation(vec![FieldError::new(
                "key",
                "key does not match a pending upload for this user",
            )]));
        }
        let column = match kind {
            UploadKind::Avatar => "avatar_url",
            UploadKind::Banner => "banner_url",
            _ => return Err(AppError::internal("Unsupported upload type")),
        };
        // shortcut: the previous object is left in the bucket (each upload gets a
        // fresh UUID key). Add old-key deletion when storage cost matters.
        self.repo
            .set_image_url(user_id, column, &storage.public_url(&input.key))
            .await?
            .ok_or_else(|| AppError::not_found("The user being updated no longer exists"))
    }

    fn storage(&self) -> Result<&StorageService, AppError> {
        self.storage.as_ref().ok_or_else(|| {
            AppError::unavailable(
                "File uploads are disabled because S3/CDN storage is not configured",
            )
        })
    }
}
