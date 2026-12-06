//! Type-State payment lifecycle (`Draft -> Authorized -> Settled`) paired with
//! Strategy traits for guardrail policies and settlement backends.

use core::marker::PhantomData;

use crate::amount::TUsd8Amount;
use crate::error::CoreError;

/// Initial unverified state of a payment intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Draft;

/// State indicating the payment passed all configured guardrail policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Authorized;

/// Terminal state indicating the payment was settled by a [`SettlementStrategy`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settled;

/// Strategy trait governing whether a payment intent is permitted to settle.
pub trait GuardrailPolicy {
    /// Evaluates the payment intent against policy constraints.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::PolicyRejected`] if any constraint is violated.
    fn authorize(&self, recipient: &str, amount: TUsd8Amount) -> Result<(), CoreError>;
}

/// Strategy trait executing settlement of an [`Authorized`] payment.
pub trait SettlementStrategy {
    /// Submits and settles an authorized payment, returning a receipt identifier.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::SettlementFailed`] if the backend cannot settle the payment.
    fn settle(&self, recipient: &str, amount: TUsd8Amount) -> Result<String, CoreError>;
}

/// Type-State payment intent that enforces authorization before settlement at compile time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment<State> {
    recipient: String,
    amount: TUsd8Amount,
    receipt: Option<String>,
    _state: PhantomData<State>,
}

impl Payment<Draft> {
    /// Creates a new payment intent in the [`Draft`] state.
    #[must_use]
    pub const fn draft(recipient: String, amount: TUsd8Amount) -> Self {
        Self {
            recipient,
            amount,
            receipt: None,
            _state: PhantomData,
        }
    }

    /// Transitions the payment from [`Draft`] to [`Authorized`] via a [`GuardrailPolicy`].
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::PolicyRejected`] if `policy` rejects the intent.
    pub fn authorize<P: GuardrailPolicy>(
        self,
        policy: &P,
    ) -> Result<Payment<Authorized>, CoreError> {
        policy.authorize(&self.recipient, self.amount)?;
        Ok(Payment {
            recipient: self.recipient,
            amount: self.amount,
            receipt: None,
            _state: PhantomData,
        })
    }
}

impl Payment<Authorized> {
    /// Transitions the payment from [`Authorized`] to [`Settled`] via a [`SettlementStrategy`].
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::SettlementFailed`] if `strategy` fails to settle the payment.
    pub fn settle<S: SettlementStrategy>(
        self,
        strategy: &S,
    ) -> Result<Payment<Settled>, CoreError> {
        let receipt = strategy.settle(&self.recipient, self.amount)?;
        Ok(Payment {
            recipient: self.recipient,
            amount: self.amount,
            receipt: Some(receipt),
            _state: PhantomData,
        })
    }
}

impl Payment<Settled> {
    /// Returns the settlement receipt identifier recorded upon completion.
    #[must_use]
    pub fn receipt(&self) -> Option<&str> {
        self.receipt.as_deref()
    }
}

impl<State> Payment<State> {
    /// Returns the recipient identifier or EVM address.
    #[must_use]
    pub fn recipient(&self) -> &str {
        &self.recipient
    }

    /// Returns the validated `tUSD8` amount.
    #[must_use]
    pub const fn amount(&self) -> TUsd8Amount {
        self.amount
    }
}

#[cfg(test)]
mod tests {
    use super::{CoreError, GuardrailPolicy, Payment, SettlementStrategy, TUsd8Amount};

    struct CapPolicy {
        max_micro_units: u128,
    }

    impl GuardrailPolicy for CapPolicy {
        fn authorize(&self, _recipient: &str, amount: TUsd8Amount) -> Result<(), CoreError> {
            if amount.micro_units() > self.max_micro_units {
                return Err(CoreError::PolicyRejected {
                    reason: "amount exceeds per-transaction cap",
                });
            }
            Ok(())
        }
    }

    struct DryRunSettlement;

    impl SettlementStrategy for DryRunSettlement {
        fn settle(&self, recipient: &str, amount: TUsd8Amount) -> Result<String, CoreError> {
            Ok(format!("dryrun:{recipient}:{}", amount.micro_units()))
        }
    }

    #[test]
    fn type_state_pipeline_settles_authorized_payment() -> Result<(), CoreError> {
        let amount = TUsd8Amount::from_micro_units(500_000)?;
        let policy = CapPolicy {
            max_micro_units: 1_000_000,
        };
        let settled = Payment::draft(
            "0x000000000000000000000000000000000000dEaD".to_owned(),
            amount,
        )
        .authorize(&policy)?
        .settle(&DryRunSettlement)?;

        assert_eq!(
            settled.receipt(),
            Some("dryrun:0x000000000000000000000000000000000000dEaD:500000")
        );
        Ok(())
    }

    #[test]
    fn policy_rejection_prevents_authorization() -> Result<(), CoreError> {
        let amount = TUsd8Amount::from_micro_units(2_000_000)?;
        let policy = CapPolicy {
            max_micro_units: 1_000_000,
        };
        let result = Payment::draft(
            "0x000000000000000000000000000000000000dEaD".to_owned(),
            amount,
        )
        .authorize(&policy);

        assert_eq!(
            result,
            Err(CoreError::PolicyRejected {
                reason: "amount exceeds per-transaction cap",
            })
        );
        Ok(())
    }
}
