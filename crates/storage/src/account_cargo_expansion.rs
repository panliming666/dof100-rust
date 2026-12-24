//! Known first account cargo expansion, with the same two-entity CAS boundary as C305.
use crate::{
    AccountCargoRepository, AccountCargoVersion, CharacterVersion, MemoryCharacterRepository,
    StoreError, VersionedAccountCargo, VersionedCharacter,
};
use dof100_domain::{AccountCargoExpansionError, plan_account_cargo_first_expansion};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoExpansionRequest {
    pub character: CharacterVersion,
    pub cargo: AccountCargoVersion,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountCargoExpansionReceipt {
    pub character: VersionedCharacter,
    pub cargo: VersionedAccountCargo,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCargoExpansionTransactionError {
    Domain(AccountCargoExpansionError),
    Store(StoreError),
}

impl fmt::Display for AccountCargoExpansionTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => error.fmt(f),
            Self::Store(error) => error.fmt(f),
        }
    }
}
impl Error for AccountCargoExpansionTransactionError {}
impl From<StoreError> for AccountCargoExpansionTransactionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}
impl From<AccountCargoExpansionError> for AccountCargoExpansionTransactionError {
    fn from(error: AccountCargoExpansionError) -> Self {
        Self::Domain(error)
    }
}

impl AccountCargoExpansionRequest {
    pub fn validate_scope(self) -> Result<(), AccountCargoExpansionTransactionError> {
        if self.character.owner != self.cargo.owner {
            return Err(StoreError::NotFound.into());
        }
        Ok(())
    }

    /// Both actual rows must be protected through a single atomic commit.
    /// No scope, currency, version or capacity can be invented by a missing row.
    pub fn prepare_locked(
        self,
        character: Option<&VersionedCharacter>,
        cargo: Option<&VersionedAccountCargo>,
    ) -> Result<AccountCargoExpansionReceipt, AccountCargoExpansionTransactionError> {
        self.validate_scope()?;
        let current_character = character
            .filter(|row| {
                row.state.id() == self.character.id && row.state.owner() == self.character.owner
            })
            .ok_or(StoreError::NotFound)?;
        let current_cargo = cargo
            .filter(|row| row.state.owner() == self.cargo.owner)
            .ok_or(StoreError::NotFound)?;
        if current_character.revision != self.character.revision
            || current_cargo.revision != self.cargo.revision
        {
            return Err(StoreError::RevisionConflict.into());
        }
        let plan =
            plan_account_cargo_first_expansion(&current_character.state, current_cargo.state)?;
        let character =
            current_character.checked_replacement(self.character.revision, plan.character)?;
        let revision = current_cargo
            .revision
            .checked_add(1)
            .ok_or(StoreError::RevisionOverflow)?;
        Ok(AccountCargoExpansionReceipt {
            character,
            cargo: VersionedAccountCargo {
                state: plan.cargo,
                revision,
            },
        })
    }
}

/// Trusted caller has already verified original Cera eligibility and current role.
/// Existing C305/v1/v2 implementations do not acquire this additional capability.
pub trait AccountCargoFirstExpansionRepository: AccountCargoRepository {
    fn expand_account_cargo_first(
        &self,
        request: AccountCargoExpansionRequest,
    ) -> Result<AccountCargoExpansionReceipt, AccountCargoExpansionTransactionError>;
}

impl AccountCargoFirstExpansionRepository for MemoryCharacterRepository {
    fn expand_account_cargo_first(
        &self,
        request: AccountCargoExpansionRequest,
    ) -> Result<AccountCargoExpansionReceipt, AccountCargoExpansionTransactionError> {
        request.validate_scope()?;
        // Exactly the existing Memory C305 role-table -> account-header lock order.
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let mut cargo = self
            .account_cargo
            .write()
            .map_err(|_| StoreError::Unavailable)?;
        let receipt = request.prepare_locked(
            rows.get(&request.character.id),
            cargo.get(&request.cargo.owner),
        )?;
        rows.insert(request.character.id, receipt.character.clone());
        cargo.insert(request.cargo.owner, receipt.cargo);
        Ok(receipt)
    }
}
