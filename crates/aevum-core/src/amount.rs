//! Checked fixed-point representation for `tUSD8` (6 decimal places).

use crate::error::CoreError;

/// Scale factor for `tUSD8` (`10^6` micro-units per whole `tUSD8`).
pub const TUSD8_SCALE: u128 = 1_000_000;

/// Strictly positive, overflow-checked `tUSD8` amount in micro-units (`10^-6`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TUsd8Amount(u128);

impl TUsd8Amount {
    /// Constructs a validated `TUsd8Amount` from raw micro-units.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::ZeroAmount`] if `micro_units == 0`.
    pub const fn from_micro_units(micro_units: u128) -> Result<Self, CoreError> {
        if micro_units == 0 {
            return Err(CoreError::ZeroAmount);
        }
        Ok(Self(micro_units))
    }

    /// Returns the underlying raw micro-unit count.
    #[must_use]
    pub const fn micro_units(self) -> u128 {
        self.0
    }

    /// Adds two amounts using overflow-checked arithmetic.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::AmountOverflow`] if the sum exceeds `u128::MAX`.
    pub const fn checked_add(self, rhs: Self) -> Result<Self, CoreError> {
        match self.0.checked_add(rhs.0) {
            Some(total) => Ok(Self(total)),
            None => Err(CoreError::AmountOverflow),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CoreError, TUsd8Amount};

    #[test]
    fn rejects_zero_micro_units() {
        assert_eq!(TUsd8Amount::from_micro_units(0), Err(CoreError::ZeroAmount));
    }

    #[test]
    fn checked_add_detects_overflow() {
        let Ok(max_val) = TUsd8Amount::from_micro_units(u128::MAX) else {
            return;
        };
        let Ok(one) = TUsd8Amount::from_micro_units(1) else {
            return;
        };
        assert_eq!(max_val.checked_add(one), Err(CoreError::AmountOverflow));
    }
}
