//! Data-Oriented Structure-of-Arrays (SoA) payee directory with adaptive
//! cache-line-local Bloom pre-filtering and vectorized address-poisoning scans.

use ahash::RandomState;
use hashbrown::HashMap;

use crate::address::EvmAddress;
use crate::branchless::{ct_eq_32, matching_edge_nibbles};
use crate::cop::{IdentityCommitment, PayeeVerifier, VerificationOutcome};
use crate::hw::TuningConfig;

/// Adaptive cache-line-local Bloom filter.
///
/// Each probe hashes a 20-byte address to a single contiguous block sized to the
/// host's detected cache-line width (`TuningConfig::bloom_block_bytes`), filtering
/// negative exact lookups in one L1 cache-line fetch.
#[derive(Debug, Clone)]
pub struct CacheLineBloom {
    words: Vec<u64>,
    words_per_block: usize,
    block_mask: usize,
    bit_mask: usize,
}

impl CacheLineBloom {
    /// Creates a Bloom filter sized for `expected_items` using `block_bytes` per block.
    #[must_use]
    pub fn with_capacity(expected_items: usize, block_bytes: usize) -> Self {
        let words_per_block = (block_bytes / 8).next_power_of_two().clamp(4, 16);
        let bits_per_block = words_per_block * 64;
        let needed_bits = expected_items.saturating_mul(10).max(bits_per_block);
        let num_blocks = needed_bits.div_ceil(bits_per_block).next_power_of_two();
        Self {
            words: vec![0_u64; num_blocks * words_per_block],
            words_per_block,
            block_mask: num_blocks - 1,
            bit_mask: bits_per_block - 1,
        }
    }

    #[inline]
    const fn hashes(addr: &[u8; 20]) -> (u64, u64) {
        let [
            b0,
            b1,
            b2,
            b3,
            b4,
            b5,
            b6,
            b7,
            b8,
            b9,
            b10,
            b11,
            b12,
            b13,
            b14,
            b15,
            b16,
            b17,
            b18,
            b19,
        ] = *addr;
        let h1 = u64::from_le_bytes([b0, b1, b2, b3, b4, b5, b6, b7])
            ^ u64::from_le_bytes([b12, b13, b14, b15, b16, b17, b18, b19]).rotate_left(17);
        let h2 = u64::from_le_bytes([b8, b9, b10, b11, b12, b13, b14, b15])
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ u64::from_le_bytes([b0, b1, b2, b3, b16, b17, b18, b19]);
        (h1, h2 | 1)
    }

    /// Inserts a 20-byte address into its single local cache-line block using
    /// division-free bitwise masking.
    pub fn insert(&mut self, addr: &[u8; 20]) {
        let (h1, h2) = Self::hashes(addr);
        let block_idx = usize::try_from(h1).unwrap_or(0) & self.block_mask;
        let base = block_idx * self.words_per_block;

        for k in 0_u64..4 {
            let bit_pos =
                usize::try_from(h1.wrapping_add(k.wrapping_mul(h2))).unwrap_or(0) & self.bit_mask;
            let word_idx = base + (bit_pos >> 6);
            let mask = 1_u64 << (bit_pos & 63);
            if let Some(word) = self.words.get_mut(word_idx) {
                *word |= mask;
            }
        }
    }

    /// Returns `false` if the address is definitely absent; `true` if possibly present.
    /// Uses division-free bitwise masking and accumulates all 4 bit checks branchlessly.
    #[inline]
    #[must_use]
    pub fn might_contain(&self, addr: &[u8; 20]) -> bool {
        let (h1, h2) = Self::hashes(addr);
        let block_idx = usize::try_from(h1).unwrap_or(0) & self.block_mask;
        let base = block_idx * self.words_per_block;
        let mut present = 1_u64;

        for k in 0_u64..4 {
            let bit_pos =
                usize::try_from(h1.wrapping_add(k.wrapping_mul(h2))).unwrap_or(0) & self.bit_mask;
            let word_idx = base + (bit_pos >> 6);
            let word = self.words.get(word_idx).copied().unwrap_or(0);
            present &= (word >> (bit_pos & 63)) & 1;
        }
        present == 1
    }
}

/// Structure-of-Arrays (SoA) payee directory optimized for L1-cache-dense lookups
/// and vectorized address-poisoning lookalike detection.
#[derive(Debug, Clone)]
pub struct PayeeDirectorySoa {
    addresses: Vec<[u8; 20]>,
    edge_keys: Vec<u64>,
    commitments: Vec<[u8; 32]>,
    exact_index: HashMap<[u8; 20], u32, RandomState>,
    bloom: CacheLineBloom,
    bloom_capacity: usize,
    bloom_block_bytes: usize,
    poisoning_nibble_threshold: u32,
}

impl PayeeDirectorySoa {
    /// Creates an empty SoA directory adapted to `tuning`.
    ///
    /// `poisoning_nibble_threshold` specifies how many matching prefix+suffix nibbles
    /// (out of 16, default `10`) flag an unregistered address as a lookalike attack.
    #[must_use]
    pub fn with_capacity(
        expected_items: usize,
        tuning: &TuningConfig,
        poisoning_nibble_threshold: u32,
    ) -> Self {
        let bloom_capacity = expected_items.max(16);
        Self {
            addresses: Vec::with_capacity(expected_items),
            edge_keys: Vec::with_capacity(expected_items),
            commitments: Vec::with_capacity(expected_items),
            exact_index: HashMap::with_capacity_and_hasher(expected_items, RandomState::new()),
            bloom: CacheLineBloom::with_capacity(bloom_capacity, tuning.bloom_block_bytes),
            bloom_capacity,
            bloom_block_bytes: tuning.bloom_block_bytes,
            poisoning_nibble_threshold: poisoning_nibble_threshold.clamp(6, 16),
        }
    }

    /// Registers or updates a payee's cryptographic identity commitment.
    ///
    /// Automatically doubles and rebuilds the cache-line Bloom filter when capacity
    /// is exceeded so negative-lookup false-positive rates stay low at any scale.
    pub fn register(&mut self, address: EvmAddress, commitment: IdentityCommitment) {
        let raw = *address.as_bytes();
        if let Some(&idx) = self.exact_index.get(&raw) {
            if let Some(slot) = self.commitments.get_mut(idx as usize) {
                *slot = *commitment.as_bytes();
            }
            return;
        }

        let Ok(idx) = u32::try_from(self.addresses.len()) else {
            return;
        };
        self.addresses.push(raw);
        self.edge_keys.push(address.edge_key());
        self.commitments.push(*commitment.as_bytes());
        self.exact_index.insert(raw, idx);

        if self.addresses.len() > self.bloom_capacity {
            let new_cap = self.bloom_capacity.saturating_mul(2);
            let mut rebuilt = CacheLineBloom::with_capacity(new_cap, self.bloom_block_bytes);
            for addr in &self.addresses {
                rebuilt.insert(addr);
            }
            self.bloom = rebuilt;
            self.bloom_capacity = new_cap;
        } else {
            self.bloom.insert(&raw);
        }
    }

    /// Returns the number of registered payees.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.addresses.len()
    }

    /// Returns `true` if no payees are registered.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.addresses.is_empty()
    }

    /// Scans the contiguous `edge_keys: &[u64]` column for address-poisoning lookalikes.
    #[must_use]
    pub fn detect_poisoning(&self, candidate: EvmAddress) -> Option<(EvmAddress, u32)> {
        let target_key = candidate.edge_key();
        let threshold = self.poisoning_nibble_threshold;
        let mut best_idx: Option<usize> = None;
        let mut best_score = 0_u32;

        for (idx, &known_key) in self.edge_keys.iter().enumerate() {
            let score = matching_edge_nibbles(target_key, known_key);
            if score >= threshold && score > best_score {
                best_score = score;
                best_idx = Some(idx);
            }
        }

        best_idx
            .and_then(|idx| self.addresses.get(idx).copied())
            .map(|raw| (EvmAddress::from_bytes(raw), best_score))
    }
}

impl PayeeVerifier for PayeeDirectorySoa {
    fn verify(&self, recipient: EvmAddress, expected: IdentityCommitment) -> VerificationOutcome {
        let raw = *recipient.as_bytes();
        if self.bloom.might_contain(&raw)
            && let Some(&idx) = self.exact_index.get(&raw)
            && let Some(stored) = self.commitments.get(idx as usize)
        {
            return if ct_eq_32(stored, expected.as_bytes()) {
                VerificationOutcome::ExactMatch
            } else {
                VerificationOutcome::CommitmentMismatch
            };
        }

        if let Some((lookalike_of, matching_nibbles)) = self.detect_poisoning(recipient) {
            return VerificationOutcome::PoisoningSuspected {
                lookalike_of,
                matching_nibbles,
            };
        }

        VerificationOutcome::Unregistered
    }
}

#[cfg(test)]
mod tests {
    use super::PayeeDirectorySoa;
    use crate::address::EvmAddress;
    use crate::cop::{IdentityCommitment, PayeeVerifier, VerificationOutcome};
    use crate::error::CoreError;
    use crate::hw::{HardwareProfile, TuningConfig};

    #[test]
    fn verifies_exact_mismatch_poisoning_and_unregistered() -> Result<(), CoreError> {
        let tuning = TuningConfig::from_hardware(&HardwareProfile::detect());
        let mut dir = PayeeDirectorySoa::with_capacity(16, &tuning, 10);

        let alice = EvmAddress::from_hex("0x12345678000000000000000000000000abcdef12")?;
        let alice_commit = IdentityCommitment::derive("Alice Corp", "salt-1");
        dir.register(alice, alice_commit);

        assert_eq!(
            dir.verify(alice, alice_commit),
            VerificationOutcome::ExactMatch
        );
        assert_eq!(
            dir.verify(alice, IdentityCommitment::derive("Mallory", "salt-1")),
            VerificationOutcome::CommitmentMismatch
        );

        let spoof = EvmAddress::from_hex("0x12345678ffffffffffffffffffffffffabcdef12")?;
        assert_eq!(
            dir.verify(spoof, alice_commit),
            VerificationOutcome::PoisoningSuspected {
                lookalike_of: alice,
                matching_nibbles: 16,
            }
        );

        let stranger = EvmAddress::from_hex("0x9999999900000000000000000000000000000000")?;
        assert_eq!(
            dir.verify(stranger, alice_commit),
            VerificationOutcome::Unregistered
        );
        Ok(())
    }
}
