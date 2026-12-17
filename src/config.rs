use std::{net::SocketAddr, path::PathBuf};

use jsonwebtoken::{DecodingKey, EncodingKey};

/// Runtime configuration loaded from environment variables.
///
/// `JWT_SECRET` is the only mandatory variable: the app refuses to start
/// without it, so tokens can never be forged with a fallback secret.
#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub auth_version: String,
    pub pass_file: PathBuf,
    pub data_dir: PathBuf,
    pub cookie_domain: Option<String>,
    pub cookie_secure: bool,
    /// Max login attempts per IP per minute is `login_burst * 10`.
    pub login_burst: usize,
    pub encoding_key: EncodingKey,
    pub decoding_key: DecodingKey,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("bind", &self.bind)
            .field("auth_version", &self.auth_version)
            .field("pass_file", &self.pass_file)
            .field("data_dir", &self.data_dir)
            .field("cookie_domain", &self.cookie_domain)
            .field("cookie_secure", &self.cookie_secure)
            .field("login_burst", &self.login_burst)
            .finish_non_exhaustive()
    }
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let jwt_secret = std::env::var("JWT_SECRET")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                "JWT_SECRET must be set to a long random value (e.g. `openssl rand -hex 32`)"
                    .to_string()
            })?;

        let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port: u16 = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(80);
        let bind = format!("{host}:{port}")
            .parse()
            .map_err(|e| format!("invalid HOST/PORT: {e}"))?;

        let cookie_secure = matches!(
            std::env::var("COOKIE_SECURE").as_deref(),
            Ok("yes") | Ok("true") | Ok("1")
        );

        Ok(Self {
            bind,
            encoding_key: EncodingKey::from_secret(jwt_secret.as_bytes()),
            decoding_key: DecodingKey::from_secret(jwt_secret.as_bytes()),
            auth_version: std::env::var("AUTH_VERSION").unwrap_or_else(|_| "1".to_string()),
            pass_file: std::env::var("PASS_FILE")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("./pass")),
            data_dir: std::env::var("EXPLORER_DATA")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("./data")),
            cookie_domain: std::env::var("COOKIE_DOMAIN").ok(),
            cookie_secure,
            login_burst: std::env::var("LOGIN_BURST")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(3),
        })
    }
}
