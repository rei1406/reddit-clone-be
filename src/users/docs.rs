//! OpenAPI contribution for the `users` feature. Merged into the root doc by
//! `crate::docs`. Schemas are shared by name, so `User` is one `$ref` reused by
//! the auth endpoints too.

use utoipa::OpenApi;

use crate::response::ApiResponse;
use crate::users::model::{ConfirmUpload, CreateUser, PresignUpload, UploadTicket, User};

#[derive(OpenApi)]
#[openapi(
    paths(
        crate::users::controller::list,
        crate::users::controller::get_one,
        crate::users::controller::profile,
        crate::users::controller::create,
        crate::users::controller::presign_avatar,
        crate::users::controller::confirm_avatar,
        crate::users::controller::presign_banner,
        crate::users::controller::confirm_banner,
    ),
    components(schemas(
        User,
        CreateUser,
        PresignUpload,
        ConfirmUpload,
        UploadTicket,
        ApiResponse<User>,
        ApiResponse<Vec<User>>,
        ApiResponse<UploadTicket>,
    ))
)]
pub struct UsersApi;
