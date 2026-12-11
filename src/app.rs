use axum::response::Redirect;
use axum::routing::get;
use axum::Router;
use serde::Serialize;
use sqlx::PgPool;
use tower_http::cors::CorsLayer;

use crate::config::GoogleOAuth;
use crate::response::Api;
use crate::storage::service::StorageService;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
    pub jwt_ttl_secs: i64,
    pub google_oauth: Option<GoogleOAuth>,
    pub storage: Option<StorageService>,
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .merge(crate::users::controller::routes())
        .merge(crate::auth::controller::routes())
        .route("/", get(api_root));

    Router::new()
        .route("/", get(redirect_to_api))
        .nest("/api/v1", api)
        .merge(crate::docs::router())
        // shortcut: allow-all CORS, tighten to specific origins before production
        .layer(CorsLayer::permissive())
        .with_state(state)
}

async fn redirect_to_api() -> Redirect {
    Redirect::to("/api/v1")
}

#[derive(Serialize)]
struct ApiInfo {
    name: &'static str,
    version: &'static str,
    message: &'static str,
    endpoints: &'static [&'static str],
}

async fn api_root() -> Api<ApiInfo> {
    Api::ok(
        "The reddit-clone API is running; available endpoints are listed in data.endpoints",
        ApiInfo {
            name: "reddit-clone API",
            version: "v1",
            message: "Welcome! The API is up and running.",
            endpoints: &[
                "GET /api/v1/openapi.json (OpenAPI spec + agent guide)",
                "GET /api/v1/docs (Swagger UI)",
                "GET /api/v1/users",
                "POST /api/v1/users",
                "GET /api/v1/users/{id}",
                "GET /api/v1/users/profile",
                "POST /api/v1/users/profile/avatar/presign",
                "PUT /api/v1/users/profile/avatar",
                "POST /api/v1/users/profile/banner/presign",
                "PUT /api/v1/users/profile/banner",
                "POST /api/v1/auth/register",
                "POST /api/v1/auth/login",
                "GET /api/v1/auth/google",
                "GET /api/v1/auth/google/callback",
                "POST /api/v1/auth/forgot-password",
                "POST /api/v1/auth/reset-password",
                "POST /api/v1/auth/verify-email",
            ],
        },
    )
}
