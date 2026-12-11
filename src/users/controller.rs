use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::guard::AuthUser;
use crate::error::AppError;
use crate::response::Api;
use crate::storage::keys::UploadKind;

use super::model::{ConfirmUpload, CreateUser, PresignUpload, UploadTicket, User};
use super::service::UserService;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(list).post(create))
        .route("/users/profile", get(profile))
        .route("/users/{id}", get(get_one))
        .route("/users/profile/avatar/presign", post(presign_avatar))
        .route("/users/profile/avatar", put(confirm_avatar))
        .route("/users/profile/banner/presign", post(presign_banner))
        .route("/users/profile/banner", put(confirm_banner))
}

fn service(state: &AppState) -> UserService {
    UserService::new(state.db.clone(), state.storage.clone())
}

async fn list(State(state): State<AppState>) -> Result<Api<Vec<User>>, AppError> {
    let users = service(&state).list().await?;
    Ok(Api::ok("All users retrieved successfully", users))
}

async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Api<User>, AppError> {
    let user = service(&state).get(id).await?;
    Ok(Api::ok("User retrieved successfully", user))
}

async fn profile(State(state): State<AppState>, auth: AuthUser) -> Result<Api<User>, AppError> {
    let user = service(&state).get(auth.user_id).await?;
    Ok(Api::ok("Your profile retrieved successfully", user))
}

async fn create(
    State(state): State<AppState>,
    Json(input): Json<CreateUser>,
) -> Result<Api<User>, AppError> {
    let user = service(&state).create(input).await?;
    Ok(Api::created("User account created successfully", user))
}

async fn presign_avatar(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PresignUpload>,
) -> Result<Api<UploadTicket>, AppError> {
    let ticket = service(&state)
        .presign_image(UploadKind::Avatar, auth.user_id, input)
        .await?;
    Ok(Api::ok(
        "Avatar upload URL created; upload the image bytes to upload_url, then confirm with the returned key",
        ticket,
    ))
}

async fn confirm_avatar(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ConfirmUpload>,
) -> Result<Api<User>, AppError> {
    let user = service(&state)
        .confirm_image(UploadKind::Avatar, auth.user_id, input)
        .await?;
    Ok(Api::ok("Avatar updated successfully", user))
}

async fn presign_banner(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PresignUpload>,
) -> Result<Api<UploadTicket>, AppError> {
    let ticket = service(&state)
        .presign_image(UploadKind::Banner, auth.user_id, input)
        .await?;
    Ok(Api::ok(
        "Banner upload URL created; upload the image bytes to upload_url, then confirm with the returned key",
        ticket,
    ))
}

async fn confirm_banner(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ConfirmUpload>,
) -> Result<Api<User>, AppError> {
    let user = service(&state)
        .confirm_image(UploadKind::Banner, auth.user_id, input)
        .await?;
    Ok(Api::ok("Banner updated successfully", user))
}
