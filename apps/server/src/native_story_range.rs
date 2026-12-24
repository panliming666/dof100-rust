//! Read-only original story range plan, bound to a currently stored role.
use crate::ErrorCode;
use dof100_domain::{
    AccountId,
    native_story_range::{RangeError, RangeProposal, RangeQuestState, RangeRequest, plan_range},
};
use dof100_storage::{CharacterRepository, CharacterVersion};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedStoryRangeState<'a> {
    pub version: CharacterVersion,
    /// Produced by an authenticated current original Town session and its
    /// original quest eligibility evaluator, not by caller-supplied C33.
    pub original: RangeQuestState<'a>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryRangePlan {
    pub version: CharacterVersion,
    pub proposal: RangeProposal,
}

pub struct StoryRangeService<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterRepository> StoryRangeService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    pub fn plan_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        trusted: TrustedStoryRangeState<'_>,
        body: &[u8],
    ) -> Result<StoryRangePlan, ErrorCode> {
        if caller != expected.owner
            || trusted.version.owner != expected.owner
            || trusted.version.id != expected.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if trusted.version.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let request = RangeRequest::decode(body).map_err(map_error)?;
        let row = self.store.load(expected.owner, expected.id)?;
        if row.state.owner() != expected.owner || row.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if row.revision != expected.revision || row.state.level() != trusted.original.level {
            return Err(ErrorCode::Conflict);
        }
        // No save, move, successful ACK, hand-in or reward.
        let proposal = plan_range(trusted.original, request).map_err(map_error)?;
        Ok(StoryRangePlan {
            version: expected,
            proposal,
        })
    }
}

fn map_error(error: RangeError) -> ErrorCode {
    match error {
        RangeError::InvalidBody => ErrorCode::InvalidCommand,
        RangeError::UnsupportedQuest => ErrorCode::Unavailable,
        RangeError::Ineligible | RangeError::WrongLocation => ErrorCode::EligibilityRequired,
    }
}
