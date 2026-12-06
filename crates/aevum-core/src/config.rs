//! Canonical QDay Aevum Testnet network configuration constants.

/// Immutable configuration describing the QDay Aevum Testnet environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AevumNetwork {
    /// EVM Chain ID (`44005` / `0xABE5`).
    pub chain_id: u64,
    /// Primary JSON-RPC endpoint URL.
    pub rpc_url: &'static str,
    /// Block explorer base URL.
    pub explorer_url: &'static str,
    /// Canonical `tUSD8` ERC-20 contract address on Aevum Testnet.
    pub tusd8_contract: &'static str,
    /// Decimal precision of `tUSD8` (`6`).
    pub tusd8_decimals: u8,
}

impl AevumNetwork {
    /// Returns the official QDay Aevum Testnet configuration.
    #[must_use]
    pub const fn testnet() -> Self {
        Self {
            chain_id: 44_005,
            rpc_url: "https://rpc-test.qday.info",
            explorer_url: "https://explorer-test.qday.info",
            tusd8_contract: "0x456569838f1d43009A91ebA4263147Afd7233483",
            tusd8_decimals: 6,
        }
    }
}
