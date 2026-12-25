//! Closed original post-tutorial job9 N561 projection. No role write or send.
use dof100_domain::native_posttutorial_rewards::{
    FIRST_STORY_QUEST, FIRST_TOWN_QUEST, TownRewardScope,
};
use dof100_wire::{ActiveQuest561, ActiveQuest561Row};
use std::collections::BTreeSet;

/// Observed persisted readiness, never a boss report, C33 ACK or new offer.
/// Only the current role authority may supply these descriptive facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SavedEarlyObjective {
    Story3145 { wisdom_ready: bool },
    Npc4873 { dialogue_ready: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SavedEarlyReadiness {
    pub scope: TownRewardScope,
    pub objective: SavedEarlyObjective,
}

/// Complete raw and effective native lists from one observed saved role.
/// This does not authenticate a caller or constitute a selection lease.
#[derive(Clone, Copy, Debug)]
pub struct EarlyQuestLedger<'a> {
    pub scope: TownRewardScope,
    pub complete: bool,
    pub current_player: bool,
    pub original_character_eligible: bool,
    pub tutorial_finished: bool,
    pub job: u8,
    pub growth: u8,
    pub raw_accepted: &'a [u32],
    pub effective_accepted: &'a [u32],
    pub effective_completed: &'a [u32],
    pub readiness: Option<SavedEarlyReadiness>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarlyQuest561Error {
    WrongScope,
    UnknownOrUnsupported,
    InconsistentLedger,
    MissingReadiness,
    WrongObjective,
    InvalidProjection,
}

/// The actual early chain contains one known active objective at a time.
/// If the complete effective list cannot be projected, reject the whole
/// view rather than hiding unfamiliar tasks. A known empty list is valid
/// after the separate C34 completion; no new quest is implicitly accepted.
pub fn project_early_n561(
    ledger: EarlyQuestLedger<'_>,
    expected: TownRewardScope,
) -> Result<ActiveQuest561, EarlyQuest561Error> {
    use EarlyQuest561Error as E;
    if ledger.scope != expected {
        return Err(E::WrongScope);
    }
    if !ledger.complete
        || !ledger.current_player
        || !ledger.original_character_eligible
        || !ledger.tutorial_finished
        || (ledger.job, ledger.growth) != (9, 0)
    {
        return Err(E::UnknownOrUnsupported);
    }
    if ledger.raw_accepted != ledger.effective_accepted {
        return Err(E::UnknownOrUnsupported);
    }
    let completed: BTreeSet<u32> = ledger.effective_completed.iter().copied().collect();
    if completed.len() != ledger.effective_completed.len() || completed.contains(&0) {
        return Err(E::InconsistentLedger);
    }
    let story_done = completed.contains(&FIRST_STORY_QUEST);
    let town_done = completed.contains(&FIRST_TOWN_QUEST);
    if town_done && !story_done {
        return Err(E::InconsistentLedger);
    }
    if ledger
        .readiness
        .is_some_and(|ready| ready.scope != expected)
    {
        return Err(E::WrongScope);
    }

    let rows = match ledger.effective_accepted {
        [] => {
            if ledger.readiness.is_some() {
                return Err(E::InconsistentLedger);
            }
            Vec::new()
        }
        [FIRST_STORY_QUEST] if !story_done => {
            let saved = ledger.readiness.ok_or(E::MissingReadiness)?;
            let SavedEarlyObjective::Story3145 { wisdom_ready } = saved.objective else {
                return Err(E::WrongObjective);
            };
            vec![ActiveQuest561Row {
                quest: FIRST_STORY_QUEST as u16,
                progress: u32::from(!wisdom_ready),
            }]
        }
        [FIRST_TOWN_QUEST] if story_done && !town_done => {
            let saved = ledger.readiness.ok_or(E::MissingReadiness)?;
            let SavedEarlyObjective::Npc4873 { dialogue_ready } = saved.objective else {
                return Err(E::WrongObjective);
            };
            vec![ActiveQuest561Row {
                quest: FIRST_TOWN_QUEST as u16,
                progress: u32::from(!dialogue_ready),
            }]
        }
        [FIRST_STORY_QUEST] | [FIRST_TOWN_QUEST] => return Err(E::InconsistentLedger),
        _ => return Err(E::UnknownOrUnsupported),
    };
    ActiveQuest561::new(rows).map_err(|_| E::InvalidProjection)
}
