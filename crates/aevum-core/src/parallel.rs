//! Hardware-adaptive, false-sharing-free parallel batch payroll verification over
//! contiguous Data-Oriented SoA slices.

use serde::Serialize;

use crate::address::EvmAddress;
use crate::amount::TUsd8Amount;
use crate::cop::{IdentityCommitment, PayeeVerifier, VerificationOutcome};
use crate::error::CoreError;
use crate::hw::{CachePadded, TuningConfig};
use crate::pipeline::GuardrailPolicy;

/// Maximum permitted entries in a single batch verification request.
pub const MAX_BATCH_SIZE: usize = 100_000;

/// Columnar Structure-of-Arrays (SoA) batch of `tUSD8` payroll payment intents.
#[derive(Debug, Default, Clone)]
pub struct PayrollBatchSoa {
    recipients: Vec<EvmAddress>,
    amounts: Vec<TUsd8Amount>,
    commitments: Vec<IdentityCommitment>,
}

impl PayrollBatchSoa {
    /// Creates a pre-allocated columnar payroll batch.
    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            recipients: Vec::with_capacity(cap),
            amounts: Vec::with_capacity(cap),
            commitments: Vec::with_capacity(cap),
        }
    }

    /// Appends one payment intent across all columns.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::BatchLimitExceeded`] if the batch reaches [`MAX_BATCH_SIZE`].
    pub fn push(
        &mut self,
        recipient: EvmAddress,
        amount: TUsd8Amount,
        commitment: IdentityCommitment,
    ) -> Result<(), CoreError> {
        if self.recipients.len() >= MAX_BATCH_SIZE {
            return Err(CoreError::BatchLimitExceeded {
                max: MAX_BATCH_SIZE,
            });
        }
        self.recipients.push(recipient);
        self.amounts.push(amount);
        self.commitments.push(commitment);
        Ok(())
    }

    /// Returns the number of rows in the batch.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.recipients.len()
    }

    /// Returns `true` if the batch is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.recipients.is_empty()
    }
}

/// Per-row deterministic verification outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum BatchRowDecision {
    /// Row passed both CoP verification and guardrail policy.
    Approved {
        /// Policy witness tag.
        policy_tag: u32,
    },
    /// Row failed Confirmation of Payee or address-poisoning check.
    RejectedCop {
        /// Specific CoP failure outcome.
        outcome: VerificationOutcome,
    },
    /// Row passed CoP but violated a guardrail policy.
    RejectedPolicy {
        /// Policy rejection reason.
        reason: &'static str,
    },
}

/// Deterministic summary produced by [`verify_batch_adaptive`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BatchVerificationReport {
    /// Ordered per-row decisions matching input indices.
    pub decisions: Vec<BatchRowDecision>,
    /// Number of approved rows.
    pub approved_count: usize,
    /// Number of rejected rows.
    pub rejected_count: usize,
    /// Sum of approved `tUSD8` micro-units.
    pub approved_micro_units: u128,
    /// Number of worker threads actually used (`1` when inline fast-path triggered).
    pub workers_used: usize,
}

#[derive(Debug, Default, Clone, Copy)]
struct WorkerAcc {
    approved: usize,
    rejected: usize,
    approved_micro: u128,
    overflowed: bool,
}

struct BatchSlice<'a> {
    recipients: &'a [EvmAddress],
    amounts: &'a [TUsd8Amount],
    commitments: &'a [IdentityCommitment],
}

fn eval_slice<V, P>(
    slice: &BatchSlice<'_>,
    out: &mut [BatchRowDecision],
    verifier: &V,
    policy: &P,
) -> WorkerAcc
where
    V: PayeeVerifier,
    P: GuardrailPolicy,
{
    let mut acc = WorkerAcc::default();
    let iter = slice
        .recipients
        .iter()
        .zip(slice.amounts.iter())
        .zip(slice.commitments.iter())
        .zip(out.iter_mut());

    for (((&recipient, &amount), &commitment), slot) in iter {
        let outcome = verifier.verify(recipient, commitment);
        if outcome != VerificationOutcome::ExactMatch {
            *slot = BatchRowDecision::RejectedCop { outcome };
            acc.rejected += 1;
            continue;
        }
        match policy.authorize(recipient, amount) {
            Ok(policy_tag) => {
                *slot = BatchRowDecision::Approved { policy_tag };
                acc.approved += 1;
                match acc.approved_micro.checked_add(amount.micro_units()) {
                    Some(sum) => acc.approved_micro = sum,
                    None => acc.overflowed = true,
                }
            }
            Err(CoreError::PolicyRejected { reason }) => {
                *slot = BatchRowDecision::RejectedPolicy { reason };
                acc.rejected += 1;
            }
            Err(_) => {
                *slot = BatchRowDecision::RejectedPolicy {
                    reason: "policy evaluation failed",
                };
                acc.rejected += 1;
            }
        }
    }
    acc
}

fn merge_worker_accs(
    worker_accs: Vec<CachePadded<WorkerAcc>>,
    decisions: Vec<BatchRowDecision>,
    workers_used: usize,
) -> Result<BatchVerificationReport, CoreError> {
    let mut approved_count = 0_usize;
    let mut rejected_count = 0_usize;
    let mut approved_micro_units = 0_u128;

    for padded in worker_accs {
        let acc = padded.into_inner();
        if acc.overflowed {
            return Err(CoreError::AmountOverflow);
        }
        approved_count += acc.approved;
        rejected_count += acc.rejected;
        approved_micro_units = approved_micro_units
            .checked_add(acc.approved_micro)
            .ok_or(CoreError::AmountOverflow)?;
    }

    Ok(BatchVerificationReport {
        decisions,
        approved_count,
        rejected_count,
        approved_micro_units,
        workers_used,
    })
}

/// Verifies a [`PayrollBatchSoa`] adaptively using `tuning`.
///
/// Runs inline on the calling thread below `tuning.parallel_threshold` to avoid thread
/// synchronization overhead, and otherwise partitions into disjoint contiguous chunks
/// across `std::thread::scope` with [`CachePadded`] worker accumulators.
///
/// # Errors
///
/// Returns [`CoreError::BatchEmpty`] if `batch` is empty or [`CoreError::AmountOverflow`]
/// if the aggregate approved micro-units overflow `u128`.
pub fn verify_batch_adaptive<V, P>(
    batch: &PayrollBatchSoa,
    verifier: &V,
    policy: &P,
    tuning: &TuningConfig,
) -> Result<BatchVerificationReport, CoreError>
where
    V: PayeeVerifier + Sync,
    P: GuardrailPolicy + Sync,
{
    let len = batch.len();
    if len == 0 {
        return Err(CoreError::BatchEmpty);
    }

    let mut decisions = vec![
        BatchRowDecision::RejectedPolicy {
            reason: "uninitialized",
        };
        len
    ];

    if len < tuning.parallel_threshold || tuning.max_workers <= 1 {
        let slice = BatchSlice {
            recipients: &batch.recipients,
            amounts: &batch.amounts,
            commitments: &batch.commitments,
        };
        let acc = eval_slice(&slice, &mut decisions, verifier, policy);
        return merge_worker_accs(vec![CachePadded::new(acc)], decisions, 1);
    }

    let workers = tuning
        .max_workers
        .min(len.div_ceil(tuning.chunk_elems.max(1)))
        .max(1);
    let chunk_size = len.div_ceil(workers);
    let mut worker_accs = vec![CachePadded::new(WorkerAcc::default()); workers];

    std::thread::scope(|scope| {
        let iter = batch
            .recipients
            .chunks(chunk_size)
            .zip(batch.amounts.chunks(chunk_size))
            .zip(batch.commitments.chunks(chunk_size))
            .zip(decisions.chunks_mut(chunk_size))
            .zip(worker_accs.iter_mut());

        for ((((recipients, amounts), commitments), out_c), acc_slot) in iter {
            let slice = BatchSlice {
                recipients,
                amounts,
                commitments,
            };
            scope.spawn(move || {
                **acc_slot = eval_slice(&slice, out_c, verifier, policy);
            });
        }
    });

    merge_worker_accs(worker_accs, decisions, workers)
}

#[cfg(test)]
mod tests {
    use super::{BatchRowDecision, PayrollBatchSoa, verify_batch_adaptive};
    use crate::address::EvmAddress;
    use crate::amount::TUsd8Amount;
    use crate::cop::IdentityCommitment;
    use crate::directory::PayeeDirectorySoa;
    use crate::error::CoreError;
    use crate::hw::{HardwareProfile, TuningConfig};
    use crate::pipeline::PerTxCapPolicy;

    #[test]
    fn parallel_and_single_thread_reports_are_identical() -> Result<(), CoreError> {
        let hw = HardwareProfile::detect();
        let base_tuning = TuningConfig::from_hardware(&hw);
        let mut dir = PayeeDirectorySoa::with_capacity(8, &base_tuning, 10);

        let alice = EvmAddress::from_hex("0x12345678000000000000000000000000abcdef12")?;
        let alice_c = IdentityCommitment::derive("Alice", "s1");
        let spoof = EvmAddress::from_hex("0x12345678ffffffffffffffffffffffffabcdef12")?;
        dir.register(alice, alice_c);

        let mut batch = PayrollBatchSoa::with_capacity(600);
        for i in 0_u32..600 {
            if i % 10 == 0 {
                batch.push(spoof, TUsd8Amount::from_micro_units(100_000)?, alice_c)?;
            } else {
                batch.push(alice, TUsd8Amount::from_micro_units(100_000)?, alice_c)?;
            }
        }

        let policy = PerTxCapPolicy {
            max_micro_units: 1_000_000,
        };
        let single_cfg = TuningConfig {
            max_workers: 1,
            parallel_threshold: usize::MAX,
            ..base_tuning
        };
        let parallel_cfg = TuningConfig {
            max_workers: 4,
            parallel_threshold: 64,
            chunk_elems: 64,
            ..base_tuning
        };

        let r_single = verify_batch_adaptive(&batch, &dir, &policy, &single_cfg)?;
        let r_par = verify_batch_adaptive(&batch, &dir, &policy, &parallel_cfg)?;

        assert_eq!(r_single.decisions, r_par.decisions);
        assert_eq!(r_single.approved_count, 540);
        assert_eq!(r_single.rejected_count, 60);
        assert_eq!(r_single.approved_micro_units, r_par.approved_micro_units);
        assert!(matches!(
            r_par.decisions.first(),
            Some(BatchRowDecision::RejectedCop { .. })
        ));
        Ok(())
    }
}
