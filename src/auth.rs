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
