//! EVM ABI calldata encoding and lightweight JSON-RPC client for QDay Aevum Testnet.

pub mod abi;
pub mod client;
pub mod error;

pub use client::AevumRpcClient;
pub use error::EvmError;
