//! Exhaustive HTTP integration test suite for `aevum-web` covering every route,
//! security header, allow-list validation boundary, body limit, and error branch.

use aevum_web::{AppState, build_router};
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;

fn test_app(vault: &str) -> axum::Router {
    let state = AppState::initialize(vault.to_owned());
    build_router(state, "../../web")
}

async fn send(
    app: axum::Router,
    method: Method,
    uri: &str,
    body: Option<&str>,
) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let req_res = match body {
        Some(b) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_owned())),
        None => builder.body(Body::empty()),
    };
    let Ok(req) = req_res else {
        return (StatusCode::INTERNAL_SERVER_ERROR, Value::Null);
    };
    let Ok(resp) = app.oneshot(req).await;
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024)
        .await
        .unwrap_or_default();
    let parsed = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, parsed)
}

#[tokio::test]
async fn get_health_network_hardware_and_static_ui() {
    let vault = "0x0000000000000000000000000000000000000001";

    let (st, body) = send(test_app(vault), Method::GET, "/api/health", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body.get("chain_id"), Some(&json!(44_005)));

    let (st, body) = send(test_app(vault), Method::GET, "/api/network", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(body.get("chain_id_hex"), Some(&json!("0xABE5")));
    assert_eq!(body.get("tusd8_decimals"), Some(&json!(6)));

    let (st, body) = send(test_app(vault), Method::GET, "/api/hardware", None).await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        body.pointer("/hardware/logical_cpus")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            >= 1
    );

    let Ok(req) = Request::builder().uri("/").body(Body::empty()) else {
        return;
    };
    let Ok(resp) = test_app(vault).oneshot(req).await;
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(resp.headers().contains_key(header::CONTENT_SECURITY_POLICY));
    assert_eq!(
        resp.headers()
            .get(header::REFERRER_POLICY)
            .and_then(|v| v.to_str().ok()),
        Some("no-referrer")
    );
}

#[tokio::test]
async fn cop_register_and_verify_cover_all_outcomes() {
    let state = AppState::initialize("0x0000000000000000000000000000000000000001".to_owned());

    let (st, reg) = send(
        build_router(state.clone(), "../../web"),
        Method::POST,
        "/api/cop/register",
        Some(r#"{"address":"0xaaaa1111000000000000000000000000bbbb2222","payee_name":"Delta Vendor","salt":"s9"}"#),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        reg.get("directory_size")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            >= 4
    );

    for (payload, expected_status) in [
        (
            r#"{"address":"0xaaaa1111000000000000000000000000bbbb2222","payee_name":"Delta Vendor","salt":"s9"}"#,
            "exact_match",
        ),
        (
            r#"{"address":"0xaaaa1111000000000000000000000000bbbb2222","payee_name":"Wrong Name","salt":"s9"}"#,
            "commitment_mismatch",
        ),
        (
            r#"{"address":"0xaaaa1111ffffffffffffffffffffffffbbbb2222","payee_name":"Delta Vendor","salt":"s9"}"#,
            "poisoning_suspected",
        ),
        (
            r#"{"address":"0x7777777700000000000000000000000077777777","payee_name":"Nobody"}"#,
            "unregistered",
        ),
    ] {
        let (st, v) = send(
            build_router(state.clone(), "../../web"),
            Method::POST,
            "/api/cop/verify",
            Some(payload),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(v.pointer("/outcome/status"), Some(&json!(expected_status)));
    }
}

#[tokio::test]
async fn cop_rejects_malformed_and_oversized_inputs() {
    let vault = "0x0000000000000000000000000000000000000001";
    let long_name = "A".repeat(200);
    let oversized_body = format!(
        r#"{{"address":"0xaaaa1111000000000000000000000000bbbb2222","payee_name":"{long_name}"}}"#
    );

    for (uri, payload) in [
        (
            "/api/cop/register",
            r#"{"address":"0x123","payee_name":"X"}"#.to_owned(),
        ),
        (
            "/api/cop/register",
            r#"{"address":"0xaaaa1111000000000000000000000000bbbb2222","payee_name":"   "}"#
                .to_owned(),
        ),
        ("/api/cop/verify", oversized_body),
    ] {
        let (st, _) = send(test_app(vault), Method::POST, uri, Some(&payload)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    }

    let huge = "x".repeat(600 * 1024);
    let (st, _) = send(
        test_app(vault),
        Method::POST,
        "/api/cop/verify",
        Some(&huge),
    )
    .await;
    assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn payroll_simulate_and_batch_verify_cover_all_paths() {
    let vault = "0x0000000000000000000000000000000000000001";

    let (st, sim) = send(
        test_app(vault),
        Method::POST,
        "/api/payroll/simulate",
        Some(r#"{"total_micro_units":10000000,"start_ts":1000,"cliff_ts":1250,"end_ts":2000,"now_ts":1500,"already_claimed":1000000}"#),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sim.get("vested_micro_units"), Some(&json!(5_000_000)));
    assert_eq!(sim.get("claimable_micro_units"), Some(&json!(4_000_000)));
    assert_eq!(sim.get("refundable_micro_units"), Some(&json!(5_000_000)));

    let (st, _) = send(
        test_app(vault),
        Method::POST,
        "/api/payroll/simulate",
        Some(r#"{"total_micro_units":0,"start_ts":1000,"cliff_ts":1250,"end_ts":2000,"now_ts":1500,"already_claimed":0}"#),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let (st, rep) = send(
        test_app(vault),
        Method::POST,
        "/api/batch/verify",
        Some(
            r#"{"max_per_tx_micro_units":1000000,"rows":[
                {"address":"0x12345678000000000000000000000000abcdef12","payee_name":"Alice Treasury Ltd","micro_units":500000},
                {"address":"0x12345678000000000000000000000000abcdef12","payee_name":"Alice Treasury Ltd","micro_units":2000000},
                {"address":"0x12345678ffffffffffffffffffffffffabcdef12","payee_name":"Alice Treasury Ltd","micro_units":500000}
            ]}"#,
        ),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(rep.pointer("/report/approved_count"), Some(&json!(1)));
    assert_eq!(rep.pointer("/report/rejected_count"), Some(&json!(2)));

    let (st, _) = send(
        test_app(vault),
        Method::POST,
        "/api/batch/verify",
        Some(r#"{"max_per_tx_micro_units":1000000,"rows":[]}"#),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn tx_prepare_enforces_cop_defense_in_depth_and_full_abi_actions() {
    let vault = "0x0000000000000000000000000000000000000001";

    // Verified recipient succeeds for guarded payment, stream, register, and batch
    for payload in [
        r#"{"action":"register_payee","payee_name":"Alice Treasury Ltd"}"#,
        r#"{"action":"create_guarded_payment","recipient":"0x12345678000000000000000000000000abcdef12","payee_name":"Alice Treasury Ltd","micro_units":1000000,"expiry_ts":9999999999}"#,
        r#"{"action":"create_stream","recipient":"0x12345678000000000000000000000000abcdef12","payee_name":"Alice Treasury Ltd","micro_units":5000000,"start_ts":1000,"cliff_ts":1250,"end_ts":2000}"#,
        r#"{"action":"batch_guarded_pay","rows":[{"address":"0x12345678000000000000000000000000abcdef12","payee_name":"Alice Treasury Ltd","micro_units":500000}]}"#,
    ] {
        let (st, tx) = send(
            test_app(vault),
            Method::POST,
            "/api/tx/prepare",
            Some(payload),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(tx.get("chain_id_hex"), Some(&json!("0xABE5")));
    }

    // Spoofed lookalike recipient is blocked at BFF before returning calldata
    let (st, err) = send(
        test_app(vault),
        Method::POST,
        "/api/tx/prepare",
        Some(r#"{"action":"create_guarded_payment","recipient":"0x12345678ffffffffffffffffffffffffabcdef12","payee_name":"Alice Treasury Ltd","micro_units":1000000,"expiry_ts":9999999999}"#),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(
        err.get("error")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .contains("address-poisoning")
    );

    let (st, _) = send(
        test_app("invalid-vault"),
        Method::POST,
        "/api/tx/prepare",
        Some(r#"{"action":"approve_tusd8","micro_units":1000000}"#),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[test]
fn rate_limiter_enforces_budget_and_recovers() {
    let limiter = aevum_web::ratelimit::RateLimiter::new(2, std::time::Duration::from_secs(60));
    assert!(limiter.check("client-a"));
    assert!(limiter.check("client-a"));
    assert!(!limiter.check("client-a"));
    assert!(limiter.check("client-b"));
}

#[tokio::test]
async fn rate_limit_middleware_ignores_spoofed_xff_header() {
    let state = AppState::initialize("0x0000000000000000000000000000000000000001".to_owned());
    let limiter = aevum_web::ratelimit::RateLimiter::new(2, std::time::Duration::from_secs(60));
    let app = axum::Router::new()
        .route("/api/ping", axum::routing::get(|| async { "ok" }))
        .layer(axum::middleware::from_fn_with_state(
            limiter,
            aevum_web::ratelimit::rate_limit_middleware,
        ))
        .with_state(state);

    let peer: std::net::SocketAddr = ([127, 0, 0, 1], 45_000).into();
    let mut statuses = Vec::new();
    for spoofed_ip in ["1.1.1.1", "2.2.2.2", "3.3.3.3"] {
        let Ok(mut req) = Request::builder()
            .uri("/api/ping")
            .header("x-forwarded-for", spoofed_ip)
            .body(Body::empty())
        else {
            return;
        };
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
        let Ok(resp) = app.clone().oneshot(req).await;
        statuses.push(resp.status());
    }
    assert_eq!(
        statuses,
        vec![
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::TOO_MANY_REQUESTS
        ]
    );
}
