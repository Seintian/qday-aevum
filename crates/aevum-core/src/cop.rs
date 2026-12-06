//! Confirmation of Payee (CoP) cryptographic identity commitments and
//! verification port trait.

use core::fmt;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tiny_keccak::{Hasher, Keccak};

use crate::address::EvmAddress;
use crate::branchless::{ct_eq_32, decode_hex_fixed};
use crate::error::CoreError;

/// 32-byte Keccak-256 identity commitment (`Keccak256(normalized_name ":" salt)`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct IdentityCommitment([u8; 32]);

impl IdentityCommitment {
    /// Derives a deterministic commitment from a payee display name and salt.
    ///
    /// Normalizes the name by trimming whitespace and lowercasing ASCII characters
    /// before hashing, avoiding PII leakage on-chain.
    #[must_use]
    pub fn derive(payee_name: &str, salt: &str) -> Self {
        let normalized = payee_name.trim().to_ascii_lowercase();
        let mut keccak = Keccak::v256();
        keccak.update(normalized.as_bytes());
        keccak.update(b":");
        keccak.update(salt.trim().as_bytes());
        let mut out = [0_u8; 32];
        keccak.finalize(&mut out);
        Self(out)
    }

    /// Parses a 64-character hex string (with optional `0x` prefix).
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidCommitment`] if length or hex characters are invalid.
    pub fn from_hex(input: &str) -> Result<Self, CoreError> {
        let stripped = input
            .strip_prefix("0x")
            .or_else(|| input.strip_prefix("0X"))
            .unwrap_or(input);
        decode_hex_fixed::<32>(stripped.as_bytes())
            .map(Self)
            .ok_or(CoreError::InvalidCommitment)
    }

    /// Wraps raw 32 bytes as an [`IdentityCommitment`].
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Returns the raw 32-byte digest.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// Constant-time equality comparison against another commitment.
    #[inline]
    #[must_use]
    pub fn ct_eq(&self, other: &Self) -> bool {
        ct_eq_32(&self.0, &other.0)
    }

    /// Formats the commitment as a `0x`-prefixed lowercase hex string.
    #[must_use]
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(66);
        s.push_str("0x");
        for byte in self.0 {
            use core::fmt::Write;
            let _ = write!(s, "{byte:02x}");
        }
        s
    }
}

impl fmt::Debug for IdentityCommitment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl fmt::Display for IdentityCommitment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Serialize for IdentityCommitment {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for IdentityCommitment {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

/// Outcome of running Confirmation of Payee + address-poisoning verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum VerificationOutcome {
    /// Address is registered and its commitment matches in constant time.
    ExactMatch,
    /// Address is registered, but the expected identity commitment does not match.
    CommitmentMismatch,
    /// Unregistered address closely mimics a registered contact's prefix/suffix edges.
    PoisoningSuspected {
        /// The legitimate registered contact being impersonated.
        lookalike_of: EvmAddress,
        /// Number of matching prefix+suffix nibbles (out of 16).
        matching_nibbles: u32,
    },
    /// Address is neither registered nor a lookalike of any known contact.
    Unregistered,
}

/// Hexagonal port for Confirmation of Payee verification (static-dispatch friendly).
pub trait PayeeVerifier {
    /// Verifies a recipient address against an expected cryptographic commitment.
    fn verify(&self, recipient: EvmAddress, expected: IdentityCommitment) -> VerificationOutcome;
}
