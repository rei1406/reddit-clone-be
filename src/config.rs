#[derive(Clone)]
pub struct GoogleOAuth {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

#[derive(Clone)]
pub struct StorageConfig {
    pub bucket: String,
    pub region: String,
    /// Public CloudFront base URL; the private bucket is only reachable through it.
    pub cdn_base_url: String,
    pub presign_expiry_secs: u64,
}

pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub jwt_secret: String,
    pub jwt_ttl_secs: i64,
    /// `Some` only when all three Google vars are set; otherwise Google login is off.
    pub google_oauth: Option<GoogleOAuth>,
    /// `Some` only when `S3_BUCKET` and `CDN_BASE_URL` are set; otherwise uploads are off.
    pub storage: Option<StorageConfig>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").expect("DATABASE_URL must be set"),
            port: std::env::var("PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(3000),
            // Falling back to a random secret keeps local dev zero-config; it also
            // means tokens issued before a restart stop working.
            jwt_secret: std::env::var("JWT_SECRET").unwrap_or_else(|_| {
                tracing::warn!("JWT_SECRET not set; using a random secret (tokens reset on restart)");
                uuid::Uuid::new_v4().to_string()
            }),
            jwt_ttl_secs: std::env::var("JWT_TTL_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(604_800), // 7 days
            google_oauth: google_oauth_from_env(),
            storage: storage_from_env(),
        }
    }
}

fn google_oauth_from_env() -> Option<GoogleOAuth> {
    let client_id = std::env::var("GOOGLE_CLIENT_ID").ok()?;
    let client_secret = std::env::var("GOOGLE_CLIENT_SECRET").ok()?;
    let redirect_uri = std::env::var("GOOGLE_REDIRECT_URI").ok()?;
    if [&client_id, &client_secret, &redirect_uri]
        .iter()
        .any(|v| v.is_empty())
    {
        return None;
    }
    Some(GoogleOAuth {
        client_id,
        client_secret,
        redirect_uri,
    })
}

/// Uploads need a bucket and a CloudFront URL to build public links from. Credentials
/// and region come from the standard AWS env (`AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`,
/// `AWS_REGION`) via aws-config, so IAM roles keep working.
fn storage_from_env() -> Option<StorageConfig> {
    let bucket = std::env::var("S3_BUCKET").ok()?;
    let cdn_base_url = std::env::var("CDN_BASE_URL").ok()?;
    if bucket.is_empty() || cdn_base_url.is_empty() {
        return None;
    }
    Some(StorageConfig {
        bucket,
        region: std::env::var("AWS_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
        cdn_base_url,
        presign_expiry_secs: std::env::var("S3_PRESIGN_EXPIRY_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(900),
    })
}