//! Zero-dependency, memory-bounded fixed-window rate limiter middleware for Axum.
//!
//! Uses the real peer [`SocketAddr`] when available (preventing `X-Forwarded-For`
//! spoofing bypasses) and only reads `X-Forwarded-For` when `TRUST_PROXY=1`.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::routes::ApiError;

const MAX_TRACKED_KEYS: usize = 4_096;

#[derive(Debug, Clone, Copy)]
struct Window {
    started: Instant,
    count: u32,
}

/// Thread-safe, memory-bounded fixed-window rate limiter (zero external crates).
#[derive(Debug, Clone)]
pub struct RateLimiter {
    max_requests: u32,
    window: Duration,
    trust_proxy: bool,
    buckets: Arc<Mutex<HashMap<String, Window>>>,
}

impl RateLimiter {
    /// Creates a rate limiter allowing `max_requests` per `window` per client key.
    #[must_use]
    pub fn new(max_requests: u32, window: Duration) -> Self {
        let trust_proxy = std::env::var("TRUST_PROXY").is_ok_and(|v| v == "1");
        Self {
            max_requests,
            window,
            trust_proxy,
            buckets: Arc::new(Mutex::new(HashMap::with_capacity(64))),
        }
    }

    /// Checks and increments the counter for `key`. Returns `true` if allowed.
    #[must_use]
    pub fn check(&self, key: &str) -> bool {
        let Ok(mut map) = self.buckets.lock() else {
            return true;
        };
        let now = Instant::now();

        if map.len() >= MAX_TRACKED_KEYS {
            map.retain(|_, w| now.duration_since(w.started) < self.window);
            if map.len() >= MAX_TRACKED_KEYS {
                map.clear();
            }
        }

        if let Some(entry) = map.get_mut(key) {
            if now.duration_since(entry.started) >= self.window {
                entry.started = now;
                entry.count = 1;
                return true;
            }
            if entry.count >= self.max_requests {
                return false;
            }
            entry.count += 1;
            return true;
        }

        map.insert(
            key.to_owned(),
            Window {
                started: now,
                count: 1,
            },
        );
        true
    }
}

/// Axum middleware enforcing [`RateLimiter`] on `/api/*` requests.
pub async fn rate_limit_middleware(
    State(limiter): State<RateLimiter>,
    req: Request,
    next: Next,
) -> Response {
    if !req.uri().path().starts_with("/api/") {
        return next.run(req).await;
    }

    let peer_ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip().to_string());

    let key = if limiter.trust_proxy {
        req.headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .or(peer_ip)
            .unwrap_or_else(|| "local".to_owned())
    } else {
        peer_ip.unwrap_or_else(|| "local".to_owned())
    };

    if !limiter.check(&key) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(ApiError {
                error: "rate limit exceeded; retry shortly".to_owned(),
            }),
        )
            .into_response();
    }

    next.run(req).await
}
