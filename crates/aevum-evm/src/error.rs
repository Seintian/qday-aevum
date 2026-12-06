//! Root-cause error types for `aevum-evm` ABI encoding and JSON-RPC calls.

use core::fmt;

/// Failure modes for EVM ABI encoding and Aevum JSON-RPC communication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvmError {
    /// Batch ABI arguments had mismatched lengths or were empty.
    InvalidBatchArguments,
    /// HTTP transport to the Aevum JSON-RPC endpoint failed.
    Transport(String),
    /// The JSON-RPC node returned an error object or invalid response payload.
    RpcProtocol(String),
    /// The returned hex integer could not be parsed.
    InvalidHexQuantity,
}

impl fmt::Display for EvmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBatchArguments => {
                f.write_str("batch ABI arguments must be non-empty and equal length")
            }
            Self::Transport(msg) => write!(f, "JSON-RPC transport error: {msg}"),
            Self::RpcProtocol(msg) => write!(f, "JSON-RPC protocol error: {msg}"),
            Self::InvalidHexQuantity => f.write_str("invalid hex quantity returned by RPC"),
        }
    }
}

impl std::error::Error for EvmError {}
