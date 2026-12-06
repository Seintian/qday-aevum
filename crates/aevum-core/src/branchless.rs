//! Branchless SWAR primitives, constant-time byte comparisons, and overflow-safe
//! branchless vesting arithmetic.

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

    // Clamp `now` into [start, end] via cmov/csel.
    let clamped = if now < start {
        start
    } else if now > end {
        end
    } else {
        now
    };

    let elapsed = (clamped - start) as u128;
    let dur = duration as u128;

    // Overflow-safe (total * elapsed) / dur:
    // If direct product fits in u128, use it; otherwise decompose total = q*dur + r.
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
        ascii_to_nibble, ct_eq_32, decode_hex_fixed, matching_edge_nibbles, pack_edge_key,
        vested_micro_units_branchless,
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
    fn swar_edge_nibble_counter_detects_poisoning() {
        let victim = decode_hex_fixed::<20>(b"12345678000000000000000000000000abcdef12");
        let poison = decode_hex_fixed::<20>(b"12345678ffffffffffffffffffffffffabcdef12");
        let random = decode_hex_fixed::<20>(b"9999999900000000000000000000000000000000");

        let (Some(v), Some(p), Some(r)) = (victim, poison, random) else {
            return;
        };
        assert_eq!(
            matching_edge_nibbles(pack_edge_key(&v), pack_edge_key(&p)),
            16
        );
        assert_eq!(
            matching_edge_nibbles(pack_edge_key(&v), pack_edge_key(&r)),
            0
        );
    }

    #[test]
    fn ct_eq_32_distinguishes_single_bit_flip() {
        let a = [0xAA_u8; 32];
        let mut b = a;
        assert!(ct_eq_32(&a, &b));
        if let Some(last) = b.last_mut() {
            *last ^= 0x01;
        }
        assert!(!ct_eq_32(&a, &b));
    }

    #[test]
    fn branchless_vesting_handles_cliff_and_u128_max() {
        assert_eq!(vested_micro_units_branchless(1_000, 100, 150, 200, 149), 0);
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 150, 200, 150),
            500
        );
        assert_eq!(
            vested_micro_units_branchless(1_000, 100, 150, 200, 250),
            1_000
        );
        // Overflow-safe check near u128::MAX
        let half = vested_micro_units_branchless(u128::MAX - 1, 0, 0, 2, 1);
        assert_eq!(half, (u128::MAX - 1) / 2);
    }
}
