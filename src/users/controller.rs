use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use uuid::Uuid;

use crate::app::AppState;
use crate::auth::guard::AuthUser;
use crate::docs::{ApiError, ApiValidationError};
use crate::error::AppError;
use crate::response::{Api, ApiResponse};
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

#[utoipa::path(
    get, path = "/users", tag = "users",
    responses(
        (status = 200, description = "All users", body = ApiResponse<Vec<User>>,
         example = json!({
            "status_code": 200,
            "message": "Users retrieved",
            "data": [crate::users::model::user_example()]
         }))
    )
)]
async fn list(State(state): State<AppState>) -> Result<Api<Vec<User>>, AppError> {
    let users = service(&state).list().await?;
    Ok(Api::ok("Users retrieved", users))
}

#[utoipa::path(
    get, path = "/users/{id}", tag = "users",
    params(("id" = Uuid, Path, description = "User id")),
    responses(
        (status = 200, description = "The user", body = ApiResponse<User>,
         example = json!({
            "status_code": 200,
            "message": "User retrieved",
            "data": crate::users::model::user_example()
         })),
        (status = 404, description = "No user with that id", body = ApiError,
         example = json!({
            "status_code": 404,
            "message": "not found",
            "data": null
         }))
    )
)]
async fn get_one(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Api<User>, AppError> {
    let user = service(&state).get(id).await?;
    Ok(Api::ok("User retrieved", user))
}

/// The current user, resolved from the bearer token (401 if missing/invalid).
#[utoipa::path(
    get, path = "/users/profile", tag = "users",
    security(("bearer" = [])),
    responses(
        (status = 200, description = "The current user", body = ApiResponse<User>,
         example = json!({
            "status_code": 200,
            "message": "Profile retrieved",
            "data": crate::users::model::user_example()
         })),
        (status = 401, description = "Missing or invalid token", body = ApiError,
         example = json!({
            "status_code": 401,
            "message": "unauthorized",
            "data": null
         }))
    )
)]
async fn profile(State(state): State<AppState>, auth: AuthUser) -> Result<Api<User>, AppError> {
    let user = service(&state).get(auth.user_id).await?;
    Ok(Api::ok("Profile retrieved", user))
}

#[utoipa::path(
    post, path = "/users", tag = "users",
    request_body(content = CreateUser, description = "New account: 1-20 char username, valid email",
        example = json!({ "username": "eko", "email": "eko@example.com" })),
    responses(
        (status = 201, description = "User created", body = ApiResponse<User>,
         example = json!({
            "status_code": 201,
            "message": "User created",
            "data": crate::users::model::user_example()
         })),
        (status = 422, description = "Username or email failed validation", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "username", "message": "length is lower than 1" },
                { "field": "email", "message": "not a valid email: value is missing `@`" }
            ]
         }))
    )
)]
async fn create(
    State(state): State<AppState>,
    Json(input): Json<CreateUser>,
) -> Result<Api<User>, AppError> {
    let user = service(&state).create(input).await?;
    Ok(Api::created("User created", user))
}

#[utoipa::path(
    post, path = "/users/profile/avatar/presign", tag = "users",
    security(("bearer" = [])),
    request_body(content = PresignUpload, description = "Content type of the image to upload; must be image/jpeg, image/png, image/webp or image/gif",
        example = json!({ "content_type": "image/png" })),
    responses(
        (status = 200, description = "Presigned PUT for the avatar; upload the bytes to `upload_url`, then confirm with `key`",
         body = ApiResponse<UploadTicket>,
         example = json!({
            "status_code": 200,
            "message": "Avatar upload URL created",
            "data": {
                "key": "avatars/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/9d2e7a41c8b34f60a5e1.png",
                "upload_url": "https://reddit-clone-media.s3.us-east-1.amazonaws.com/avatars/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/9d2e7a41c8b34f60a5e1.png?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Expires=900&X-Amz-Signature=...",
                "public_url": "https://d111111abcdef8.cloudfront.net/avatars/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/9d2e7a41c8b34f60a5e1.png",
                "expires_in": 900
            }
         })),
        (status = 401, description = "Missing or invalid token", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         })),
        (status = 422, description = "Unsupported image content type", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "content_type", "message": "unsupported image content type" }
            ]
         })),
        (status = 503, description = "File uploads are disabled (S3/CDN not configured)", body = ApiError,
         example = json!({
            "status_code": 503, "message": "service unavailable", "data": null
         }))
    )
)]
async fn presign_avatar(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PresignUpload>,
) -> Result<Api<UploadTicket>, AppError> {
    let ticket = service(&state)
        .presign_image(UploadKind::Avatar, auth.user_id, input)
        .await?;
    Ok(Api::ok("Avatar upload URL created", ticket))
}

#[utoipa::path(
    put, path = "/users/profile/avatar", tag = "users",
    security(("bearer" = [])),
    request_body(content = ConfirmUpload, description = "The `key` returned by the matching presign endpoint, after the bytes were PUT to `upload_url`",
        example = json!({ "key": "avatars/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/9d2e7a41c8b34f60a5e1.png" })),
    responses(
        (status = 200, description = "Avatar stored; the updated user", body = ApiResponse<User>,
         example = json!({
            "status_code": 200,
            "message": "Avatar updated",
            "data": crate::users::model::user_example()
         })),
        (status = 401, description = "Missing or invalid token", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         })),
        (status = 422, description = "Key is empty or was not minted for this user", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "key", "message": "key does not match a pending upload for this user" }
            ]
         }))
    )
)]
async fn confirm_avatar(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ConfirmUpload>,
) -> Result<Api<User>, AppError> {
    let user = service(&state)
        .confirm_image(UploadKind::Avatar, auth.user_id, input)
        .await?;
    Ok(Api::ok("Avatar updated", user))
}

#[utoipa::path(
    post, path = "/users/profile/banner/presign", tag = "users",
    security(("bearer" = [])),
    request_body(content = PresignUpload, description = "Content type of the image to upload; must be image/jpeg, image/png, image/webp or image/gif",
        example = json!({ "content_type": "image/png" })),
    responses(
        (status = 200, description = "Presigned PUT for the banner; upload the bytes to `upload_url`, then confirm with `key`",
         body = ApiResponse<UploadTicket>,
         example = json!({
            "status_code": 200,
            "message": "Banner upload URL created",
            "data": {
                "key": "banners/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/2a7f0c93d5b84e119c3a.jpg",
                "upload_url": "https://reddit-clone-media.s3.us-east-1.amazonaws.com/banners/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/2a7f0c93d5b84e119c3a.jpg?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Expires=900&X-Amz-Signature=...",
                "public_url": "https://d111111abcdef8.cloudfront.net/banners/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/2a7f0c93d5b84e119c3a.jpg",
                "expires_in": 900
            }
         })),
        (status = 401, description = "Missing or invalid token", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         })),
        (status = 422, description = "Unsupported image content type", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "content_type", "message": "unsupported image content type" }
            ]
         })),
        (status = 503, description = "File uploads are disabled (S3/CDN not configured)", body = ApiError,
         example = json!({
            "status_code": 503, "message": "service unavailable", "data": null
         }))
    )
)]
async fn presign_banner(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PresignUpload>,
) -> Result<Api<UploadTicket>, AppError> {
    let ticket = service(&state)
        .presign_image(UploadKind::Banner, auth.user_id, input)
        .await?;
    Ok(Api::ok("Banner upload URL created", ticket))
}

#[utoipa::path(
    put, path = "/users/profile/banner", tag = "users",
    security(("bearer" = [])),
    request_body(content = ConfirmUpload, description = "The `key` returned by the matching presign endpoint, after the bytes were PUT to `upload_url`",
        example = json!({ "key": "avatars/3f1c9b2e-6b1a-4c2d-8e3f-1a2b3c4d5e6f/9d2e7a41c8b34f60a5e1.png" })),
    responses(
        (status = 200, description = "Banner stored; the updated user", body = ApiResponse<User>,
         example = json!({
            "status_code": 200,
            "message": "Banner updated",
            "data": crate::users::model::user_example()
         })),
        (status = 401, description = "Missing or invalid token", body = ApiError,
         example = json!({
            "status_code": 401, "message": "unauthorized", "data": null
         })),
        (status = 422, description = "Key is empty or was not minted for this user", body = ApiValidationError,
         example = json!({
            "status_code": 422,
            "message": "validation failed",
            "data": null,
            "errors": [
                { "field": "key", "message": "key does not match a pending upload for this user" }
            ]
         }))
    )
)]
async fn confirm_banner(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ConfirmUpload>,
) -> Result<Api<User>, AppError> {
    let user = service(&state)
        .confirm_image(UploadKind::Banner, auth.user_id, input)
        .await?;
    Ok(Api::ok("Banner updated", user))
}
