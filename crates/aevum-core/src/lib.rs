//! Hardware-adaptive domain engine, Data-Oriented SoA batch verifier, branchless
//! SWAR primitives, and witness-carrying payment pipeline for QDay Aevum (`44005`, `tUSD8`).

pub mod address;
pub mod amount;
pub mod branchless;
pub mod config;
pub mod cop;
pub mod directory;
pub mod error;
pub mod hw;
pub mod parallel;
pub mod pipeline;
pub mod vesting;

pub use address::EvmAddress;
pub use amount::TUsd8Amount;
pub use config::AevumNetwork;
pub use cop::{IdentityCommitment, PayeeVerifier, VerificationOutcome};
pub use directory::{CacheLineBloom, PayeeDirectorySoa};
pub use error::CoreError;
pub use hw::{CachePadded, HardwareProfile, TuningConfig};
pub use parallel::{
    BatchRowDecision, BatchVerificationReport, PayrollBatchSoa, verify_batch_adaptive,
};
pub use pipeline::{
    AuthorizedPayment, DraftPayment, GuardrailPolicy, PerTxCapPolicy, SettledPayment,
    SettlementStrategy, VerifiedPayment,
};
pub use vesting::{VestingBatchSoa, VestingSchedule};
