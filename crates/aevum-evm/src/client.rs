//! Lightweight async JSON-RPC client for QDay Aevum Testnet (`https://rpc-test.qday.info`).

use core::time::Duration;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::EvmError;

#[derive(Debug, Serialize)]
struct RpcRequest<'a> {
    jsonrpc: &'static str,
    method: &'a str,
    params: Value,
    id: u64,
}

#[derive(Debug, Deserialize)]
struct RpcResponse {
    result: Option<Value>,
    error: Option<Value>,
}

/// Lightweight JSON-RPC client bound to an EVM endpoint (default: Aevum Testnet).
#[derive(Debug, Clone)]
pub struct AevumRpcClient {
    rpc_url: String,
    http: Client,
}

impl AevumRpcClient {
    /// Creates a new RPC client with bounded timeouts.
    ///
    /// # Errors
    ///
    /// Returns [`EvmError::Transport`] if the underlying TLS HTTP client cannot be built.
    pub fn new(rpc_url: String) -> Result<Self, EvmError> {
        let http = Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|err| EvmError::Transport(err.to_string()))?;
        Ok(Self { rpc_url, http })
    }

    /// Queries `eth_chainId` and parses the hex quantity as `u64`.
    ///
    /// # Errors
    ///
    /// Returns [`EvmError`] on network failure, RPC error, or malformed hex.
    pub async fn chain_id(&self) -> Result<u64, EvmError> {
        let val = self.call("eth_chainId", json!([])).await?;
        parse_hex_u64(&val)
    }

    /// Queries `eth_blockNumber` and parses the latest block height as `u64`.
    ///
    /// # Errors
    ///
    /// Returns [`EvmError`] on network failure, RPC error, or malformed hex.
    pub async fn block_number(&self) -> Result<u64, EvmError> {
        let val = self.call("eth_blockNumber", json!([])).await?;
        parse_hex_u64(&val)
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value, EvmError> {
        let body = RpcRequest {
            jsonrpc: "2.0",
            method,
            params,
            id: 1,
        };
        let resp = self
            .http
            .post(&self.rpc_url)
            .json(&body)
            .send()
            .await
            .map_err(|err| EvmError::Transport(err.to_string()))?;

        let parsed: RpcResponse = resp
            .json()
            .await
            .map_err(|err| EvmError::RpcProtocol(err.to_string()))?;

        if let Some(err) = parsed.error {
            return Err(EvmError::RpcProtocol(err.to_string()));
        }
        parsed
            .result
            .ok_or_else(|| EvmError::RpcProtocol("missing result field".to_owned()))
    }
}

fn parse_hex_u64(val: &Value) -> Result<u64, EvmError> {
    let raw = val.as_str().ok_or(EvmError::InvalidHexQuantity)?;
    let hex = raw
        .strip_prefix("0x")
        .or_else(|| raw.strip_prefix("0X"))
        .unwrap_or(raw);
    u64::from_str_radix(hex, 16).map_err(|_| EvmError::InvalidHexQuantity)
}
