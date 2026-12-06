//! Witness-carrying affine payment pipeline (`DraftPayment -> VerifiedPayment ->
//! AuthorizedPayment -> SettledPayment`) with zero `PhantomData` and zero dead fields.

use crate::address::EvmAddress;
use crate::amount::TUsd8Amount;
use crate::cop::{IdentityCommitment, PayeeVerifier, VerificationOutcome};
use crate::error::CoreError;

/// Policy trait governing whether a verified payment intent is permitted to settle.
pub trait GuardrailPolicy {
    /// Evaluates the payment intent against policy constraints, returning a policy tag.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::PolicyRejected`] if any constraint is violated.
    fn authorize(&self, recipient: EvmAddress, amount: TUsd8Amount) -> Result<u32, CoreError>;
}

/// Simple per-transaction micro-unit cap policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerTxCapPolicy {
    /// Maximum allowed `tUSD8` micro-units per single transaction.
    pub max_micro_units: u128,
}

impl GuardrailPolicy for PerTxCapPolicy {
    fn authorize(&self, _recipient: EvmAddress, amount: TUsd8Amount) -> Result<u32, CoreError> {
        if amount.micro_units() > self.max_micro_units {
            return Err(CoreError::PolicyRejected {
                reason: "amount exceeds per-transaction cap",
            });
        }
        Ok(1)
    }
}

/// Settlement port executing an [`AuthorizedPayment`] on the target rail.
pub trait SettlementStrategy {
    /// Submits and settles an authorized payment, returning the 32-byte tx hash.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::SettlementFailed`] if the backend cannot settle the payment.
    fn settle(
        &self,
        recipient: EvmAddress,
        amount: TUsd8Amount,
        commitment: IdentityCommitment,
    ) -> Result<[u8; 32], CoreError>;
}

/// Stage 1: Unverified payment intent carrying only fields known at draft time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftPayment {
    recipient: EvmAddress,
    amount: TUsd8Amount,
    expected_commitment: IdentityCommitment,
}

/// Stage 2: Witness proving the recipient passed Confirmation of Payee verification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedPayment {
    recipient: EvmAddress,
    amount: TUsd8Amount,
    commitment: IdentityCommitment,
}

/// Stage 3: Witness proving the verified payment also passed all guardrail policies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthorizedPayment {
    recipient: EvmAddress,
    amount: TUsd8Amount,
    commitment: IdentityCommitment,
    policy_tag: u32,
}

/// Stage 4 (Terminal): Settled payment carrying a guaranteed non-optional 32-byte tx hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledPayment {
    recipient: EvmAddress,
    amount: TUsd8Amount,
    tx_hash: [u8; 32],
}

impl DraftPayment {
    /// Constructs a new unverified payment intent.
    #[must_use]
    pub const fn new(
        recipient: EvmAddress,
        amount: TUsd8Amount,
        expected_commitment: IdentityCommitment,
    ) -> Self {
        Self {
            recipient,
            amount,
            expected_commitment,
        }
    }

    /// Runs Confirmation of Payee verification, consuming `self` to produce a [`VerifiedPayment`].
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::AddressPoisoningDetected`] if a lookalike attack is detected,
    /// or [`CoreError::PayeeMismatch`] if unregistered or mismatched.
    pub fn verify<V: PayeeVerifier>(self, verifier: &V) -> Result<VerifiedPayment, CoreError> {
        match verifier.verify(self.recipient, self.expected_commitment) {
            VerificationOutcome::ExactMatch => Ok(VerifiedPayment {
                recipient: self.recipient,
                amount: self.amount,
                commitment: self.expected_commitment,
            }),
            VerificationOutcome::PoisoningSuspected {
                matching_nibbles, ..
            } => Err(CoreError::AddressPoisoningDetected { matching_nibbles }),
            VerificationOutcome::CommitmentMismatch => Err(CoreError::PayeeMismatch {
                reason: "payee identity commitment mismatch",
            }),
            VerificationOutcome::Unregistered => Err(CoreError::PayeeMismatch {
                reason: "payee address is not registered",
            }),
        }
    }
}

impl VerifiedPayment {
    /// Evaluates guardrail policies, consuming `self` to produce an [`AuthorizedPayment`].
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::PolicyRejected`] if `policy` rejects the transfer.
    pub fn authorize<P: GuardrailPolicy>(self, policy: &P) -> Result<AuthorizedPayment, CoreError> {
        let policy_tag = policy.authorize(self.recipient, self.amount)?;
        Ok(AuthorizedPayment {
            recipient: self.recipient,
            amount: self.amount,
            commitment: self.commitment,
            policy_tag,
        })
    }
}

impl AuthorizedPayment {
    /// Returns the policy witness tag recorded during authorization.
    #[must_use]
    pub const fn policy_tag(&self) -> u32 {
        self.policy_tag
    }

    /// Settles the payment through `strategy`, producing a terminal [`SettledPayment`].
    ///
    /// # Errors
    ///
    /// Returns [`CoreError::SettlementFailed`] if `strategy` fails.
    pub fn settle<S: SettlementStrategy>(self, strategy: &S) -> Result<SettledPayment, CoreError> {
        let tx_hash = strategy.settle(self.recipient, self.amount, self.commitment)?;
        Ok(SettledPayment {
            recipient: self.recipient,
            amount: self.amount,
            tx_hash,
        })
    }
}

impl SettledPayment {
    /// Returns the settled recipient address.
    #[must_use]
    pub const fn recipient(&self) -> EvmAddress {
        self.recipient
    }

    /// Returns the settled `tUSD8` amount.
    #[must_use]
    pub const fn amount(&self) -> TUsd8Amount {
        self.amount
    }

    /// Returns the non-optional 32-byte settlement transaction hash.
    #[must_use]
    pub const fn tx_hash(&self) -> &[u8; 32] {
        &self.tx_hash
    }
}

#[cfg(test)]
mod tests {
    use super::{DraftPayment, PerTxCapPolicy, SettlementStrategy};
    use crate::address::EvmAddress;
    use crate::amount::TUsd8Amount;
    use crate::cop::IdentityCommitment;
    use crate::directory::PayeeDirectorySoa;
    use crate::error::CoreError;
    use crate::hw::{HardwareProfile, TuningConfig};

    struct DryRunRail;

    impl SettlementStrategy for DryRunRail {
        fn settle(
            &self,
            _recipient: EvmAddress,
            _amount: TUsd8Amount,
            commitment: IdentityCommitment,
        ) -> Result<[u8; 32], CoreError> {
            Ok(*commitment.as_bytes())
        }
    }

    #[test]
    fn witness_pipeline_transitions_end_to_end() -> Result<(), CoreError> {
        let tuning = TuningConfig::from_hardware(&HardwareProfile::detect());
        let mut dir = PayeeDirectorySoa::with_capacity(4, &tuning, 10);
        let addr = EvmAddress::from_hex("0x12345678000000000000000000000000abcdef12")?;
        let commit = IdentityCommitment::derive("Acme Payroll", "s1");
        dir.register(addr, commit);

        let policy = PerTxCapPolicy {
            max_micro_units: 5_000_000,
        };
        let settled = DraftPayment::new(addr, TUsd8Amount::from_micro_units(1_000_000)?, commit)
            .verify(&dir)?
            .authorize(&policy)?
            .settle(&DryRunRail)?;

        assert_eq!(settled.tx_hash(), commit.as_bytes());
        Ok(())
    }
}
