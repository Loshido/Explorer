//! Authentication: JWT sessions (HS256) + constant-time key lookup in the
//! pass file. The pass file format stays compatible: one 17-char key per line.

use std::{fs, path::PathBuf};

use jsonwebtoken::{decode, encode, Algorithm, Header, Validation};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use time::OffsetDateTime;

use crate::config::Config;

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    iat: i64,
    exp: i64,
    version: String,
}

/// Sign a new session token valid for 7 days.
pub fn sign(cfg: &Config) -> Result<String, jsonwebtoken::errors::Error> {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let claims = Claims {
        iss: "nogata".to_string(),
        sub: "explorer".to_string(),
        iat: now,
        exp: now + 60 * 60 * 24 * 7,
        version: cfg.auth_version.clone(),
    };
    let mut header = Header::new(Algorithm::HS256);
    header.typ = Some("JWT".to_string());
    encode(&header, &claims, &cfg.encoding_key)
}

/// Verify a session token: signature, expiry, issuer and auth version.
pub fn verify(cfg: &Config, token: &str) -> bool {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.set_issuer(&["nogata"]);
    validation.validate_exp = true;
    validation.leeway = 0;

    match decode::<Claims>(token, &cfg.decoding_key, &validation) {
        Ok(data) => data.claims.version == cfg.auth_version,
        Err(_) => false,
    }
}

/// Check a candidate key against the pass file in constant time per entry.
/// Only lines of exactly 17 characters are considered valid keys.
pub fn key_exists_in(pass_file: &PathBuf, candidate: &str) -> bool {
    if candidate.len() != 17 || !candidate.is_ascii() {
        return false;
    }
    let Ok(bytes) = fs::read(pass_file) else {
        return false;
    };
    bytes
        .split(|&b| b == b'\n')
        .filter(|line| line.len() == 17)
        .any(|line| line.ct_eq(candidate.as_bytes()).into())
}

pub fn key_exists(cfg: &Config, candidate: &str) -> bool {
    key_exists_in(&cfg.pass_file, candidate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{DecodingKey, EncodingKey};
    use std::net::SocketAddr;

    fn test_cfg(secret: &str, pass_file: PathBuf, version: &str) -> Config {
        Config {
            bind: "127.0.0.1:0".parse::<SocketAddr>().unwrap(),
            encoding_key: EncodingKey::from_secret(secret.as_bytes()),
            decoding_key: DecodingKey::from_secret(secret.as_bytes()),
            auth_version: version.to_string(),
            pass_file,
            data_dir: PathBuf::from("./data"),
            cookie_domain: None,
            cookie_secure: false,
            login_burst: 3,
        }
    }

    #[test]
    fn sign_and_verify_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("explorer-auth-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let pass = tmp.join("pass");
        std::fs::write(&pass, "aaaaa-bbbbb-ccccc\n").unwrap();

        let cfg = test_cfg("test-secret-0123456789abcdef", pass.clone(), "1");
        let token = sign(&cfg).unwrap();
        assert!(verify(&cfg, &token));

        // Wrong secret must not verify.
        let other = test_cfg("another-secret-0123456789abcd", pass.clone(), "1");
        assert!(!verify(&other, &token));

        // Version bump invalidates.
        let v2 = test_cfg("test-secret-0123456789abcdef", pass.clone(), "2");
        assert!(!verify(&v2, &token));

        // Garbage token.
        assert!(!verify(&cfg, "not.a.token"));

        std::fs::remove_dir_all(&tmp).ok();
    }
}
