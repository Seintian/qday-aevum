//! Secure Axum BFF router, input-validated REST endpoints, and strict HTTP
//! security headers for AevumCoP.

pub mod ratelimit;
pub mod routes;

use std::sync::{Arc, RwLock};
use std::time::Duration;

use aevum_core::{
    EvmAddress, HardwareProfile, IdentityCommitment, PayeeDirectorySoa, TuningConfig,
};
use axum::Router;
use axum::http::header::{self, HeaderValue};
use axum::middleware;
use axum::routing::{get, post};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;

use crate::ratelimit::{RateLimiter, rate_limit_middleware};

/// Shared immutable/lock-guarded application state for the Axum server.
#[derive(Debug, Clone)]
pub struct AppState {
    /// Detected host hardware profile.
    pub hardware: HardwareProfile,
    /// Active adaptive tuning parameters.
    pub tuning: TuningConfig,
    /// Deployed `AevumCoPVault` contract address (configurable via `AEVUM_VAULT_ADDRESS`).
    pub vault_address: String,
    /// In-memory SoA payee directory (seeded with demo contacts + live registrations).
    pub directory: Arc<RwLock<PayeeDirectorySoa>>,
}

impl AppState {
    /// Initializes application state by probing host hardware and seeding demo payees.
    #[must_use]
    pub fn initialize(vault_address: String) -> Self {
        let hardware = HardwareProfile::detect();
        let tuning = TuningConfig::from_hardware(&hardware);
        let mut dir = PayeeDirectorySoa::with_capacity(64, &tuning, 10);

        // Seed deterministic demo contacts so judges can test CoP & address poisoning immediately.
        let demo_entries = [
            (
                "0x12345678000000000000000000000000abcdef12",
                "Alice Treasury Ltd",
                "qday-2026",
            ),
            (
                "0x22223333000000000000000000000000deadbeef",
                "Bob Engineering Payroll",
                "qday-2026",
            ),
            (
                "0x456569838f1d43009A91ebA4263147Afd7233483",
                "QDay tUSD8 Official Token",
                "qday-2026",
            ),
        ];

        for (addr_hex, name, salt) in demo_entries {
            if let Ok(addr) = EvmAddress::from_hex(addr_hex) {
                dir.register(addr, IdentityCommitment::derive(name, salt));
            }
        }

        Self {
            hardware,
            tuning,
            vault_address,
            directory: Arc::new(RwLock::new(dir)),
        }
    }
}

/// Builds the Axum [`Router`] with strict CSP, anti-clickjacking, body limits,
/// validated API routes, and static asset serving from `web_dir`.
pub fn build_router(state: AppState, web_dir: &str) -> Router {
    let csp = HeaderValue::from_static(
        "default-src 'self'; script-src 'self'; style-src 'self'; \
         connect-src 'self' https://rpc-test.qday.info; \
         frame-ancestors 'none'; object-src 'none'; base-uri 'self'",
    );

    let limiter = RateLimiter::new(120, Duration::from_secs(60));

    Router::new()
        .route("/api/health", get(routes::health))
        .route("/api/network", get(routes::network))
        .route("/api/rpc/status", get(routes::rpc_status))
        .route("/api/hardware", get(routes::hardware))
        .route("/api/cop/register", post(routes::cop_register))
        .route("/api/cop/verify", post(routes::cop_verify))
        .route("/api/payroll/simulate", post(routes::payroll_simulate))
        .route("/api/batch/verify", post(routes::batch_verify))
        .route("/api/tx/prepare", post(routes::tx_prepare))
        .fallback_service(ServeDir::new(web_dir))
        .layer(middleware::from_fn_with_state(
            limiter,
            rate_limit_middleware,
        ))
        .layer(RequestBodyLimitLayer::new(512 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            csp,
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .with_state(state)
}
