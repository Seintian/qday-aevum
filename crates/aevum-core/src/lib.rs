//! Core domain types, Type-State payment pipeline, and Strategy abstractions
//! for the QDay Aevum Testnet (`Chain ID 44005`, `tUSD8`).

pub mod amount;
pub mod config;
pub mod error;
pub mod pipeline;

pub use amount::TUsd8Amount;
pub use config::AevumNetwork;
pub use error::CoreError;
pub use pipeline::{Authorized, Draft, GuardrailPolicy, Payment, Settled, SettlementStrategy};
