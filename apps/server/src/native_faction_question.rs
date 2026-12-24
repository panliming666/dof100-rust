//! Original faction question read-only plans and specialized trusted answer CAS.
use crate::ErrorCode;
use dof100_domain::{
    AccountId,
    native_faction_question::{
        AnswerProposal, FactionQuestionError, FactionQuestionState, QuestionRequest, plan_answer,
    },
    native_faction_state::{
        NativeFactionAnswerEffect, NativeFactionAnswerError, NativeFactionLocation,
    },
};
use dof100_storage::{
    CharacterFactionRepository, CharacterRepository, CharacterVersion, FactionTransactionError,
    NativeFactionWrite, VersionedCharacter,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedFactionQuestionState<'a> {
    pub version: CharacterVersion,
    /// Actual original job, location and quest data must come from the
    /// trusted original subsystem, NOT the request or synthetic QuestJournal.
    pub original: FactionQuestionState<'a>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FactionAnswerPlan {
    pub version: CharacterVersion,
    pub proposal: AnswerProposal,
}

pub struct FactionQuestionService<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterRepository> FactionQuestionService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// Plan only. Actual answer persistence must later CAS with readiness
    /// and original quest state. No save, no successful-response decision.
    pub fn plan_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        trusted: TrustedFactionQuestionState<'_>,
        body: &[u8],
    ) -> Result<FactionAnswerPlan, ErrorCode> {
        if caller != expected.owner
            || trusted.version.owner != expected.owner
            || trusted.version.id != expected.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if trusted.version.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let request = QuestionRequest::decode(body).map_err(map_error)?;
        let row = self.store.load(expected.owner, expected.id)?;
        if row.state.owner() != expected.owner || row.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if row.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let current = FactionQuestionState {
            // The actual loaded role owns level; do not trust stale supplied level.
            level: row.state.level(),
            ..trusted.original
        };
        let proposal = plan_answer(current, request).map_err(map_error)?;
        Ok(FactionAnswerPlan {
            version: expected,
            proposal,
        })
    }
}

fn map_error(error: FactionQuestionError) -> ErrorCode {
    match error {
        FactionQuestionError::InvalidBody | FactionQuestionError::InvalidChoice => {
            ErrorCode::InvalidCommand
        }
        FactionQuestionError::InvalidSavedState => ErrorCode::Unavailable,
        FactionQuestionError::WrongLocation
        | FactionQuestionError::WrongJob
        | FactionQuestionError::Ineligible => ErrorCode::EligibilityRequired,
        FactionQuestionError::ConflictingChoice => ErrorCode::Conflict,
    }
}

/// Only the trusted original current-session host may construct this
/// location/version evidence. The stored character supplies job, grow,
/// level and native accepted/completed history; C33 supplies only the answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedFactionAnswerContext {
    pub version: CharacterVersion,
    pub location: NativeFactionLocation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedFactionAnswer {
    receipt: NativeFactionWrite,
    request: QuestionRequest,
}

impl CommittedFactionAnswer {
    pub fn character(&self) -> &VersionedCharacter {
        self.receipt.row()
    }
    pub fn effect(&self) -> NativeFactionAnswerEffect {
        self.receipt.effect()
    }
    pub fn request(&self) -> QuestionRequest {
        self.request
    }
}

pub struct FactionAnswerService<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterFactionRepository> FactionAnswerService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// No quest completion, reward or actual C33 success ACK. The
    /// specialized store rechecks the current version under its lock, and
    /// returns only the exact answer/ready CAS or an unchanged replay.
    pub fn answer_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        trusted: TrustedFactionAnswerContext,
        body: &[u8],
    ) -> Result<CommittedFactionAnswer, ErrorCode> {
        if caller != expected.owner
            || trusted.version.owner != expected.owner
            || trusted.version.id != expected.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if trusted.version.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let request = QuestionRequest::decode(body).map_err(map_error)?;
        let current = self.store.load(expected.owner, expected.id)?;
        let predicted = current
            .checked_faction_answer(expected, trusted.location, request)
            .map_err(map_transaction_error)?;
        let receipt = self
            .store
            .answer_native_faction(expected, trusted.location, request)
            .map_err(map_transaction_error)?;
        if receipt != predicted {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        // Independently verify the same complete saved role/version. A
        // concurrent later update or failed readback is not a success proof;
        // do not retry a possibly committed answer transaction.
        let uncertain = match receipt.effect() {
            NativeFactionAnswerEffect::Recorded => ErrorCode::CommitOutcomeUnknown,
            NativeFactionAnswerEffect::Replay => ErrorCode::Conflict,
        };
        let observed = self
            .store
            .load(expected.owner, expected.id)
            .map_err(|_| uncertain)?;
        if &observed != receipt.row() {
            return Err(uncertain);
        }
        Ok(CommittedFactionAnswer { receipt, request })
    }
}

fn map_transaction_error(error: FactionTransactionError) -> ErrorCode {
    match error {
        FactionTransactionError::Store(error) => error.into(),
        FactionTransactionError::Domain(NativeFactionAnswerError::MissingState) => {
            ErrorCode::Unavailable
        }
        FactionTransactionError::Domain(NativeFactionAnswerError::WrongCharacter) => {
            ErrorCode::CharacterUnavailable
        }
        FactionTransactionError::Domain(NativeFactionAnswerError::Question(error)) => {
            map_error(error)
        }
    }
}
