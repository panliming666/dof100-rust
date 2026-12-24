//! Trusted, read-only application boundary for original faction question plans.
use crate::ErrorCode;
use dof100_domain::{
    AccountId,
    native_faction_question::{
        AnswerProposal, FactionQuestionError, FactionQuestionState, QuestionRequest, plan_answer,
    },
};
use dof100_storage::{CharacterRepository, CharacterVersion};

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
