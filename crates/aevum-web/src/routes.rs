//! Validated JSON REST API handlers for AevumCoP.

use std::time::Instant;

use aevum_core::{
    AevumNetwork, BatchVerificationReport, EvmAddress, HardwareProfile, IdentityCommitment,
    PayeeVerifier, PayrollBatchSoa, PerTxCapPolicy, TUsd8Amount, TuningConfig, VerificationOutcome,
    VestingSchedule, verify_batch_adaptive,
};
use aevum_evm::{AevumRpcClient, abi};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};

use crate::AppState;

const MAX_HTTP_BATCH_ROWS: usize = 10_000;
const MAX_NAME_LEN: usize = 128;
const MAX_SALT_LEN: usize = 64;

/// Uniform API error envelope (never leaks internal stack traces).
#[derive(Debug, Serialize)]
pub struct ApiError {
    /// Generic, safe error description.
    pub error: String,
}

fn bad_request(msg: impl Into<String>) -> (StatusCode, Json<ApiError>) {
    (
        StatusCode::BAD_REQUEST,
        Json(ApiError { error: msg.into() }),
    )
}

fn internal_error() -> (StatusCode, Json<ApiError>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ApiError {
            error: "internal state error".to_owned(),
        }),
    )
}

/// Response for `GET /api/health`.
#[derive(Debug, Serialize)]
pub struct HealthResponse {
    /// Service status (`"ok"`).
    pub status: &'static str,
    /// Target EVM Chain ID (`44005`).
    pub chain_id: u64,
}

/// `GET /api/health`
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        chain_id: AevumNetwork::testnet().chain_id,
    })
}

/// Response for `GET /api/network`.
#[derive(Debug, Serialize)]
pub struct NetworkResponse {
    /// Chain ID (`44005`).
    pub chain_id: u64,
    /// Hex Chain ID (`0xABE5`) for EIP-1193 `wallet_switchEthereumChain`.
    pub chain_id_hex: &'static str,
    /// RPC URL.
    pub rpc_url: &'static str,
    /// Block explorer URL.
    pub explorer_url: &'static str,
    /// Canonical `tUSD8` contract address.
    pub tusd8_contract: &'static str,
    /// Decimal precision of `tUSD8` (`6`).
    pub tusd8_decimals: u8,
    /// Configured `AevumCoPVault` contract address.
    pub vault_address: String,
}

/// `GET /api/network`
pub async fn network(State(state): State<AppState>) -> Json<NetworkResponse> {
    let net = AevumNetwork::testnet();
    Json(NetworkResponse {
        chain_id: net.chain_id,
        chain_id_hex: "0xABE5",
        rpc_url: net.rpc_url,
        explorer_url: net.explorer_url,
        tusd8_contract: net.tusd8_contract,
        tusd8_decimals: net.tusd8_decimals,
        vault_address: state.vault_address,
    })
}

/// Live QDay Aevum Testnet RPC connectivity snapshot for `GET /api/rpc/status`.
#[derive(Debug, Serialize)]
pub struct RpcStatusResponse {
    /// Whether the live Aevum Testnet RPC responded cleanly.
    pub connected: bool,
    /// Target RPC URL.
    pub rpc_url: &'static str,
    /// Chain ID reported by `eth_chainId` when reachable.
    pub chain_id: Option<u64>,
    /// Latest block height reported by `eth_blockNumber` when reachable.
    pub block_number: Option<u64>,
}

/// `GET /api/rpc/status` — queries live `eth_chainId` and `eth_blockNumber` on Aevum Testnet.
pub async fn rpc_status() -> Json<RpcStatusResponse> {
    let net = AevumNetwork::testnet();
    let Ok(client) = AevumRpcClient::new(net.rpc_url.to_owned()) else {
        return Json(RpcStatusResponse {
            connected: false,
            rpc_url: net.rpc_url,
            chain_id: None,
            block_number: None,
        });
    };

    let (chain_res, block_res) = tokio::join!(client.chain_id(), client.block_number());
    match (chain_res, block_res) {
        (Ok(chain_id), Ok(block_number)) => Json(RpcStatusResponse {
            connected: true,
            rpc_url: net.rpc_url,
            chain_id: Some(chain_id),
            block_number: Some(block_number),
        }),
        _ => Json(RpcStatusResponse {
            connected: false,
            rpc_url: net.rpc_url,
            chain_id: None,
            block_number: None,
        }),
    }
}

/// Response for `GET /api/hardware`.
#[derive(Debug, Serialize)]
pub struct HardwareResponse {
    /// Detected host hardware capabilities.
    pub hardware: HardwareProfile,
    /// Active adaptive runtime tuning configuration.
    pub tuning: TuningConfig,
}

/// `GET /api/hardware`
pub async fn hardware(State(state): State<AppState>) -> Json<HardwareResponse> {
    Json(HardwareResponse {
        hardware: state.hardware,
        tuning: state.tuning,
    })
}

/// Request payload for `POST /api/cop/register` and `POST /api/cop/verify`.
#[derive(Debug, Deserialize)]
pub struct CopRequest {
    /// 0x-prefixed 20-byte EVM address.
    pub address: String,
    /// Payee legal or display name.
    pub payee_name: String,
    /// Optional salt (defaults to `"qday-2026"`).
    pub salt: Option<String>,
}

/// Response payload for `POST /api/cop/register`.
#[derive(Debug, Serialize)]
pub struct CopRegisterResponse {
    /// EIP-55 checksummed address.
    pub checksum_address: String,
    /// Derived 32-byte Keccak-256 commitment hex.
    pub commitment: String,
    /// Total registered contacts in the SoA directory.
    pub directory_size: usize,
}

/// `POST /api/cop/register`
///
/// # Errors
///
/// Returns `400 Bad Request` on invalid address or oversized name/salt.
pub async fn cop_register(
    State(state): State<AppState>,
    Json(req): Json<CopRequest>,
) -> Result<Json<CopRegisterResponse>, (StatusCode, Json<ApiError>)> {
    let addr = EvmAddress::from_hex(&req.address).map_err(|e| bad_request(e.to_string()))?;
    let name = req.payee_name.trim();
    let salt = req.salt.as_deref().unwrap_or("qday-2026").trim();
    if name.is_empty() || name.len() > MAX_NAME_LEN || salt.len() > MAX_SALT_LEN {
        return Err(bad_request("invalid payee name or salt length"));
    }

    let commitment = IdentityCommitment::derive(name, salt);
    let size = {
        let mut dir = state.directory.write().map_err(|_| internal_error())?;
        dir.register(addr, commitment);
        dir.len()
    };

    Ok(Json(CopRegisterResponse {
        checksum_address: addr.to_checksum_string(),
        commitment: commitment.to_hex(),
        directory_size: size,
    }))
}

/// Response payload for `POST /api/cop/verify`.
#[derive(Debug, Serialize)]
pub struct CopVerifyResponse {
    /// EIP-55 checksummed recipient address.
    pub checksum_address: String,
    /// Expected 32-byte commitment hex.
    pub expected_commitment: String,
    /// Verification outcome (`exact_match`, `commitment_mismatch`, `poisoning_suspected`, `unregistered`).
    pub outcome: VerificationOutcome,
    /// Elapsed verification time in microseconds.
    pub elapsed_us: u128,
}

/// `POST /api/cop/verify`
///
/// # Errors
///
/// Returns `400 Bad Request` on invalid address or name/salt.
pub async fn cop_verify(
    State(state): State<AppState>,
    Json(req): Json<CopRequest>,
) -> Result<Json<CopVerifyResponse>, (StatusCode, Json<ApiError>)> {
    let addr = EvmAddress::from_hex(&req.address).map_err(|e| bad_request(e.to_string()))?;
    let name = req.payee_name.trim();
    let salt = req.salt.as_deref().unwrap_or("qday-2026").trim();
    if name.is_empty() || name.len() > MAX_NAME_LEN || salt.len() > MAX_SALT_LEN {
        return Err(bad_request("invalid payee name or salt length"));
    }

    let expected = IdentityCommitment::derive(name, salt);
    let started = Instant::now();
    let outcome = {
        let dir = state.directory.read().map_err(|_| internal_error())?;
        dir.verify(addr, expected)
    };
    let elapsed_us = started.elapsed().as_micros();

    Ok(Json(CopVerifyResponse {
        checksum_address: addr.to_checksum_string(),
        expected_commitment: expected.to_hex(),
        outcome,
        elapsed_us,
    }))
}

/// Request payload for `POST /api/payroll/simulate`.
#[derive(Debug, Deserialize)]
pub struct PayrollSimRequest {
    /// Total `tUSD8` micro-units (`1_000_000` = 1 tUSD8).
    pub total_micro_units: u128,
    /// Stream start UNIX timestamp (seconds).
    pub start_ts: u64,
    /// Cliff UNIX timestamp (seconds).
    pub cliff_ts: u64,
    /// Stream end UNIX timestamp (seconds).
    pub end_ts: u64,
    /// Evaluation UNIX timestamp (seconds).
    pub now_ts: u64,
    /// Already claimed micro-units.
    pub already_claimed: u128,
}

/// Response payload for `POST /api/payroll/simulate`.
#[derive(Debug, Serialize)]
pub struct PayrollSimResponse {
    /// Vested micro-units at `now_ts`.
    pub vested_micro_units: u128,
    /// Currently claimable micro-units.
    pub claimable_micro_units: u128,
    /// Refundable unvested micro-units if revoked at `now_ts`.
    pub refundable_micro_units: u128,
}

/// `POST /api/payroll/simulate`
///
/// # Errors
///
/// Returns `400 Bad Request` if amount is zero or schedule timestamps are invalid.
pub async fn payroll_simulate(
    Json(req): Json<PayrollSimRequest>,
) -> Result<Json<PayrollSimResponse>, (StatusCode, Json<ApiError>)> {
    let total = TUsd8Amount::from_micro_units(req.total_micro_units)
        .map_err(|e| bad_request(e.to_string()))?;
    let sched = VestingSchedule::new(total, req.start_ts, req.cliff_ts, req.end_ts)
        .map_err(|e| bad_request(e.to_string()))?;

    Ok(Json(PayrollSimResponse {
        vested_micro_units: sched.vested_at(req.now_ts),
        claimable_micro_units: sched.claimable_at(req.now_ts, req.already_claimed),
        refundable_micro_units: sched.refundable_at(req.now_ts),
    }))
}

/// Single row inside `POST /api/batch/verify`.
#[derive(Debug, Deserialize)]
pub struct BatchRowInput {
    /// Recipient EVM address.
    pub address: String,
    /// Expected payee display name.
    pub payee_name: String,
    /// Optional salt.
    pub salt: Option<String>,
    /// Amount in `tUSD8` micro-units.
    pub micro_units: u128,
}

/// Request payload for `POST /api/batch/verify`.
#[derive(Debug, Deserialize)]
pub struct BatchVerifyRequest {
    /// Per-transaction cap in `tUSD8` micro-units.
    pub max_per_tx_micro_units: u128,
    /// Payroll rows to verify in parallel.
    pub rows: Vec<BatchRowInput>,
}

/// Response payload for `POST /api/batch/verify`.
#[derive(Debug, Serialize)]
pub struct BatchVerifyResponse {
    /// Full deterministic verification report.
    pub report: BatchVerificationReport,
    /// Elapsed verification time in microseconds.
    pub elapsed_us: u128,
}

/// `POST /api/batch/verify`
///
/// # Errors
///
/// Returns `400 Bad Request` on empty/oversized batch or malformed row inputs.
pub async fn batch_verify(
    State(state): State<AppState>,
    Json(req): Json<BatchVerifyRequest>,
) -> Result<Json<BatchVerifyResponse>, (StatusCode, Json<ApiError>)> {
    if req.rows.is_empty() || req.rows.len() > MAX_HTTP_BATCH_ROWS {
        return Err(bad_request("batch size must be between 1 and 10000"));
    }

    let mut batch = PayrollBatchSoa::with_capacity(req.rows.len());
    for row in &req.rows {
        let addr = EvmAddress::from_hex(&row.address).map_err(|e| bad_request(e.to_string()))?;
        let amount = TUsd8Amount::from_micro_units(row.micro_units)
            .map_err(|e| bad_request(e.to_string()))?;
        let name = row.payee_name.trim();
        let salt = row.salt.as_deref().unwrap_or("qday-2026").trim();
        if name.is_empty() || name.len() > MAX_NAME_LEN || salt.len() > MAX_SALT_LEN {
            return Err(bad_request("invalid payee name or salt in batch row"));
        }
        let commitment = IdentityCommitment::derive(name, salt);
        batch
            .push(addr, amount, commitment)
            .map_err(|e| bad_request(e.to_string()))?;
    }

    let policy = PerTxCapPolicy {
        max_micro_units: req.max_per_tx_micro_units,
    };

    let started = Instant::now();
    let report = {
        let dir = state.directory.read().map_err(|_| internal_error())?;
        verify_batch_adaptive(&batch, &*dir, &policy, &state.tuning)
            .map_err(|e| bad_request(e.to_string()))?
    };
    let elapsed_us = started.elapsed().as_micros();

    Ok(Json(BatchVerifyResponse { report, elapsed_us }))
}

/// Request payload for `POST /api/tx/prepare` (generates verified ABI calldata for MetaMask).
#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum TxPrepareRequest {
    /// Prepare `tUSD8.approve(vault, amount)`.
    ApproveTusd8 {
        /// Amount in micro-units (`1_000_000` = 1 tUSD8).
        micro_units: u64,
    },
    /// Prepare `AevumCoPVault.createGuardedPayment(...)`.
    CreateGuardedPayment {
        /// Recipient EVM address.
        recipient: String,
        /// Payee display name (derived into commitment).
        payee_name: String,
        /// Optional salt.
        salt: Option<String>,
        /// Amount in micro-units (`1_000_000` = 1 tUSD8).
        micro_units: u64,
        /// Expiry UNIX timestamp.
        expiry_ts: u64,
    },
}

/// Unsigned transaction payload returned to the browser wallet for EIP-1193 signing.
#[derive(Debug, Serialize)]
pub struct TxPrepareResponse {
    /// Target contract address (`tUSD8` or `AevumCoPVault`).
    pub to: String,
    /// Hex-encoded ABI calldata (`0x...`).
    pub data: String,
    /// Hex Chain ID (`0xABE5`).
    pub chain_id_hex: &'static str,
}

/// `POST /api/tx/prepare`
///
/// # Errors
///
/// Returns `400 Bad Request` if input validation or vault address parsing fails.
pub async fn tx_prepare(
    State(state): State<AppState>,
    Json(req): Json<TxPrepareRequest>,
) -> Result<Json<TxPrepareResponse>, (StatusCode, Json<ApiError>)> {
    let net = AevumNetwork::testnet();
    let vault = EvmAddress::from_hex(&state.vault_address)
        .map_err(|_| bad_request("vault address not configured"))?;

    match req {
        TxPrepareRequest::ApproveTusd8 { micro_units } => {
            let amount = TUsd8Amount::from_micro_units(u128::from(micro_units))
                .map_err(|e| bad_request(e.to_string()))?;
            let data = abi::encode_erc20_approve(vault, amount);
            Ok(Json(TxPrepareResponse {
                to: net.tusd8_contract.to_owned(),
                data: abi::to_hex_prefixed(&data),
                chain_id_hex: "0xABE5",
            }))
        }
        TxPrepareRequest::CreateGuardedPayment {
            recipient,
            payee_name,
            salt,
            micro_units,
            expiry_ts,
        } => {
            let addr = EvmAddress::from_hex(&recipient).map_err(|e| bad_request(e.to_string()))?;
            let amount = TUsd8Amount::from_micro_units(u128::from(micro_units))
                .map_err(|e| bad_request(e.to_string()))?;
            let name = payee_name.trim();
            let salt_str = salt.as_deref().unwrap_or("qday-2026").trim();
            if name.is_empty() || name.len() > MAX_NAME_LEN || salt_str.len() > MAX_SALT_LEN {
                return Err(bad_request("invalid payee name or salt"));
            }
            let commitment = IdentityCommitment::derive(name, salt_str);
            let data = abi::encode_create_guarded_payment(addr, amount, commitment, expiry_ts);
            Ok(Json(TxPrepareResponse {
                to: vault.to_checksum_string(),
                data: abi::to_hex_prefixed(&data),
                chain_id_hex: "0xABE5",
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use tower::ServiceExt;

    use crate::{AppState, build_router};

    #[tokio::test]
    async fn health_sets_strict_security_headers() {
        let state = AppState::initialize("0x0000000000000000000000000000000000000001".to_owned());
        let app = build_router(state, "web");
        let Ok(req) = Request::builder().uri("/api/health").body(Body::empty()) else {
            return;
        };
        let Ok(resp) = app.oneshot(req).await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert!(resp.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        assert_eq!(
            resp.headers()
                .get(header::X_CONTENT_TYPE_OPTIONS)
                .and_then(|v| v.to_str().ok()),
            Some("nosniff")
        );
        assert_eq!(
            resp.headers()
                .get(header::X_FRAME_OPTIONS)
                .and_then(|v| v.to_str().ok()),
            Some("DENY")
        );
    }

    #[tokio::test]
    async fn invalid_cop_address_fails_closed_with_400() {
        let state = AppState::initialize("0x0000000000000000000000000000000000000001".to_owned());
        let app = build_router(state, "web");
        let Ok(req) = Request::builder()
            .method("POST")
            .uri("/api/cop/verify")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"address":"not-hex","payee_name":"Alice"}"#))
        else {
            return;
        };
        let Ok(resp) = app.oneshot(req).await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn tx_prepare_encodes_approve_calldata() {
        let state = AppState::initialize("0x0000000000000000000000000000000000000001".to_owned());
        let app = build_router(state, "web");
        let Ok(req) = Request::builder()
            .method("POST")
            .uri("/api/tx/prepare")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                r#"{"action":"approve_tusd8","micro_units":1500000}"#,
            ))
        else {
            return;
        };
        let Ok(resp) = app.oneshot(req).await;
        assert_eq!(resp.status(), StatusCode::OK);
    }
}
