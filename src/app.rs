use axum::response::Redirect;
use axum::routing::get;
use axum::Router;
use serde::Serialize;
use sqlx::PgPool;

use crate::response::Api;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .merge(crate::users::controller::routes())
        .route("/", get(api_root));

    Router::new()
        .route("/", get(redirect_to_api))
        .nest("/api/v1", api)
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
    Api::ok(ApiInfo {
        name: "reddit-clone API",
        version: "v1",
        message: "Welcome! The API is up and running.",
        endpoints: &["GET /api/v1/users", "POST /api/v1/users", "GET /api/v1/users/{id}"],
    })
}
