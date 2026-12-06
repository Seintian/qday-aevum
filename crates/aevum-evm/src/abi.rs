//! Pure-Rust, pre-sized EVM ABI calldata encoder for `tUSD8` and `AevumCoPVault`.

use aevum_core::{EvmAddress, IdentityCommitment, TUsd8Amount};
use tiny_keccak::{Hasher, Keccak};

use crate::error::EvmError;

/// Computes the 4-byte Solidity function selector (`keccak256(sig)[0..4]`).
#[must_use]
pub fn selector(signature: &str) -> [u8; 4] {
    let mut hash = [0_u8; 32];
    let mut keccak = Keccak::v256();
    keccak.update(signature.as_bytes());
    keccak.finalize(&mut hash);
    let [b0, b1, b2, b3, ..] = hash;
    [b0, b1, b2, b3]
}

fn push_address(buf: &mut Vec<u8>, addr: EvmAddress) {
    buf.extend_from_slice(&[0_u8; 12]);
    buf.extend_from_slice(addr.as_bytes());
}

fn push_u128(buf: &mut Vec<u8>, val: u128) {
    buf.extend_from_slice(&[0_u8; 16]);
    buf.extend_from_slice(&val.to_be_bytes());
}

fn push_u64(buf: &mut Vec<u8>, val: u64) {
    buf.extend_from_slice(&[0_u8; 24]);
    buf.extend_from_slice(&val.to_be_bytes());
}

fn push_usize(buf: &mut Vec<u8>, val: usize) {
    push_u64(buf, u64::try_from(val).unwrap_or(u64::MAX));
}

/// Formats raw calldata bytes as a `0x`-prefixed lowercase hex string.
#[must_use]
pub fn to_hex_prefixed(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(2 + bytes.len() * 2);
    out.push_str("0x");
    for &b in bytes {
        use core::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// Encodes ERC-20 `approve(address,uint256)` for `tUSD8`.
#[must_use]
pub fn encode_erc20_approve(spender: EvmAddress, amount: TUsd8Amount) -> Vec<u8> {
    let mut buf = Vec::with_capacity(4 + 64);
    buf.extend_from_slice(&selector("approve(address,uint256)"));
    push_address(&mut buf, spender);
    push_u128(&mut buf, amount.micro_units());
    buf
}

/// Encodes `registerPayee(bytes32,bytes32)` on `AevumCoPVault`.
#[must_use]
pub fn encode_register_payee(commitment: IdentityCommitment, handle_hash: [u8; 32]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(4 + 64);
    buf.extend_from_slice(&selector("registerPayee(bytes32,bytes32)"));
    buf.extend_from_slice(commitment.as_bytes());
    buf.extend_from_slice(&handle_hash);
    buf
}

/// Encodes `createGuardedPayment(address,uint256,bytes32,uint64)` on `AevumCoPVault`.
#[must_use]
pub fn encode_create_guarded_payment(
    payee: EvmAddress,
    amount: TUsd8Amount,
    expected_commitment: IdentityCommitment,
    expiry_ts: u64,
) -> Vec<u8> {
    let mut buf = Vec::with_capacity(4 + 128);
    buf.extend_from_slice(&selector(
        "createGuardedPayment(address,uint256,bytes32,uint64)",
    ));
    push_address(&mut buf, payee);
    push_u128(&mut buf, amount.micro_units());
    buf.extend_from_slice(expected_commitment.as_bytes());
    push_u64(&mut buf, expiry_ts);
    buf
}

/// Encodes `confirmAndClaim(uint256)` on `AevumCoPVault`.
#[must_use]
pub fn encode_confirm_and_claim(payment_id: u64) -> Vec<u8> {
    let mut buf = Vec::with_capacity(4 + 32);
    buf.extend_from_slice(&selector("confirmAndClaim(uint256)"));
    push_u64(&mut buf, payment_id);
    buf
}

/// Parameters for encoding `AevumCoPVault.createStream(...)`.
#[derive(Debug, Clone, Copy)]
pub struct CreateStreamParams {
    /// Verified payee EVM address.
    pub payee: EvmAddress,
    /// Total `tUSD8` amount to vest.
    pub total: TUsd8Amount,
    /// Expected on-chain CoP identity commitment.
    pub expected_commitment: IdentityCommitment,
    /// Stream start timestamp (UNIX seconds).
    pub start_ts: u64,
    /// Cliff timestamp (UNIX seconds).
    pub cliff_ts: u64,
    /// Stream end timestamp (UNIX seconds).
    pub end_ts: u64,
}

/// Encodes `createStream(address,uint256,bytes32,uint64,uint64,uint64)` on `AevumCoPVault`.
#[must_use]
pub fn encode_create_stream(params: &CreateStreamParams) -> Vec<u8> {
    let mut buf = Vec::with_capacity(4 + 192);
    buf.extend_from_slice(&selector(
        "createStream(address,uint256,bytes32,uint64,uint64,uint64)",
    ));
    push_address(&mut buf, params.payee);
    push_u128(&mut buf, params.total.micro_units());
    buf.extend_from_slice(params.expected_commitment.as_bytes());
    push_u64(&mut buf, params.start_ts);
    push_u64(&mut buf, params.cliff_ts);
    push_u64(&mut buf, params.end_ts);
    buf
}

/// Encodes `batchGuardedPay(address[],uint256[],bytes32[])` on `AevumCoPVault`.
///
/// # Errors
///
/// Returns [`EvmError::InvalidBatchArguments`] if slices are empty or differ in length.
pub fn encode_batch_guarded_pay(
    payees: &[EvmAddress],
    amounts: &[TUsd8Amount],
    commitments: &[IdentityCommitment],
) -> Result<Vec<u8>, EvmError> {
    let n = payees.len();
    if n == 0 || amounts.len() != n || commitments.len() != n {
        return Err(EvmError::InvalidBatchArguments);
    }

    let array_block = 32 + n * 32;
    let offset_payees = 96_usize;
    let offset_amounts = offset_payees + array_block;
    let offset_commitments = offset_amounts + array_block;

    let mut buf = Vec::with_capacity(4 + 96 + 3 * array_block);
    buf.extend_from_slice(&selector("batchGuardedPay(address[],uint256[],bytes32[])"));
    push_usize(&mut buf, offset_payees);
    push_usize(&mut buf, offset_amounts);
    push_usize(&mut buf, offset_commitments);

    push_usize(&mut buf, n);
    for &p in payees {
        push_address(&mut buf, p);
    }

    push_usize(&mut buf, n);
    for &a in amounts {
        push_u128(&mut buf, a.micro_units());
    }

    push_usize(&mut buf, n);
    for c in commitments {
        buf.extend_from_slice(c.as_bytes());
    }

    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::{encode_erc20_approve, selector, to_hex_prefixed};
    use aevum_core::{CoreError, EvmAddress, TUsd8Amount};

    #[test]
    fn approve_selector_matches_standard_erc20() {
        assert_eq!(
            selector("approve(address,uint256)"),
            [0x09, 0x5e, 0xa7, 0xb3]
        );
    }

    #[test]
    fn encodes_approve_calldata_with_exact_length() -> Result<(), CoreError> {
        let spender = EvmAddress::from_hex("0x456569838f1d43009A91ebA4263147Afd7233483")?;
        let amount = TUsd8Amount::from_micro_units(1_000_000)?;
        let data = encode_erc20_approve(spender, amount);
        assert_eq!(data.len(), 68);
        assert!(to_hex_prefixed(&data).starts_with("0x095ea7b3"));
        Ok(())
    }
}
