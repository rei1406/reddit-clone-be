#[derive(Clone)]
pub struct GoogleOAuth {
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

pub struct Config {
    pub database_url: String,
    pub port: u16,
    pub jwt_secret: String,
    pub jwt_ttl_secs: i64,
    /// `Some` only when all three Google vars are set; otherwise Google login is off.
    pub google_oauth: Option<GoogleOAuth>,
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