//! Optional trusted native faction state for an explicitly initialized role.
//! This is not the synthetic quest journal or an automatic character import.

use crate::{
    AccountId, Character, CharacterId,
    native_faction_question::{
        AnswerProposal, AnswerState, BRANCH_IDS, FactionQuestionError, FactionQuestionState,
        QuestionRequest, branch, plan_answer,
    },
};
use std::collections::BTreeSet;

/// Original N342 completed bitmap indexes 1..29999. A wider unknown native
/// quest catalog must use an explicitly versioned future state contract.
pub const NATIVE_FACTION_MAX_QUEST_ID: u16 = 29999;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeFactionSnapshot {
    pub owner: AccountId,
    pub character: CharacterId,
    pub job: u8,
    /// Raw native GetGrowType byte, never defaulted or synthesized.
    pub grow_type: u8,
    /// Full trusted original ordered sets, not synthetic QuestJournal.
    pub accepted: Vec<u16>,
    pub completed: Vec<u16>,
    pub prior_choice: Option<u16>,
    pub question_3868: AnswerState,
    pub question_3869: AnswerState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeFactionState(NativeFactionSnapshot);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFactionError {
    InvalidState,
    AlreadyInitialized,
    WrongCharacter,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeFactionLocation {
    pub current_player: bool,
    pub in_town: bool,
    pub town: u32,
    pub area: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NativeFactionTransition {
    /// A detached candidate, not a successful persisted answer.
    Record(NativeFactionState),
    Replay,
}

fn valid_quest_ids(ids: &[u16]) -> bool {
    if ids.len() > usize::from(NATIVE_FACTION_MAX_QUEST_ID) {
        return false;
    }
    let mut seen = BTreeSet::new();
    ids.iter()
        .all(|&id| (1..=NATIVE_FACTION_MAX_QUEST_ID).contains(&id) && seen.insert(id))
}

impl NativeFactionState {
    /// Strict restoration: preserve saved order and legitimate legacy
    /// absence of answers. An ID may appear in both accepted and completed
    /// (old stale history); the original eligibility logic filters it.
    /// Duplicates within a set and invalid answer/choice values are refused.
    pub fn restore(snapshot: NativeFactionSnapshot) -> Result<Self, NativeFactionError> {
        if snapshot.job > 15
            || !valid_quest_ids(&snapshot.accepted)
            || !valid_quest_ids(&snapshot.completed)
            || snapshot
                .prior_choice
                .is_some_and(|q| !BRANCH_IDS.contains(&q))
            || snapshot
                .question_3868
                .answer
                .is_some_and(|a| branch(3868, a).is_none())
            || snapshot
                .question_3869
                .answer
                .is_some_and(|a| branch(3869, a).is_none())
        {
            return Err(NativeFactionError::InvalidState);
        }
        Ok(Self(snapshot))
    }

    pub fn snapshot(&self) -> &NativeFactionSnapshot {
        &self.0
    }

    pub fn projection(
        &self,
        level: u8,
        location: NativeFactionLocation,
    ) -> FactionQuestionState<'_> {
        FactionQuestionState {
            job: self.0.job,
            level,
            current_player: location.current_player,
            in_town: location.in_town,
            town: location.town,
            area: location.area,
            active: &self.0.accepted,
            completed: &self.0.completed,
            prior_choice: self.0.prior_choice,
            question_3868: self.0.question_3868,
            question_3869: self.0.question_3869,
        }
    }

    /// Pure original transition over actual stored evidence. Level/location
    /// must come from the current role/session; never infer them from C33.
    pub fn plan(
        &self,
        level: u8,
        location: NativeFactionLocation,
        request: QuestionRequest,
    ) -> Result<NativeFactionTransition, FactionQuestionError> {
        match plan_answer(self.projection(level, location), request)? {
            AnswerProposal::Replay => Ok(NativeFactionTransition::Replay),
            AnswerProposal::Record { question, answer } => {
                let mut next = self.clone();
                let target = match question {
                    3868 => &mut next.0.question_3868,
                    3869 => &mut next.0.question_3869,
                    _ => return Err(FactionQuestionError::InvalidChoice),
                };
                *target = AnswerState {
                    answer: Some(answer),
                    ready: true,
                };
                Ok(NativeFactionTransition::Record(next))
            }
        }
    }
}

impl Character {
    pub fn native_faction(&self) -> Option<&NativeFactionState> {
        self.native_faction.as_ref()
    }

    /// Explicit trusted initialization/restoration only. No inferred state
    /// for old roles and no replacing existing evidence in Stage A.
    pub fn initialize_native_faction(
        &mut self,
        state: NativeFactionState,
    ) -> Result<(), NativeFactionError> {
        if self.native_faction.is_some() {
            return Err(NativeFactionError::AlreadyInitialized);
        }
        let snapshot = state.snapshot();
        if snapshot.owner != self.owner() || snapshot.character != self.id() {
            return Err(NativeFactionError::WrongCharacter);
        }
        self.native_faction = Some(state);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFactionAnswerEffect {
    Recorded,
    Replay,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFactionAnswerError {
    MissingState,
    WrongCharacter,
    Question(FactionQuestionError),
}

impl Character {
    /// Only the specialized repository answer CAS may persist this change.
    /// Ordinary CharacterRepository::save still rejects any existing native
    /// faction state difference. Uses actual saved role level/job/history.
    pub fn apply_native_faction_answer(
        &mut self,
        location: NativeFactionLocation,
        request: QuestionRequest,
    ) -> Result<NativeFactionAnswerEffect, NativeFactionAnswerError> {
        let state = self
            .native_faction
            .as_ref()
            .ok_or(NativeFactionAnswerError::MissingState)?;
        if state.snapshot().owner != self.owner() || state.snapshot().character != self.id() {
            return Err(NativeFactionAnswerError::WrongCharacter);
        }
        match state
            .plan(self.level(), location, request)
            .map_err(NativeFactionAnswerError::Question)?
        {
            NativeFactionTransition::Replay => Ok(NativeFactionAnswerEffect::Replay),
            NativeFactionTransition::Record(next) => {
                self.native_faction = Some(next);
                Ok(NativeFactionAnswerEffect::Recorded)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFactionAbandonError {
    MissingState,
    WrongCharacter,
    UnsupportedQuest,
    Ineligible,
}

impl NativeFactionState {
    /// C# AbandonRegularQuest checks raw accepted and not completed for
    /// these two question quests. Do not add answer/level/location/job gates.
    /// Preserve unrelated tasks, both completed histories and prior choice.
    pub fn plan_abandon(&self, quest: u16) -> Result<Self, NativeFactionAbandonError> {
        if !matches!(quest, 3868 | 3869) {
            return Err(NativeFactionAbandonError::UnsupportedQuest);
        }
        if !self.0.accepted.contains(&quest) || self.0.completed.contains(&quest) {
            return Err(NativeFactionAbandonError::Ineligible);
        }
        let mut next = self.clone();
        next.0.accepted.retain(|&id| id != quest);
        let target = if quest == 3868 {
            &mut next.0.question_3868
        } else {
            &mut next.0.question_3869
        };
        *target = AnswerState::default();
        Ok(next)
    }
}

impl Character {
    /// Detached role mutation; only a specialized verified C32 transaction
    /// may persist it. The generic save guard remains unchanged.
    pub fn apply_native_faction_abandon(
        &mut self,
        quest: u16,
    ) -> Result<(), NativeFactionAbandonError> {
        let state = self
            .native_faction
            .as_ref()
            .ok_or(NativeFactionAbandonError::MissingState)?;
        if state.snapshot().owner != self.owner() || state.snapshot().character != self.id() {
            return Err(NativeFactionAbandonError::WrongCharacter);
        }
        let next = state.plan_abandon(quest)?;
        self.native_faction = Some(next);
        Ok(())
    }
}
