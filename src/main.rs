mod app;
mod auth;
mod config;
mod db;
mod docs;
mod error;
mod response;
mod storage;
mod users;

use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = config::Config::from_env();
    let pool = db::connect(&config.database_url)
        .await
        .expect("failed to connect to database");
    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("failed to run migrations");

    let storage = match &config.storage {
        Some(cfg) => Some(storage::service::StorageService::new(cfg).await),
        None => {
            tracing::warn!("S3_BUCKET/CDN_BASE_URL not set; file uploads are disabled");
            None
        }
    };

    let app = app::router(app::AppState {
        db: pool,
        jwt_secret: config.jwt_secret,
        jwt_ttl_secs: config.jwt_ttl_secs,
        google_oauth: config.google_oauth,
        storage,
    });
    let addr = format!("0.0.0.0:{}", config.port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind");
    tracing::info!("listening on {addr}");
    axum::serve(listener, app).await.expect("server error");
}
