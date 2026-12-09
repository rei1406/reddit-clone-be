use garde::Validate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;

use super::model::{CreateUser, User};
use super::repository::UserRepository;

pub struct UserService {
    repo: UserRepository,
}

impl UserService {
    pub fn new(db: PgPool) -> Self {
        Self {
            repo: UserRepository::new(db),
        }
    }

    pub async fn list(&self) -> Result<Vec<User>, AppError> {
        Ok(self.repo.list().await?)
    }

    pub async fn get(&self, id: Uuid) -> Result<User, AppError> {
        self.repo.find(id).await?.ok_or(AppError::NotFound)
    }

    pub async fn create(&self, input: CreateUser) -> Result<User, AppError> {
        input.validate()?;
        Ok(self.repo.create(&input).await?)
    }
}
