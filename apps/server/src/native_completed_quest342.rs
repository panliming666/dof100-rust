//! Original N342 uncompressed table candidate, not a network frame.
use dof100_domain::{
    native_faction_question::{BRANCH_IDS, QUESTION_IDS, branch},
    native_posttutorial_rewards::{FIRST_STORY_QUEST, FIRST_TOWN_QUEST, TownRewardScope},
};
use std::collections::BTreeSet;

pub const COMPLETION_FLAGS: usize = 30_000;
pub const RAW_N342_LENGTH: usize = 4 + COMPLETION_FLAGS;

/// Complete independently observed original effective-completed list.
/// Missing hidden/legacy closures must not be treated as an empty list.
/// Scope is descriptive; it is not authentication or a selection lease.
#[derive(Clone, Copy, Debug)]
pub struct EffectiveCompletionSnapshot<'a> {
    pub scope: TownRewardScope,
    pub complete: bool,
    pub current_player: bool,
    pub effective_completed: &'a [u32],
    /// Only actual persisted question answers, not inferred from a branch.
    pub faction_answers: &'a [SavedCompletedQuestion],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KnownQuestionAnswer {
    VerifiedLegacyNoAnswer,
    VerifiedAnswer(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SavedCompletedQuestion {
    pub scope: TownRewardScope,
    pub quest: u16,
    pub answer: KnownQuestionAnswer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Completion342Error {
    WrongScope,
    IncompleteObservation,
    UnsupportedCompletedQuest,
    DuplicateCompletion,
    MissingQuestionAnswer,
    InvalidQuestionAnswer,
    UnexpectedQuestionAnswer,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedRawCompletion342 {
    scope: TownRewardScope,
    raw_table: Vec<u8>,
}

impl PreparedRawCompletion342 {
    pub fn scope(&self) -> TownRewardScope {
        self.scope
    }

    /// This is the pre-ZLibStream table, NOT an encoded N342 body/frame.
    /// No compression or dispatch is implemented here.
    pub fn raw_table(&self) -> &[u8] {
        &self.raw_table
    }
}

fn supported_ordinary(id: u32) -> bool {
    matches!(id, FIRST_STORY_QUEST | FIRST_TOWN_QUEST | 3867)
        || BRANCH_IDS.iter().any(|&quest| u32::from(quest) == id)
}

/// Closed source-verified IDs only. The original 342 skips IDs outside
/// 1..29999; unknown in-range IDs need an expanded, truly verified complete
/// projection, not a silently omitted zero. Malformed/duplicate witnesses
/// are conservatively rejected. We do not try to compute EffectiveCompleted
/// or invent hidden completions from the raw role ledger.
pub fn prepare_raw_completion342(
    observation: EffectiveCompletionSnapshot<'_>,
    expected: TownRewardScope,
) -> Result<PreparedRawCompletion342, Completion342Error> {
    use Completion342Error as E;
    if observation.scope != expected
        || observation
            .faction_answers
            .iter()
            .any(|fact| fact.scope != expected)
    {
        return Err(E::WrongScope);
    }
    if !observation.complete || !observation.current_player {
        return Err(E::IncompleteObservation);
    }

    let mut ids = BTreeSet::new();
    for &id in observation.effective_completed {
        if !ids.insert(id) {
            return Err(E::DuplicateCompletion);
        }
        if id > 0
            && id < COMPLETION_FLAGS as u32
            && !supported_ordinary(id)
            && !QUESTION_IDS.iter().any(|&quest| u32::from(quest) == id)
        {
            return Err(E::UnsupportedCompletedQuest);
        }
    }
    let mut seen_answers = BTreeSet::new();
    for fact in observation.faction_answers {
        if !QUESTION_IDS.contains(&fact.quest)
            || !ids.contains(&u32::from(fact.quest))
            || !seen_answers.insert(fact.quest)
        {
            return Err(E::UnexpectedQuestionAnswer);
        }
        if matches!(fact.answer, KnownQuestionAnswer::VerifiedAnswer(answer) if branch(fact.quest, answer).is_none())
        {
            return Err(E::InvalidQuestionAnswer);
        }
    }

    let mut table = vec![0; RAW_N342_LENGTH];
    table[..4].copy_from_slice(&(COMPLETION_FLAGS as u32).to_le_bytes());
    for id in ids {
        // Source ignores the reserved zero and out-of-range IDs.
        if id == 0 || id >= COMPLETION_FLAGS as u32 {
            continue;
        }
        let flag = if QUESTION_IDS.contains(&(id as u16)) {
            let saved = observation
                .faction_answers
                .iter()
                .find(|fact| u32::from(fact.quest) == id)
                .ok_or(E::MissingQuestionAnswer)?;
            match saved.answer {
                KnownQuestionAnswer::VerifiedLegacyNoAnswer => 1,
                KnownQuestionAnswer::VerifiedAnswer(answer) => answer + 1,
            }
        } else {
            1
        };
        table[4 + id as usize] = flag;
    }
    Ok(PreparedRawCompletion342 {
        scope: expected,
        raw_table: table,
    })
}
