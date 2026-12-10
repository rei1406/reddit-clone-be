use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::guard::AuthUser;
use crate::error::AppError;
use crate::response::Api;

use super::model::{CreateUser, User};
use super::service::UserService;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(list).post(create))
        .route("/users/profile", get(profile))
        .route("/users/{id}", get(get_one))
}

async fn list(State(state): State<AppState>) -> Result<Api<Vec<User>>, AppError> {
    let users = UserService::new(state.db).list().await?;
    Ok(Api::ok(users))
}

async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Api<User>, AppError> {
    let user = UserService::new(state.db).get(id).await?;
    Ok(Api::ok(user))
}

/// The current user, resolved from the bearer token (401 if missing/invalid).
async fn profile(State(state): State<AppState>, auth: AuthUser) -> Result<Api<User>, AppError> {
    let user = UserService::new(state.db).get(auth.user_id).await?;
    Ok(Api::ok(user))
}

async fn create(
    State(state): State<AppState>,
    Json(input): Json<CreateUser>,
) -> Result<Api<User>, AppError> {
    let user = UserService::new(state.db).create(input).await?;
    Ok(Api::created(user))
}
