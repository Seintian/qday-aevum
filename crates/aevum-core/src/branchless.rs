//! Branchless SWAR primitives, constant-time byte comparisons, zero-alloc hex
//! encoding, and overflow-safe branchless vesting arithmetic.

/// Branchless conversion of a 4-bit nibble (`0..=15`) to an ASCII hex byte.
#[inline]
#[must_use]
pub const fn nibble_to_hex(nibble: u8, uppercase: bool) -> u8 {
    let n = nibble & 0x0f;
    let is_alpha = if n >= 10 { 1_u8 } else { 0_u8 };
    let alpha_mask = 0_u8.wrapping_sub(is_alpha);
    let base_alpha = if uppercase { b'A' - 10 } else { b'a' - 10 };
    ((b'0' + n) & !alpha_mask) | ((base_alpha + n) & alpha_mask)
}

/// Encodes `bytes` as `0x`-prefixed lowercase hex without `core::fmt` dispatch overhead.
#[must_use]
pub fn encode_hex_prefixed(bytes: &[u8]) -> String {
    let mut raw = Vec::with_capacity(2 + bytes.len() * 2);
    raw.push(b'0');
    raw.push(b'x');
    for &b in bytes {
        raw.push(nibble_to_hex(b >> 4, false));
        raw.push(nibble_to_hex(b & 0x0f, false));
    }
    // Every pushed byte is guaranteed ASCII ('0'-'9', 'a'-'f', 'x').
    String::from_utf8(raw).unwrap_or_default()
}

/// Decodes a single ASCII hex byte into `(nibble_value, is_valid_flag)` without
/// data-dependent branches.
///
/// Returns `(0..=15, 1)` for valid `'0'..'9'`, `'a'..'f'`, `'A'..'F'`, and `(0, 0)` otherwise.
#[inline]
#[must_use]
pub const fn ascii_to_nibble(byte: u8) -> (u8, u8) {
    let digit_off = byte.wrapping_sub(b'0');
    let is_digit = if digit_off <= 9 { 1_u8 } else { 0_u8 };

    let lower = byte | 0x20;
    let alpha_off = lower.wrapping_sub(b'a');
    let is_alpha = if alpha_off <= 5 { 1_u8 } else { 0_u8 };

    let digit_mask = 0_u8.wrapping_sub(is_digit);
    let alpha_mask = 0_u8.wrapping_sub(is_alpha);

    let nibble = (digit_off & digit_mask) | (alpha_off.wrapping_add(10) & alpha_mask);
    (nibble, is_digit | is_alpha)
}

/// Decodes an exact `2 * N`-byte ASCII hex slice into a stack-allocated `[u8; N]`
/// using branchless nibble conversion and zero heap allocations.
#[must_use]
pub fn decode_hex_fixed<const N: usize>(hex_bytes: &[u8]) -> Option<[u8; N]> {
    if hex_bytes.len() != N * 2 {
        return None;
    }

    let mut out = [0_u8; N];
    let mut valid_acc = 1_u8;

    let (pairs, _) = hex_bytes.as_chunks::<2>();
    for (dst, &[hi_b, lo_b]) in out.iter_mut().zip(pairs.iter()) {
        let (hi, v_hi) = ascii_to_nibble(hi_b);
        let (lo, v_lo) = ascii_to_nibble(lo_b);
        *dst = (hi << 4) | lo;
        valid_acc &= v_hi & v_lo;
    }

    if valid_acc == 1 { Some(out) } else { None }
}

/// Constant-time equality comparison for 32-byte cryptographic commitments.
///
/// Accumulates bitwise XOR across all 32 bytes and applies `core::hint::black_box`
/// to prevent early-exit timing leaks.
#[inline]
#[must_use]
pub fn ct_eq_32(lhs: &[u8; 32], rhs: &[u8; 32]) -> bool {
    let mut diff = 0_u8;
    for (a, b) in lhs.iter().zip(rhs.iter()) {
        diff |= a ^ b;
    }
    core::hint::black_box(diff) == 0
}

/// Packs the first 4 bytes and last 4 bytes of a 20-byte EVM address into a single `u64`.
///
/// Address-poisoning attacks spoof the visible prefix and suffix of an address.
/// Packing these 8 edge bytes into a `u64` allows 8–16 known contacts to fit in a
/// single CPU cache line for vectorized lookalike scanning.
#[inline]
#[must_use]
pub const fn pack_edge_key(addr: &[u8; 20]) -> u64 {
    let [b0, b1, b2, b3, .., b16, b17, b18, b19] = *addr;
    u64::from_be_bytes([b0, b1, b2, b3, b16, b17, b18, b19])
}

/// Counts matching 4-bit hex nibbles (0..=16) between two packed edge keys using
/// branchless SWAR bit-collapsing and hardware `count_ones()` (`POPCNT` / `CNT`).
#[inline]
#[must_use]
pub const fn matching_edge_nibbles(a: u64, b: u64) -> u32 {
    let diff = a ^ b;
    // Collapse each 4-bit nibble into bit 0 of that nibble (1 if any bit differs).
    let non_zero_nibbles = (diff | (diff >> 1) | (diff >> 2) | (diff >> 3)) & 0x1111_1111_1111_1111;
    16 - non_zero_nibbles.count_ones()
}

/// Computes vested `tUSD8` micro-units for a linear-cliff schedule using branchless
/// clamping, bitmask cliff gating, and overflow-safe `u128` mul-div.
///
/// Precondition: `start <= cliff <= end` and `end > start`.
#[inline]
#[must_use]
pub const fn vested_micro_units_branchless(
    total: u128,
    start: u64,
    cliff: u64,
    end: u64,
    now: u64,
) -> u128 {
    let duration = end.saturating_sub(start);
    if duration == 0 {
        return 0;
    }

    // Branchless clamp into [start, end] (lowers to cmov/csel).
    let clamped = if now < start {
        start
    } else if now > end {
        end
    } else {
        now
    };

    let elapsed = (clamped - start) as u128;
    let dur = duration as u128;

    let raw_vested = if let Some(prod) = total.checked_mul(elapsed) {
        prod / dur
    } else {
        let q = total / dur;
        let r = total % dur;
        q.saturating_mul(elapsed)
            .saturating_add(r.saturating_mul(elapsed) / dur)
    };

    // Branchless cliff gate mask: all-1s if now >= cliff, else 0.
    let past_cliff = if now >= cliff { 1_u128 } else { 0_u128 };
    let mask = 0_u128.wrapping_sub(past_cliff);
    raw_vested & mask
}

#[cfg(test)]
mod tests {
    use super::{
        ascii_to_nibble, ct_eq_32, decode_hex_fixed, encode_hex_prefixed, matching_edge_nibbles,
        nibble_to_hex, pack_edge_key, vested_micro_units_branchless,
    };

    #[test]
    fn branchless_hex_matches_all_ascii_bytes() {
        for b in 0_u8..=255 {
            let (nib, valid) = ascii_to_nibble(b);
            match b {
                b'0'..=b'9' => assert_eq!((nib, valid), (b - b'0', 1)),
                b'a'..=b'f' => assert_eq!((nib, valid), (b - b'a' + 10, 1)),
                b'A'..=b'F' => assert_eq!((nib, valid), (b - b'A' + 10, 1)),
                _ => assert_eq!((nib, valid), (0, 0)),
            }
        }
    }

    #[test]
    fn nibble_and_encode_hex_cover_all_values() {
        for n in 0_u8..16 {
            let lo = nibble_to_hex(n, false);
            let hi = nibble_to_hex(n, true);
            assert_eq!(ascii_to_nibble(lo), (n, 1));
            assert_eq!(ascii_to_nibble(hi), (n, 1));
        }
        assert_eq!(encode_hex_prefixed(&[0x00, 0xab, 0xff]), "0x00abff");
        assert_eq!(encode_hex_prefixed(&[]), "0x");
    }

    #[test]
    fn decode_hex_fixed_rejects_every_malformed_shape() {
        assert_eq!(decode_hex_fixed::<2>(b""), None);
        assert_eq!(decode_hex_fixed::<2>(b"abc"), None);
        assert_eq!(decode_hex_fixed::<2>(b"abcde"), None);
        assert_eq!(decode_hex_fixed::<2>(b"g000"), None);
        assert_eq!(decode_hex_fixed::<2>(b"0g00"), None);
        assert_eq!(decode_hex_fixed::<2>(b"AbCd"), Some([0xab, 0xcd]));
    }

    #[test]
    fn swar_edge_nibble_counter_covers_0_through_16() {
        let base = 0x0123_4567_89ab_cdef_u64;
        for changed in 0_u32..=16 {
            let mut mutated = base;
            for nib in 0..changed {
                mutated ^= 1_u64 << (nib * 4);
            }
            assert_eq!(matching_edge_nibbles(base, mutated), 16 - changed);
        }
        let v = decode_hex_fixed::<20>(b"12345678000000000000000000000000abcdef12");
        let p = decode_hex_fixed::<20>(b"12345678ffffffffffffffffffffffffabcdef12");
        if let (Some(va), Some(pa)) = (v, p) {
            assert_eq!(
                matching_edge_nibbles(pack_edge_key(&va), pack_edge_key(&pa)),
                16
            );
        }
    }

    #[test]
    fn ct_eq_32_detects_every_single_bit_flip_across_all_256_bits() {
        let a = [0x5A_u8; 32];
        assert!(ct_eq_32(&a, &a));
        for byte_idx in 0..32 {
            for bit in 0..8_u8 {
                let mut b = a;
                if let Some(slot) = b.get_mut(byte_idx) {
                    *slot ^= 1_u8 << bit;
                }
                assert!(!ct_eq_32(&a, &b));
            }
        }
    }

    #[test]
    fn branchless_vesting_covers_all_boundaries_and_overflow() {
        // Zero duration returns 0 safely
        assert_eq!(vested_micro_units_branchless(1_000, 100, 100, 100, 100), 0);
        // Zero total returns 0
        assert_eq!(vested_micro_units_branchless(0, 100, 150, 200, 200), 0);
        // Before start, at start, pre-cliff, exact cliff, mid, exact end, post-end
        assert_eq!(vested_micro_units_branchless(1_000, 100, 150, 200, 50), 0);
        assert_eq!(vested_micro_units_branchless(1_000, 100, 150, 200, 100), 0);
        assert_eq!(vested_micro_units_branchless(1_000, 100, 150, 200, 149), 0);
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 150, 200, 150),
            500
        );
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 150, 200, 175),
            750
        );
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 150, 200, 200),
            1_000
        );
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 150, 200, 999),
            1_000
        );
        // Cliff == start (immediate linear) & cliff == end (all-or-nothing)
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 100, 200, 125),
            250
        );
        assert_eq!(vested_micro_units_branchless(1_000, 100, 200, 200, 199), 0);
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 200, 200, 200),
            1_000
        );
        // Overflow-safe check near u128::MAX
        let half = vested_micro_units_branchless(u128::MAX - 1, 0, 0, 2, 1);
        assert_eq!(half, (u128::MAX - 1) / 2);
    }
}
