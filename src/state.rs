use std::sync::Arc;

use crate::{config::Config, ratelimit::RateLimiter};

#[derive(Clone)]
pub struct AppState {
    pub cfg: Arc<Config>,
    pub login_limiter: Arc<RateLimiter>,
}

impl AppState {
    pub fn new(cfg: Config) -> Self {
        Self {
            login_limiter: Arc::new(RateLimiter::new(cfg.login_burst.max(1) * 10)),
            cfg: Arc::new(cfg),
        }
    }
}
