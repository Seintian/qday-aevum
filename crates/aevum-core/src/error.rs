//! Exhaustive, root-cause domain error types for `aevum-core`.

use core::fmt;

/// Root-cause failure modes across `aevum-core` operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// A payment amount was zero when a strictly positive value is required.
    ZeroAmount,
    /// Checked integer arithmetic overflowed the `u128` micro-unit domain.
    AmountOverflow,
    /// A guardrail policy rejected the payment before settlement.
    PolicyRejected {
        /// Human-readable reason explaining why the policy rejected the transfer.
        reason: &'static str,
    },
    /// A settlement strategy failed while executing on the target transport.
    SettlementFailed {
        /// Human-readable root cause returned by the settlement backend.
        reason: &'static str,
    },
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroAmount => f.write_str("payment amount must be strictly greater than zero"),
            Self::AmountOverflow => f.write_str("tUSD8 amount arithmetic overflow"),
            Self::PolicyRejected { reason } => write!(f, "guardrail policy rejected: {reason}"),
            Self::SettlementFailed { reason } => write!(f, "settlement failed: {reason}"),
        }
    }
}

impl std::error::Error for CoreError {}
