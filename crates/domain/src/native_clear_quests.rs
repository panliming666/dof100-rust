//! Pure original dungeon-clear task progress. A proposal is not a settlement,
//! persisted quest counter, completion, reward or client response.

use crate::{
    AccountId, CharacterId, FatigueDay,
    native_quest_steps::{ChildEligibility, child_eligibility},
};
use std::{collections::BTreeSet, num::NonZeroU64};

mod catalog;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClearDefinition {
    pub quest: u16,
    pub dungeons: &'static [(u32, i32)],
    pub count: u16,
    /// Original metadata only. No probability generator or assumed hit.
    pub percent: u8,
    pub once_per_day: bool,
    pub raid: u8,
    pub min_chaos: i32,
}

impl ClearDefinition {
    pub fn applies_to(self, dungeon: u32, difficulty: i32) -> bool {
        self.dungeons
            .iter()
            .any(|&(id, min)| id == dungeon && difficulty >= min)
    }

    pub fn remaining(self, saved_count: i32) -> u16 {
        self.count - saved_count.clamp(0, i32::from(self.count)) as u16
    }
}

pub fn definitions() -> &'static [ClearDefinition] {
    catalog::DEFINITIONS
}

pub fn definition(quest: u16) -> Option<ClearDefinition> {
    definitions().iter().find(|d| d.quest == quest).copied()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaidFinality {
    NotVerifiedFinal,
    SiroccoCompleted,
    OzmaCompleted { chaos: i32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClearSettlement {
    pub owner: AccountId,
    pub character: CharacterId,
    pub run: NonZeroU64,
    pub dungeon: u32,
    pub difficulty: i32,
    /// True only for an actually verified legitimate final settlement.
    pub settled: bool,
    /// Must come from the original same-run phase/clear evaluator.
    pub raid: RaidFinality,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DailyHistory {
    Never,
    Recorded(FatigueDay),
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    NotProvided,
    VerifiedHit,
    VerifiedMiss,
}

/// Trusted per-quest evidence from the same original role snapshot. The
/// synthetic QuestJournal does not provide a native clear counter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClearProgress {
    pub quest: u16,
    pub saved_count: i32,
    pub character_eligible: bool,
    pub parent_order_valid: bool,
    /// Native prerequisite check. For quest 8743 the exact key is 8736.
    pub requirement_quest: u16,
    pub requirements_met: bool,
    pub daily: DailyHistory,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClearSnapshot<'a> {
    pub owner: AccountId,
    pub character: CharacterId,
    pub active: &'a [u16],
    pub completed: &'a [u16],
    /// Exact original record of already counted settlements. A missing
    /// persisted receipt source cannot be represented as trusted empty.
    pub counted_runs: &'a [NonZeroU64],
    pub progress: &'a [ClearProgress],
    pub today: FatigueDay,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClearCredit {
    pub quest: u16,
    pub run: NonZeroU64,
    pub count: u16,
    pub remaining: u16,
    pub day: Option<FatigueDay>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClearError {
    UnsupportedQuest,
    UnverifiedSettlement,
    WrongCharacter,
    RepeatedRun,
    Ineligible,
    WrongDungeon,
    MissingProgress,
    AmbiguousProgress,
    InvalidRaidResult,
    UnknownDailyHistory,
    UnknownOutcome,
}

/// No change means no count is due (already full, daily limit, verified miss).
/// A new credit must later be committed atomically with the event receipt.
pub fn plan_clear(
    snapshot: ClearSnapshot<'_>,
    settlement: ClearSettlement,
    quest: u16,
) -> Result<Option<ClearCredit>, ClearError> {
    let def = definition(quest).ok_or(ClearError::UnsupportedQuest)?;
    if snapshot.owner != settlement.owner || snapshot.character != settlement.character {
        return Err(ClearError::WrongCharacter);
    }
    if !settlement.settled || settlement.dungeon == 0 || settlement.difficulty < 0 {
        return Err(ClearError::UnverifiedSettlement);
    }
    if snapshot.counted_runs.contains(&settlement.run) {
        return Err(ClearError::RepeatedRun);
    }
    if !snapshot.active.contains(&quest) || snapshot.completed.contains(&quest) {
        return Err(ClearError::Ineligible);
    }
    if !def.applies_to(settlement.dungeon, settlement.difficulty) {
        return Err(ClearError::WrongDungeon);
    }
    let mut matching = snapshot.progress.iter().filter(|p| p.quest == quest);
    let progress = matching.next().ok_or(ClearError::MissingProgress)?;
    if matching.next().is_some() {
        return Err(ClearError::AmbiguousProgress);
    }
    if !progress.character_eligible
        || !progress.parent_order_valid
        || !matches!(
            child_eligibility(quest, snapshot.active, snapshot.completed),
            ChildEligibility::Eligible | ChildEligibility::Unmanaged
        )
    {
        return Err(ClearError::Ineligible);
    }
    if def.raid != 0 {
        let req = if quest == 8743 { 8736 } else { quest };
        if progress.requirement_quest != req || !progress.requirements_met {
            return Err(ClearError::Ineligible);
        }
        let valid = match settlement.raid {
            RaidFinality::SiroccoCompleted => def.raid == 6 && def.min_chaos <= 0,
            RaidFinality::OzmaCompleted { chaos } => def.raid == 7 && chaos >= def.min_chaos,
            RaidFinality::NotVerifiedFinal => false,
        };
        if !valid {
            return Err(ClearError::InvalidRaidResult);
        }
    }
    let remaining = def.remaining(progress.saved_count);
    if remaining == 0 {
        return Ok(None);
    }
    let day = if def.once_per_day {
        match progress.daily {
            DailyHistory::Unknown => return Err(ClearError::UnknownDailyHistory),
            DailyHistory::Recorded(last) if last >= snapshot.today => return Ok(None),
            _ => Some(snapshot.today),
        }
    } else {
        None
    };
    if def.percent != 0 {
        match progress.outcome {
            Outcome::NotProvided => return Err(ClearError::UnknownOutcome),
            Outcome::VerifiedMiss => return Ok(None),
            Outcome::VerifiedHit => {}
        }
    }
    Ok(Some(ClearCredit {
        quest,
        run: settlement.run,
        count: def.count - remaining + 1,
        remaining: remaining - 1,
        day,
    }))
}

/// Preserve original active order and distinct IDs; unrelated native hunt,
/// collection and unknown tasks are not classified as dungeon clears.
pub fn plan_active_clears(
    snapshot: ClearSnapshot<'_>,
    settlement: ClearSettlement,
) -> Vec<(u16, Result<Option<ClearCredit>, ClearError>)> {
    let mut seen = BTreeSet::new();
    snapshot
        .active
        .iter()
        .copied()
        .filter(|quest| seen.insert(*quest) && definition(*quest).is_some())
        .map(|quest| (quest, plan_clear(snapshot, settlement, quest)))
        .collect()
}
