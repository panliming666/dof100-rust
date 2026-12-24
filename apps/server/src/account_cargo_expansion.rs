//! Trusted typed first account cargo expansion. No client body or full cargo projection.
use crate::{AccountCargoContext, AccountCargoHeaderProjection, AccountCargoPhase, ErrorCode};
use dof100_domain::{ACCOUNT_CARGO_FIRST_EXPANSION_SLOTS, AccountCargoExpansionError, AccountId};
use dof100_storage::{
    AccountCargoExpansionReceipt, AccountCargoExpansionRequest,
    AccountCargoExpansionTransactionError, AccountCargoFirstExpansionRepository,
    AccountCargoVersion, CharacterVersion,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExpansionCeraEvidence {
    Unknown,
    ConfirmedNonnegativeNoMutation,
}

/// External trusted evidence, not a credential or a balance. The original C#
/// checks nonnegative Cera even though the first expansion charges no Cera.
/// A real account's Cera is not modeled; V4 absence is never proof.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedExpansionCeraEvidence {
    pub character: CharacterVersion,
    pub cargo: AccountCargoVersion,
    pub evidence: ExpansionCeraEvidence,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedAccountCargoExpansion {
    receipt: AccountCargoExpansionReceipt,
}

impl CommittedAccountCargoExpansion {
    pub fn receipt(&self) -> &AccountCargoExpansionReceipt {
        &self.receipt
    }

    /// Known header only. No gold inside the warehouse or item list is inferred.
    pub fn header_projection(&self) -> AccountCargoHeaderProjection {
        AccountCargoHeaderProjection {
            version: AccountCargoVersion {
                owner: self.receipt.cargo.state.owner(),
                revision: self.receipt.cargo.revision,
            },
            capacity: self.receipt.cargo.state.capacity(),
        }
    }
}

impl From<AccountCargoExpansionTransactionError> for ErrorCode {
    fn from(error: AccountCargoExpansionTransactionError) -> Self {
        match error {
            AccountCargoExpansionTransactionError::Store(error) => error.into(),
            AccountCargoExpansionTransactionError::Domain(error) => match error {
                AccountCargoExpansionError::WrongAccount => Self::CharacterUnavailable,
                AccountCargoExpansionError::NotInitialCapacity => Self::Conflict,
                AccountCargoExpansionError::InsufficientGold => Self::InsufficientGold,
                AccountCargoExpansionError::LevelTooLow
                | AccountCargoExpansionError::GoldOutsideOriginalRange => Self::InvalidCommand,
            },
        }
    }
}

pub struct AccountCargoExpansionService<'a, R> {
    store: &'a R,
}

impl<'a, R: AccountCargoFirstExpansionRepository> AccountCargoExpansionService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// Trusted host must supply current selected Town scope and actual independent
    /// nonnegative-Cera evidence bound to both expected versions. Current synthetic
    /// fixtures can provide this; no real host or Cera verification source exists yet.
    /// Exactly one repository call; unknown outcomes may not be replayed.
    pub fn expand_first_trusted(
        &self,
        caller: AccountId,
        context: AccountCargoContext,
        request: AccountCargoExpansionRequest,
        evidence: Option<TrustedExpansionCeraEvidence>,
    ) -> Result<CommittedAccountCargoExpansion, ErrorCode> {
        let selected = context.selected.ok_or(ErrorCode::CharacterUnavailable)?;
        if selected.owner != caller
            || request.character.owner != caller
            || request.cargo.owner != caller
            || selected.id != request.character.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if context.phase != AccountCargoPhase::Town {
            return Err(ErrorCode::InvalidCommand);
        }
        if selected.revision != request.character.revision {
            return Err(ErrorCode::Conflict);
        }
        let evidence = evidence.ok_or(ErrorCode::EligibilityRequired)?;
        if evidence.character.owner != caller
            || evidence.cargo.owner != caller
            || evidence.character.id != selected.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if evidence.character != request.character || evidence.cargo != request.cargo {
            return Err(ErrorCode::Conflict);
        }
        if evidence.evidence != ExpansionCeraEvidence::ConfirmedNonnegativeNoMutation {
            return Err(ErrorCode::EligibilityRequired);
        }
        let receipt = self.store.expand_account_cargo_first(request)?;
        if receipt.character.state.owner() != caller
            || receipt.character.state.id() != selected.id
            || Some(receipt.character.revision) != selected.revision.checked_add(1)
            || receipt.cargo.state.owner() != caller
            || Some(receipt.cargo.revision) != request.cargo.revision.checked_add(1)
            || receipt.cargo.state.capacity() != ACCOUNT_CARGO_FIRST_EXPANSION_SLOTS
        {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(CommittedAccountCargoExpansion { receipt })
    }
}
