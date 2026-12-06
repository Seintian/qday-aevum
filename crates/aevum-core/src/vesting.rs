//! Deterministic fixed-point linear-cliff vesting schedules and Data-Oriented SoA
//! batch evaluation for `tUSD8` streaming payroll.

use serde::{Deserialize, Serialize};

use crate::amount::TUsd8Amount;
use crate::branchless::vested_micro_units_branchless;
use crate::error::CoreError;

/// Validated linear-cliff vesting schedule (`start <= cliff <= end` and `end > start`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VestingSchedule {
    total_micro_units: u128,
    start_ts: u64,
    cliff_ts: u64,
    end_ts: u64,
}

impl VestingSchedule {
    /// Constructs a validated vesting schedule.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::InvalidVestingSchedule`] if `start_ts > cliff_ts`,
    /// `cliff_ts > end_ts`, or `end_ts == start_ts`.
    pub const fn new(
        total: TUsd8Amount,
        start_ts: u64,
        cliff_ts: u64,
        end_ts: u64,
    ) -> Result<Self, CoreError> {
        if start_ts > cliff_ts || cliff_ts > end_ts || end_ts == start_ts {
            return Err(CoreError::InvalidVestingSchedule);
        }
        Ok(Self {
            total_micro_units: total.micro_units(),
            start_ts,
            cliff_ts,
            end_ts,
        })
    }

    /// Returns total vested `tUSD8` micro-units at timestamp `now_ts` (branchless).
    #[inline]
    #[must_use]
    pub const fn vested_at(&self, now_ts: u64) -> u128 {
        vested_micro_units_branchless(
            self.total_micro_units,
            self.start_ts,
            self.cliff_ts,
            self.end_ts,
            now_ts,
        )
    }

    /// Returns currently claimable micro-units given `already_claimed`.
    #[inline]
    #[must_use]
    pub const fn claimable_at(&self, now_ts: u64, already_claimed: u128) -> u128 {
        self.vested_at(now_ts).saturating_sub(already_claimed)
    }

    /// Returns refundable unvested micro-units if revoked at `now_ts`.
    #[inline]
    #[must_use]
    pub const fn refundable_at(&self, now_ts: u64) -> u128 {
        self.total_micro_units
            .saturating_sub(self.vested_at(now_ts))
    }
}

/// Columnar Structure-of-Arrays (SoA) batch of vesting streams for cache-coherent,
/// auto-vectorizable evaluation with zero inner-loop heap allocations.
#[derive(Debug, Default, Clone)]
pub struct VestingBatchSoa {
    totals: Vec<u128>,
    starts: Vec<u64>,
    cliffs: Vec<u64>,
    ends: Vec<u64>,
    claimed: Vec<u128>,
}

impl VestingBatchSoa {
    /// Creates a pre-allocated columnar vesting batch.
    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            totals: Vec::with_capacity(cap),
            starts: Vec::with_capacity(cap),
            cliffs: Vec::with_capacity(cap),
            ends: Vec::with_capacity(cap),
            claimed: Vec::with_capacity(cap),
        }
    }

    /// Appends a validated schedule and its already-claimed amount.
    pub fn push(&mut self, schedule: VestingSchedule, already_claimed: u128) {
        self.totals.push(schedule.total_micro_units);
        self.starts.push(schedule.start_ts);
        self.cliffs.push(schedule.cliff_ts);
        self.ends.push(schedule.end_ts);
        self.claimed.push(already_claimed);
    }

    /// Returns the number of streams in the batch.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.totals.len()
    }

    /// Returns `true` if the batch has no streams.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.totals.is_empty()
    }

    /// Evaluates claimable micro-units for every stream at `now_ts` into `out_claimable`
    /// with zero heap allocation and returns the checked total claimable sum.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::BatchLengthMismatch`] if `out_claimable.len() != self.len()`
    /// or [`CoreError::AmountOverflow`] if the aggregate sum exceeds `u128::MAX`.
    pub fn evaluate_claimable_into(
        &self,
        now_ts: u64,
        out_claimable: &mut [u128],
    ) -> Result<u128, CoreError> {
        if out_claimable.len() != self.len() {
            return Err(CoreError::BatchLengthMismatch);
        }

        let mut total_claimable = 0_u128;
        let iter = self
            .totals
            .iter()
            .zip(self.starts.iter())
            .zip(self.cliffs.iter())
            .zip(self.ends.iter())
            .zip(self.claimed.iter())
            .zip(out_claimable.iter_mut());

        for (((((&total, &start), &cliff), &end), &claimed), dst) in iter {
            let vested = vested_micro_units_branchless(total, start, cliff, end, now_ts);
            let claimable = vested.saturating_sub(claimed);
            *dst = claimable;
            total_claimable = total_claimable
                .checked_add(claimable)
                .ok_or(CoreError::AmountOverflow)?;
        }

        Ok(total_claimable)
    }
}

#[cfg(test)]
mod tests {
    use super::{VestingBatchSoa, VestingSchedule};
    use crate::amount::TUsd8Amount;
    use crate::error::CoreError;

    #[test]
    fn vesting_conservation_invariant_holds() -> Result<(), CoreError> {
        let total = TUsd8Amount::from_micro_units(10_000_000)?;
        let sched = VestingSchedule::new(total, 1_000, 1_250, 2_000)?;

        for now in [900_u64, 1_000, 1_249, 1_250, 1_500, 1_999, 2_000, 3_000] {
            let vested = sched.vested_at(now);
            let refund = sched.refundable_at(now);
            assert_eq!(vested + refund, total.micro_units());
        }
        Ok(())
    }

    #[test]
    fn soa_batch_evaluates_multiple_streams_without_alloc() -> Result<(), CoreError> {
        let mut batch = VestingBatchSoa::with_capacity(2);
        batch.push(
            VestingSchedule::new(TUsd8Amount::from_micro_units(1_000_000)?, 0, 50, 100)?,
            100_000,
        );
        batch.push(
            VestingSchedule::new(TUsd8Amount::from_micro_units(2_000_000)?, 0, 80, 100)?,
            0,
        );
        let mut out = [0_u128; 2];
        let sum = batch.evaluate_claimable_into(60, &mut out)?;
        assert_eq!(out, [500_000, 0]);
        assert_eq!(sum, 500_000);
        Ok(())
    }
}
