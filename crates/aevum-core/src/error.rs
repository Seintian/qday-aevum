//! Exhaustive, root-cause domain error types for `aevum-core`.

use core::fmt;

/// Root-cause failure modes across `aevum-core` operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// A payment amount was zero when a strictly positive value is required.
    ZeroAmount,
    /// Checked integer arithmetic overflowed the `u128` micro-unit domain.
    AmountOverflow,
    /// An EVM address string failed strict 20-byte hexadecimal validation.
    InvalidAddress,
    /// A 32-byte commitment hex string failed validation.
    InvalidCommitment,
    /// A vesting schedule violated `start <= cliff <= end` or `end > start`.
    InvalidVestingSchedule,
    /// A recipient address matched a known contact's prefix/suffix edges (address poisoning).
    AddressPoisoningDetected {
        /// Number of matching prefix+suffix nibbles (out of 16).
        matching_nibbles: u32,
    },
    /// The payee was unregistered or their on-chain commitment did not match.
    PayeeMismatch {
        /// Human-readable reason explaining the Confirmation of Payee failure.
        reason: &'static str,
    },
    /// A guardrail policy rejected the payment before settlement.
    PolicyRejected {
        /// Human-readable reason explaining why the policy rejected the transfer.
        reason: &'static str,
    },
    /// A settlement backend failed while executing on the target transport.
    SettlementFailed {
        /// Human-readable root cause returned by the settlement backend.
        reason: &'static str,
    },
    /// A batch manifest was empty.
    BatchEmpty,
    /// A batch manifest exceeded the configured maximum safe item count.
    BatchLimitExceeded {
        /// Maximum permitted entries in a single batch.
        max: usize,
    },
    /// Columnar SoA arrays had mismatched lengths.
    BatchLengthMismatch,
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroAmount => f.write_str("payment amount must be strictly greater than zero"),
            Self::AmountOverflow => f.write_str("tUSD8 amount arithmetic overflow"),
            Self::InvalidAddress => f.write_str("invalid 20-byte EVM hex address"),
            Self::InvalidCommitment => f.write_str("invalid 32-byte hex commitment"),
            Self::InvalidVestingSchedule => {
                f.write_str("vesting schedule must satisfy start <= cliff <= end and end > start")
            }
            Self::AddressPoisoningDetected { matching_nibbles } => write!(
                f,
                "address-poisoning lookalike detected ({matching_nibbles}/16 edge nibbles match)"
            ),
            Self::PayeeMismatch { reason } => write!(f, "confirmation of payee failed: {reason}"),
            Self::PolicyRejected { reason } => write!(f, "guardrail policy rejected: {reason}"),
            Self::SettlementFailed { reason } => write!(f, "settlement failed: {reason}"),
            Self::BatchEmpty => f.write_str("batch manifest must contain at least one entry"),
            Self::BatchLimitExceeded { max } => {
                write!(f, "batch manifest exceeds maximum allowed entries ({max})")
            }
            Self::BatchLengthMismatch => f.write_str("columnar SoA arrays have mismatched lengths"),
        }
    }
}

impl std::error::Error for CoreError {}
