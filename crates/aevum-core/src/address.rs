//! Zero-allocation EVM address newtype with branchless hex parsing, EIP-55
//! checksumming, and L1-cache-dense edge key extraction.

use core::fmt;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tiny_keccak::{Hasher, Keccak};

use crate::branchless::{decode_hex_fixed, pack_edge_key};
use crate::error::CoreError;

/// Branchless conversion of a 4-bit nibble (`0..=15`) to ASCII hex byte.
#[inline]
const fn nibble_to_hex(nibble: u8, uppercase: bool) -> u8 {
    let n = nibble & 0x0f;
    let is_alpha = if n >= 10 { 1_u8 } else { 0_u8 };
    let alpha_mask = 0_u8.wrapping_sub(is_alpha);
    let base_alpha = if uppercase { b'A' - 10 } else { b'a' - 10 };
    (b'0' + n) & !alpha_mask | (base_alpha + n) & alpha_mask
}

/// Validated 20-byte EVM address (`Parse, Don't Validate`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EvmAddress([u8; 20]);

impl EvmAddress {
    /// Parses a 40-char hex string (with or without `0x` / `0X` prefix) via
    /// branchless decoding with zero heap allocation.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidAddress`] if length or hex characters are invalid.
    pub fn from_hex(input: &str) -> Result<Self, CoreError> {
        let stripped = input
            .strip_prefix("0x")
            .or_else(|| input.strip_prefix("0X"))
            .unwrap_or(input);
        decode_hex_fixed::<20>(stripped.as_bytes())
            .map(Self)
            .ok_or(CoreError::InvalidAddress)
    }

    /// Constructs an address directly from raw 20 bytes.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 20]) -> Self {
        Self(bytes)
    }

    /// Returns the raw 20-byte address array.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; 20] {
        &self.0
    }

    /// Returns the packed 64-bit prefix/suffix key (`addr[0..4] || addr[16..20]`)
    /// for cache-dense address-poisoning lookalike scans.
    #[must_use]
    pub const fn edge_key(&self) -> u64 {
        pack_edge_key(&self.0)
    }

    /// Formats the address as an EIP-55 mixed-case checksummed UTF-8 byte array
    /// (`0x...`, 42 bytes) entirely on the stack using branchless nibble encoding.
    #[must_use]
    pub fn to_checksum_bytes(&self) -> [u8; 42] {
        let mut lower_hex = [0_u8; 40];
        let (lower_pairs, _) = lower_hex.as_chunks_mut::<2>();
        for (&byte, [hi, lo]) in self.0.iter().zip(lower_pairs.iter_mut()) {
            *hi = nibble_to_hex(byte >> 4, false);
            *lo = nibble_to_hex(byte & 0x0f, false);
        }

        let mut hash = [0_u8; 32];
        let mut keccak = Keccak::v256();
        keccak.update(&lower_hex);
        keccak.finalize(&mut hash);

        let mut out = [0_u8; 42];
        let [p0, p1, body @ ..] = &mut out;
        *p0 = b'0';
        *p1 = b'x';
        let (out_pairs, _) = body.as_chunks_mut::<2>();
        for ((&src_byte, &hash_byte), [hi_out, lo_out]) in
            self.0.iter().zip(hash.iter()).zip(out_pairs.iter_mut())
        {
            *hi_out = nibble_to_hex(src_byte >> 4, (hash_byte >> 4) >= 8);
            *lo_out = nibble_to_hex(src_byte & 0x0f, (hash_byte & 0x0f) >= 8);
        }
        out
    }

    /// Returns the EIP-55 checksummed address string.
    #[must_use]
    pub fn to_checksum_string(&self) -> String {
        let bytes = self.to_checksum_bytes();
        String::from_utf8_lossy(&bytes).into_owned()
    }
}

impl fmt::Debug for EvmAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_checksum_string())
    }
}

impl fmt::Display for EvmAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_checksum_string())
    }
}

impl Serialize for EvmAddress {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_checksum_string())
    }
}

impl<'de> Deserialize<'de> for EvmAddress {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::EvmAddress;
    use crate::error::CoreError;

    #[test]
    fn formats_tusd8_eip55_checksum_exactly() -> Result<(), CoreError> {
        let addr = EvmAddress::from_hex("0x456569838f1d43009a91eba4263147afd7233483")?;
        assert_eq!(
            addr.to_checksum_string(),
            "0x456569838f1d43009A91ebA4263147Afd7233483"
        );
        Ok(())
    }

    #[test]
    fn rejects_short_or_non_hex_address() {
        assert_eq!(
            EvmAddress::from_hex("0x1234"),
            Err(CoreError::InvalidAddress)
        );
        assert_eq!(
            EvmAddress::from_hex("0xzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz"),
            Err(CoreError::InvalidAddress)
        );
    }
}
