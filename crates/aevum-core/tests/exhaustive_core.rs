//! Exhaustive test suite covering every public API, boundary value, invariant,
//! and failure mode in `aevum-core`.

use aevum_core::{
    AevumNetwork, BatchRowDecision, CacheLineBloom, CachePadded, CoreError, DraftPayment,
    EvmAddress, GuardrailPolicy, HardwareProfile, IdentityCommitment, PayeeDirectorySoa,
    PayeeVerifier, PayrollBatchSoa, PerTxCapPolicy, SettlementStrategy, TUsd8Amount, TuningConfig,
    VerificationOutcome, VestingBatchSoa, VestingSchedule, verify_batch_adaptive,
};

#[test]
fn all_core_error_variants_display_non_empty() {
    let variants = [
        CoreError::ZeroAmount,
        CoreError::AmountOverflow,
        CoreError::InvalidAddress,
        CoreError::InvalidCommitment,
        CoreError::InvalidVestingSchedule,
        CoreError::AddressPoisoningDetected {
            matching_nibbles: 14,
        },
        CoreError::PayeeMismatch { reason: "mismatch" },
        CoreError::PolicyRejected { reason: "cap" },
        CoreError::SettlementFailed { reason: "rpc" },
        CoreError::BatchEmpty,
        CoreError::BatchLimitExceeded { max: 100 },
        CoreError::BatchLengthMismatch,
    ];
    for err in variants {
        assert_ne!(err.to_string(), "");
    }
}

#[test]
fn network_config_and_amount_boundaries() -> Result<(), CoreError> {
    let net = AevumNetwork::testnet();
    assert_eq!(net.chain_id, 44_005);
    assert_eq!(net.tusd8_decimals, 6);
    assert!(EvmAddress::from_hex(net.tusd8_contract).is_ok());

    assert_eq!(TUsd8Amount::from_micro_units(0), Err(CoreError::ZeroAmount));
    let one = TUsd8Amount::from_micro_units(1)?;
    let near_max = TUsd8Amount::from_micro_units(u128::MAX - 1)?;
    assert_eq!(near_max.checked_add(one)?.micro_units(), u128::MAX);
    assert_eq!(
        TUsd8Amount::from_micro_units(u128::MAX)?.checked_add(one),
        Err(CoreError::AmountOverflow)
    );
    Ok(())
}

#[test]
fn address_and_commitment_serde_and_long_streaming_names() -> Result<(), CoreError> {
    // 0x, 0X, and bare hex all accepted
    let a1 = EvmAddress::from_hex("0x456569838f1d43009a91eba4263147afd7233483")?;
    let a2 = EvmAddress::from_hex("0X456569838F1D43009A91EBA4263147AFD7233483")?;
    let a3 = EvmAddress::from_hex("456569838f1d43009A91ebA4263147Afd7233483")?;
    assert_eq!(a1, a2);
    assert_eq!(a2, a3);
    assert_eq!(
        format!("{a1}"),
        "0x456569838f1d43009A91ebA4263147Afd7233483"
    );
    assert_eq!(
        format!("{a1:?}"),
        "0x456569838f1d43009A91ebA4263147Afd7233483"
    );

    let json = serde_json::to_string(&a1).map_err(|_| CoreError::InvalidAddress)?;
    let decoded: EvmAddress = serde_json::from_str(&json).map_err(|_| CoreError::InvalidAddress)?;
    assert_eq!(decoded, a1);
    assert!(serde_json::from_str::<EvmAddress>("\"0x1234\"").is_err());

    // Long name > 64 bytes exercises multi-chunk zero-alloc stack streaming in IdentityCommitment::derive
    let long_upper = format!("  {}  ", "ACME GLOBAL TREASURY ".repeat(6));
    let long_lower = long_upper.trim().to_ascii_lowercase();
    let c1 = IdentityCommitment::derive(&long_upper, " salt-x ");
    let c2 = IdentityCommitment::derive(&long_lower, "salt-x");
    assert!(c1.ct_eq(&c2));
    assert_eq!(IdentityCommitment::from_hex(&c1.to_hex())?, c1);
    assert_eq!(
        IdentityCommitment::from_hex("0xdead"),
        Err(CoreError::InvalidCommitment)
    );
    let c_json = serde_json::to_string(&c1).map_err(|_| CoreError::InvalidCommitment)?;
    let c_back: IdentityCommitment =
        serde_json::from_str(&c_json).map_err(|_| CoreError::InvalidCommitment)?;
    assert_eq!(c_back, c1);
    assert!(serde_json::from_str::<IdentityCommitment>("\"bad\"").is_err());
    Ok(())
}

#[test]
fn bloom_has_zero_false_negatives_and_directory_updates_in_place() -> Result<(), CoreError> {
    for block_bytes in [32_usize, 64, 128] {
        let mut bloom = CacheLineBloom::with_capacity(1_000, block_bytes);
        for i in 0_u32..1_000 {
            let mut raw = [0_u8; 20];
            let b = i.to_be_bytes();
            for (d, &s) in raw.iter_mut().zip(b.iter()) {
                *d = s;
            }
            bloom.insert(&raw);
            assert!(bloom.might_contain(&raw));
        }
    }

    let tuning = TuningConfig::from_hardware(&HardwareProfile::detect());
    let mut dir = PayeeDirectorySoa::with_capacity(8, &tuning, 10);
    assert!(dir.is_empty());

    let addr = EvmAddress::from_hex("0x1111222200000000000000000000000033334444")?;
    let c_old = IdentityCommitment::derive("Old Name", "s");
    let c_new = IdentityCommitment::derive("New Name", "s");
    dir.register(addr, c_old);
    assert_eq!(dir.len(), 1);
    assert_eq!(dir.verify(addr, c_old), VerificationOutcome::ExactMatch);

    // Updating existing address overwrites commitment without duplicating row
    dir.register(addr, c_new);
    assert_eq!(dir.len(), 1);
    assert_eq!(
        dir.verify(addr, c_old),
        VerificationOutcome::CommitmentMismatch
    );
    assert_eq!(dir.verify(addr, c_new), VerificationOutcome::ExactMatch);

    // Dynamic Bloom auto-growth beyond initial capacity preserves 0 false negatives
    for idx in 0_u32..120 {
        let mut raw = [0_u8; 20];
        for (dst, &src) in raw.iter_mut().zip(idx.to_be_bytes().iter()) {
            *dst = src;
        }
        let a = EvmAddress::from_bytes(raw);
        let c = IdentityCommitment::derive("Growth Contact", &idx.to_string());
        dir.register(a, c);
        assert_eq!(dir.verify(a, c), VerificationOutcome::ExactMatch);
    }
    assert_eq!(dir.verify(addr, c_new), VerificationOutcome::ExactMatch);
    Ok(())
}

#[test]
fn vesting_rejects_every_invalid_schedule_and_batch_errors() -> Result<(), CoreError> {
    let amt = TUsd8Amount::from_micro_units(1_000_000)?;
    assert_eq!(
        VestingSchedule::new(amt, 200, 100, 300),
        Err(CoreError::InvalidVestingSchedule)
    );
    assert_eq!(
        VestingSchedule::new(amt, 100, 400, 300),
        Err(CoreError::InvalidVestingSchedule)
    );
    assert_eq!(
        VestingSchedule::new(amt, 100, 100, 100),
        Err(CoreError::InvalidVestingSchedule)
    );

    let sched = VestingSchedule::new(amt, 100, 150, 200)?;
    // Claimed > vested saturates cleanly to 0
    assert_eq!(sched.claimable_at(150, 999_999), 0);

    let mut batch = VestingBatchSoa::with_capacity(2);
    assert!(batch.is_empty());
    batch.push(
        VestingSchedule::new(TUsd8Amount::from_micro_units(u128::MAX)?, 0, 0, 10)?,
        0,
    );
    batch.push(
        VestingSchedule::new(TUsd8Amount::from_micro_units(1)?, 0, 0, 10)?,
        0,
    );
    let mut wrong_len = [0_u128; 1];
    assert_eq!(
        batch.evaluate_claimable_into(10, &mut wrong_len),
        Err(CoreError::BatchLengthMismatch)
    );
    let mut ok_len = [0_u128; 2];
    assert_eq!(
        batch.evaluate_claimable_into(10, &mut ok_len),
        Err(CoreError::AmountOverflow)
    );
    Ok(())
}

struct FailingRail;
impl SettlementStrategy for FailingRail {
    fn settle(
        &self,
        _r: EvmAddress,
        _a: TUsd8Amount,
        _c: IdentityCommitment,
    ) -> Result<[u8; 32], CoreError> {
        Err(CoreError::SettlementFailed {
            reason: "simulated rpc outage",
        })
    }
}

struct OkRail;
impl SettlementStrategy for OkRail {
    fn settle(
        &self,
        _r: EvmAddress,
        _a: TUsd8Amount,
        c: IdentityCommitment,
    ) -> Result<[u8; 32], CoreError> {
        Ok(*c.as_bytes())
    }
}

struct WeirdPolicy;
impl GuardrailPolicy for WeirdPolicy {
    fn authorize(&self, _r: EvmAddress, _a: TUsd8Amount) -> Result<u32, CoreError> {
        Err(CoreError::ZeroAmount)
    }
}

#[test]
fn witness_pipeline_covers_every_cop_and_policy_failure() -> Result<(), CoreError> {
    let tuning = TuningConfig::from_hardware(&HardwareProfile::detect());
    let mut dir = PayeeDirectorySoa::with_capacity(4, &tuning, 10);
    let alice = EvmAddress::from_hex("0x12345678000000000000000000000000abcdef12")?;
    let spoof = EvmAddress::from_hex("0x12345678ffffffffffffffffffffffffabcdef12")?;
    let stranger = EvmAddress::from_hex("0x9999999900000000000000000000000000000000")?;
    let commit = IdentityCommitment::derive("Alice", "s1");
    let wrong_commit = IdentityCommitment::derive("Bob", "s1");
    dir.register(alice, commit);

    let amt = TUsd8Amount::from_micro_units(500_000)?;
    let policy = PerTxCapPolicy {
        max_micro_units: 1_000_000,
    };

    assert_eq!(
        DraftPayment::new(spoof, amt, commit).verify(&dir),
        Err(CoreError::AddressPoisoningDetected {
            matching_nibbles: 16
        })
    );
    assert_eq!(
        DraftPayment::new(stranger, amt, commit).verify(&dir),
        Err(CoreError::PayeeMismatch {
            reason: "payee address is not registered"
        })
    );
    assert_eq!(
        DraftPayment::new(alice, amt, wrong_commit).verify(&dir),
        Err(CoreError::PayeeMismatch {
            reason: "payee identity commitment mismatch"
        })
    );
    let too_big = TUsd8Amount::from_micro_units(2_000_000)?;
    assert_eq!(
        DraftPayment::new(alice, too_big, commit)
            .verify(&dir)?
            .authorize(&policy),
        Err(CoreError::PolicyRejected {
            reason: "amount exceeds per-transaction cap"
        })
    );
    Ok(())
}

#[test]
fn witness_pipeline_covers_settlement_failure_and_success() -> Result<(), CoreError> {
    let tuning = TuningConfig::from_hardware(&HardwareProfile::detect());
    let mut dir = PayeeDirectorySoa::with_capacity(4, &tuning, 10);
    let alice = EvmAddress::from_hex("0x12345678000000000000000000000000abcdef12")?;
    let commit = IdentityCommitment::derive("Alice", "s1");
    dir.register(alice, commit);

    let amt = TUsd8Amount::from_micro_units(500_000)?;
    let policy = PerTxCapPolicy {
        max_micro_units: 1_000_000,
    };

    let auth = DraftPayment::new(alice, amt, commit)
        .verify(&dir)?
        .authorize(&policy)?;
    assert_eq!(auth.policy_tag(), 1);
    assert_eq!(
        auth.settle(&FailingRail),
        Err(CoreError::SettlementFailed {
            reason: "simulated rpc outage"
        })
    );

    let settled = DraftPayment::new(alice, amt, commit)
        .verify(&dir)?
        .authorize(&policy)?
        .settle(&OkRail)?;
    assert_eq!(settled.recipient(), alice);
    assert_eq!(settled.amount(), amt);
    assert_eq!(settled.tx_hash(), commit.as_bytes());
    Ok(())
}

#[test]
fn parallel_batch_covers_empty_overflow_and_weird_policy() -> Result<(), CoreError> {
    let hw_1cpu = HardwareProfile {
        arch: "riscv64".to_owned(),
        os: "linux".to_owned(),
        logical_cpus: 1,
        cache_line_bytes: 64,
        false_sharing_align_bytes: 64,
        l1d_bytes: 16_384,
        l2_bytes: 131_072,
        has_hw_popcnt: false,
        has_wide_simd: false,
    };
    let tuning_1 = TuningConfig::from_hardware(&hw_1cpu);
    assert_eq!(tuning_1.parallel_threshold, usize::MAX);

    let mut padded = CachePadded::new(7_u64);
    *padded += 3;
    assert_eq!(padded.into_inner(), 10);

    let mut dir = PayeeDirectorySoa::with_capacity(4, &tuning_1, 10);
    let alice = EvmAddress::from_hex("0x12345678000000000000000000000000abcdef12")?;
    let commit = IdentityCommitment::derive("Alice", "s1");
    dir.register(alice, commit);

    let policy = PerTxCapPolicy {
        max_micro_units: u128::MAX,
    };
    let empty = PayrollBatchSoa::with_capacity(0);
    assert!(empty.is_empty());
    assert_eq!(
        verify_batch_adaptive(&empty, &dir, &policy, &tuning_1),
        Err(CoreError::BatchEmpty)
    );

    let mut ovf = PayrollBatchSoa::with_capacity(2);
    ovf.push(alice, TUsd8Amount::from_micro_units(u128::MAX)?, commit)?;
    ovf.push(alice, TUsd8Amount::from_micro_units(1)?, commit)?;
    assert_eq!(
        verify_batch_adaptive(&ovf, &dir, &policy, &tuning_1),
        Err(CoreError::AmountOverflow)
    );
    let par_cfg = TuningConfig {
        max_workers: 2,
        parallel_threshold: 1,
        chunk_elems: 1,
        bloom_block_bytes: 64,
    };
    assert_eq!(
        verify_batch_adaptive(&ovf, &dir, &policy, &par_cfg),
        Err(CoreError::AmountOverflow)
    );

    let mut one_row = PayrollBatchSoa::with_capacity(1);
    one_row.push(alice, TUsd8Amount::from_micro_units(100)?, commit)?;
    let rep = verify_batch_adaptive(&one_row, &dir, &WeirdPolicy, &tuning_1)?;
    assert_eq!(rep.rejected_count, 1);
    assert!(matches!(
        rep.decisions.first(),
        Some(BatchRowDecision::RejectedPolicy { .. })
    ));
    Ok(())
}
