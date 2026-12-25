//! Source-scoped boundaries for 3145 terminal readiness, C46 settlement,
//! and separate C34 quest hand-in. All results are dry-run eligibility only.
use crate::{
    AccountId, CharacterId,
    native_early_story3145::{QUEST, TARGET_MAP},
    native_early_story3145_run::{EarlyStoryRunObservation, RoomVisit},
};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RoleVersion {
    pub owner: AccountId,
    pub character: CharacterId,
    pub revision: u64,
}

/// Current authoritative native ledger projection, not a client assertion.
/// No caller may infer an accepted or ready quest from an observed boss.
#[derive(Clone, Copy, Debug)]
pub struct QuestLedger<'a> {
    pub role: RoleVersion,
    pub current_player_confirmed: bool,
    pub original_character_eligible: bool,
    pub accepted: &'a [u32],
    pub completed: &'a [u32],
    pub ready: bool,
    pub remaining: u32,
}

/// Actual original session facts provided by the current run owner.
/// Entry timestamps/receipt are internal identities, not packet fields.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TerminalObservation {
    pub visit: RoomVisit,
    pub role: RoleVersion,
    pub original_end_confirmed: bool,
    pub settlement_started: bool,
    pub settlement_published: bool,
    pub entered: NonZeroU64,
    pub last_story_clear_entry: Option<NonZeroU64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TerminalError {
    WrongRole,
    WrongVisit,
    Ineligible,
    InvalidFlags,
    NotTerminal,
    NotAccepted,
    AlreadyCompleted,
    NotReady,
    NotStarted,
    AlreadyStarted,
    AlreadyPublished,
    AlreadyCommitted,
    HandInChecksMissing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadyCandidate {
    MaySetReady,
    AlreadyReady,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettlementCandidate {
    MayStartNotice,
    MayPlanC46 { entry: NonZeroU64 },
}

fn current_role(ledger: QuestLedger<'_>, expected: RoleVersion) -> Result<(), TerminalError> {
    if ledger.role != expected {
        return Err(TerminalError::WrongRole);
    }
    if !ledger.current_player_confirmed || !ledger.original_character_eligible {
        return Err(TerminalError::Ineligible);
    }
    Ok(())
}

fn terminal(
    run: &EarlyStoryRunObservation,
    ledger: QuestLedger<'_>,
    observed: TerminalObservation,
) -> Result<(), TerminalError> {
    current_role(ledger, observed.role)?;
    if observed.visit != run.visit() {
        return Err(TerminalError::WrongVisit);
    }
    if observed.role.owner != observed.visit.entry.account
        || observed.role.character != observed.visit.entry.character
    {
        return Err(TerminalError::WrongRole);
    }
    if observed.settlement_published && !observed.settlement_started {
        return Err(TerminalError::InvalidFlags);
    }
    if !observed.original_end_confirmed
        || observed.visit.map != TARGET_MAP
        || !run.loaded()
        || !run.current_enemy_set_observed()
    {
        return Err(TerminalError::NotTerminal);
    }
    Ok(())
}

fn active_3145(ledger: QuestLedger<'_>) -> Result<(), TerminalError> {
    if ledger.completed.contains(&u32::from(QUEST)) {
        return Err(TerminalError::AlreadyCompleted);
    }
    if !ledger.accepted.contains(&u32::from(QUEST)) {
        return Err(TerminalError::NotAccepted);
    }
    let expected_remaining = if ledger.ready { 0 } else { 1 };
    if ledger.remaining != expected_remaining {
        return Err(TerminalError::InvalidFlags);
    }
    Ok(())
}

/// Original RecordStoryRoomAsync ready step precedes starting settlement.
/// The actual owner must save the raw ready flag separately.
pub fn plan_ready(
    run: &EarlyStoryRunObservation,
    ledger: QuestLedger<'_>,
    observed: TerminalObservation,
) -> Result<ReadyCandidate, TerminalError> {
    terminal(run, ledger, observed)?;
    active_3145(ledger)?;
    if observed.settlement_started {
        return Err(TerminalError::AlreadyStarted);
    }
    if ledger.ready {
        Ok(ReadyCandidate::AlreadyReady)
    } else {
        Ok(ReadyCandidate::MaySetReady)
    }
}

/// Original ordinary N31 opening depends on terminal clear, not the
/// tutorial Op31Sent bit or a successful quest-ready save. No N31 is emitted.
pub fn plan_notice(
    run: &EarlyStoryRunObservation,
    ledger: QuestLedger<'_>,
    observed: TerminalObservation,
) -> Result<SettlementCandidate, TerminalError> {
    terminal(run, ledger, observed)?;
    if observed.settlement_started {
        return Err(TerminalError::AlreadyStarted);
    }
    Ok(SettlementCandidate::MayStartNotice)
}

/// Original C46 settlement has a distinct entry receipt. A prior receipt
/// or published flag is not permission to award or resend a result.
pub fn plan_c46(
    run: &EarlyStoryRunObservation,
    ledger: QuestLedger<'_>,
    observed: TerminalObservation,
) -> Result<SettlementCandidate, TerminalError> {
    terminal(run, ledger, observed)?;
    if !observed.settlement_started {
        return Err(TerminalError::NotStarted);
    }
    if observed.settlement_published {
        return Err(TerminalError::AlreadyPublished);
    }
    if observed.last_story_clear_entry == Some(observed.entered) {
        return Err(TerminalError::AlreadyCommitted);
    }
    Ok(SettlementCandidate::MayPlanC46 {
        entry: observed.entered,
    })
}

/// C34 owns a different quest transaction. This does not require a C46
/// receipt or live run; the original quest readiness persists across exit.
/// No reward, capacity mutation, gold/EXP calculation, or ACK is performed.
pub fn plan_hand_in(
    ledger: QuestLedger<'_>,
    expected: RoleVersion,
    original_hand_in_checks_confirmed: bool,
) -> Result<(), TerminalError> {
    current_role(ledger, expected)?;
    active_3145(ledger)?;
    if !ledger.ready {
        return Err(TerminalError::NotReady);
    }
    if !original_hand_in_checks_confirmed {
        return Err(TerminalError::HandInChecksMissing);
    }
    Ok(())
}
