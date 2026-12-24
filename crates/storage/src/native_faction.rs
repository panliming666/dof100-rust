//! Special native faction answer transaction. Generic character replacement
//! remains unable to modify or erase existing native faction evidence.
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{
    native_faction_question::QuestionRequest,
    native_faction_state::{
        NativeFactionAnswerEffect, NativeFactionAnswerError, NativeFactionLocation,
    },
};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FactionTransactionError {
    Domain(NativeFactionAnswerError),
    Store(StoreError),
}
impl fmt::Display for FactionTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => write!(f, "native faction answer: {error:?}"),
            Self::Store(error) => error.fmt(f),
        }
    }
}
impl Error for FactionTransactionError {}
impl From<NativeFactionAnswerError> for FactionTransactionError {
    fn from(error: NativeFactionAnswerError) -> Self {
        Self::Domain(error)
    }
}
impl From<StoreError> for FactionTransactionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeFactionWrite {
    row: VersionedCharacter,
    effect: NativeFactionAnswerEffect,
}

impl NativeFactionWrite {
    pub fn row(&self) -> &VersionedCharacter {
        &self.row
    }

    pub fn effect(&self) -> NativeFactionAnswerEffect {
        self.effect
    }
}

impl VersionedCharacter {
    /// Detached candidate only: callers cannot submit an arbitrary role
    /// replacement. The actual repository must lock and compare the row,
    /// write this exact candidate once on Recorded, and never write Replay.
    pub fn checked_faction_answer(
        &self,
        expected: CharacterVersion,
        location: NativeFactionLocation,
        request: QuestionRequest,
    ) -> Result<NativeFactionWrite, FactionTransactionError> {
        if self.state.owner() != expected.owner || self.state.id() != expected.id {
            return Err(StoreError::NotFound.into());
        }
        if self.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let mut state = self.state.clone();
        let effect = state.apply_native_faction_answer(location, request)?;
        let revision = match effect {
            NativeFactionAnswerEffect::Replay => self.revision,
            NativeFactionAnswerEffect::Recorded => self
                .revision
                .checked_add(1)
                .ok_or(StoreError::RevisionOverflow)?,
        };
        Ok(NativeFactionWrite {
            row: VersionedCharacter { state, revision },
            effect,
        })
    }
}

/// No default generic-save implementation. Original position evidence must
/// come from the trusted current original session, never from C33 payload.
pub trait CharacterFactionRepository: CharacterRepository {
    fn answer_native_faction(
        &self,
        expected: CharacterVersion,
        location: NativeFactionLocation,
        request: QuestionRequest,
    ) -> Result<NativeFactionWrite, FactionTransactionError>;
}

impl CharacterFactionRepository for MemoryCharacterRepository {
    fn answer_native_faction(
        &self,
        expected: CharacterVersion,
        location: NativeFactionLocation,
        request: QuestionRequest,
    ) -> Result<NativeFactionWrite, FactionTransactionError> {
        let mut rows = self.rows.write().map_err(|_| StoreError::Unavailable)?;
        let current = rows
            .get_mut(&expected.id)
            .filter(|row| row.state.owner() == expected.owner)
            .ok_or(StoreError::NotFound)?;
        let candidate = current.checked_faction_answer(expected, location, request)?;
        if candidate.effect() == NativeFactionAnswerEffect::Recorded {
            *current = candidate.row().clone();
        }
        Ok(candidate)
    }
}
