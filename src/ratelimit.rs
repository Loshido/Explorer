//! Tiny fixed-window in-memory rate limiter for the login endpoint.
//! Per-IP, per-minute buckets; bounded size so it cannot be used to exhaust memory.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

struct Bucket {
    window_start: Instant,
    count: usize,
}

pub struct RateLimiter {
    max_per_minute: usize,
    state: Mutex<HashMap<IpAddr, Bucket>>,
}

impl RateLimiter {
    pub fn new(max_per_minute: usize) -> Self {
        Self {
            max_per_minute,
            state: Mutex::new(HashMap::new()),
        }
    }

    /// Returns true if the request is allowed, false if the limit is exceeded.
    pub fn check(&self, ip: IpAddr) -> bool {
        let mut state = self.state.lock().unwrap();
        let now = Instant::now();

        // Evict stale entries when the map grows too large (simple GC bound).
        if state.len() > 10_000 {
            state.retain(|_, b| now.duration_since(b.window_start) < Duration::from_secs(120));
        }

        let bucket = state.entry(ip).or_insert(Bucket {
            window_start: now,
            count: 0,
        });

        if now.duration_since(bucket.window_start) >= Duration::from_secs(60) {
            bucket.window_start = now;
            bucket.count = 0;
        }

        if bucket.count >= self.max_per_minute {
            return false;
        }
        bucket.count += 1;
        true
    }
}
