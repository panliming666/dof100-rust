//! Trusted original C32 abandonment for the two faction question quests.
//! No acceptance, response/ACK, reward, real client or network path.
use crate::ErrorCode;
use dof100_domain::{AccountId, native_faction_state::NativeFactionAbandonError};
use dof100_storage::{
    CharacterFactionAbandonRepository, CharacterVersion, FactionAbandonTransactionError,
    NativeFactionAbandonWrite, VersionedCharacter,
};
use dof100_wire::{QUEST_GIVEUP32, QuestCommandRequest};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedFactionAbandonContext {
    pub version: CharacterVersion,
    /// Trusted current selected role, not derived from opaque C32 bytes.
    pub current_player: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedFactionAbandon {
    receipt: NativeFactionAbandonWrite,
}

impl CommittedFactionAbandon {
    pub fn character(&self) -> &VersionedCharacter {
        self.receipt.row()
    }
    pub fn quest(&self) -> u16 {
        self.receipt.quest()
    }
}

pub struct FactionAbandonService<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterFactionAbandonRepository> FactionAbandonService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// Use actual stored raw history; no Town/level/job/answer prerequisite
    /// beyond the original C32 active/not-completed condition.
    pub fn abandon_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        trusted: TrustedFactionAbandonContext,
        body: &[u8],
    ) -> Result<CommittedFactionAbandon, ErrorCode> {
        if !trusted.current_player
            || caller != expected.owner
            || trusted.version.owner != expected.owner
            || trusted.version.id != expected.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if trusted.version.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let request = QuestCommandRequest::decode(QUEST_GIVEUP32, body)
            .map_err(|_| ErrorCode::InvalidCommand)?;
        let quest = request.quest_id();
        if !matches!(quest, 3868 | 3869) {
            return Err(ErrorCode::InvalidCommand);
        }
        let current = self.store.load(expected.owner, expected.id)?;
        let predicted = current
            .checked_faction_abandon(expected, trusted.current_player, quest)
            .map_err(map_transaction_error)?;
        let receipt = self
            .store
            .abandon_native_faction(expected, trusted.current_player, quest)
            .map_err(map_transaction_error)?;
        if receipt != predicted {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        let observed = self
            .store
            .load(expected.owner, expected.id)
            .map_err(|_| ErrorCode::CommitOutcomeUnknown)?;
        if &observed != receipt.row() {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(CommittedFactionAbandon { receipt })
    }
}

fn map_transaction_error(error: FactionAbandonTransactionError) -> ErrorCode {
    match error {
        FactionAbandonTransactionError::Store(error) => error.into(),
        FactionAbandonTransactionError::Domain(NativeFactionAbandonError::MissingState) => {
            ErrorCode::Unavailable
        }
        FactionAbandonTransactionError::Domain(NativeFactionAbandonError::WrongCharacter) => {
            ErrorCode::CharacterUnavailable
        }
        FactionAbandonTransactionError::Domain(NativeFactionAbandonError::UnsupportedQuest) => {
            ErrorCode::InvalidCommand
        }
        FactionAbandonTransactionError::Domain(NativeFactionAbandonError::Ineligible) => {
            ErrorCode::EligibilityRequired
        }
    }
}
