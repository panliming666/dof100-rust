//! Source-scoped regular C34 3622 hand-in candidate. Only the exact
//! ordinary, unmodified, no-level-up reward context is covered.
//! This creates no actual receipt, role update, debit, battle-pass fact or ACK.
use crate::{
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp},
    native_quest_steps::missing_child_entries,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialError, SharedMaterialKind,
    },
    native_shared_npc_materials::{self as npc, NpcLedgerObservation, NpcMaterialError},
};
use std::collections::BTreeSet;

pub const QUEST: u16 = 3622;
pub const SUCCESSOR: u16 = 3623;
pub const GOLD_REWARD: u32 = 6048;
pub const BASE_ORDINARY_EXP: u64 = 505958 * 4;
pub const MATERIAL_COST: u32 = 500;
/// Exact C34 hand-in fact requested by the original CommitWithPassFact.
/// The actual account owner must settle this separately within the same
/// native transaction; this constant is not a registered fact or receipt.
pub const HAND_IN_PASS_FACT_TYPE: u8 = 13;
pub const HAND_IN_PASS_FACT_COUNT: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct HandInObservation<'a> {
    pub ledger: NpcLedgerObservation<'a>,
    pub complete_raw_ledger: bool,
    pub town_phase: bool,
    pub original_hand_in_confirmed: bool,
    pub canonical_material_authority_confirmed: bool,
    /// Both observations must be known inactive at the actual owner clock.
    pub quest_drug_active: Option<bool>,
    pub growth_contract_active: Option<bool>,
    pub progression: OriginalLevelXp,
    pub role_gold: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HandInError {
    WrongScope,
    InvalidLedger,
    Ineligible,
    UnsupportedRewardContext,
    UnknownMaterialAuthority,
    Locked,
    Overflow,
    LevelTransitionDeferred,
    Native(NpcMaterialError),
    Shared(SharedMaterialError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HandInCandidate {
    actor: SharedMaterialActorScope,
    before_pool: SharedMaterialBalances,
    after_pool: SharedMaterialBalances,
    gold_before: u32,
    gold_after: u32,
    progression: LevelProgressionPlan,
    accepted: Vec<u16>,
    completed: Vec<u16>,
}

impl HandInCandidate {
    pub fn actor(&self) -> SharedMaterialActorScope {
        self.actor
    }
    pub fn before_pool(&self) -> &SharedMaterialBalances {
        &self.before_pool
    }
    pub fn after_pool(&self) -> &SharedMaterialBalances {
        &self.after_pool
    }
    pub fn role_gold_before(&self) -> u32 {
        self.gold_before
    }
    pub fn role_gold_after(&self) -> u32 {
        self.gold_after
    }
    pub fn progression(&self) -> LevelProgressionPlan {
        self.progression
    }
    pub fn accepted_candidate(&self) -> &[u16] {
        &self.accepted
    }
    pub fn completed_candidate(&self) -> &[u16] {
        &self.completed
    }
    pub fn clear_dialogue_on_commit(&self) -> u16 {
        QUEST
    }
    pub fn pending_hand_in_pass_fact(&self) -> (u8, u32) {
        (HAND_IN_PASS_FACT_TYPE, HAND_IN_PASS_FACT_COUNT)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HandInProposal {
    AlreadyCompleted,
    ObjectiveIncomplete { remaining: u32 },
    Candidate(Box<HandInCandidate>),
}

fn valid_list(ids: &[u16]) -> bool {
    !ids.contains(&0) && ids.iter().copied().collect::<BTreeSet<_>>().len() == ids.len()
}

/// Actual C34 on an already recorded NPC quest is lawful in Town after
/// the original owner approves it; the meeting's destination and 3616
/// gate are not reapplied as a fresh C33. This is not a request handler.
pub fn plan(
    balances: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    observation: HandInObservation<'_>,
) -> Result<HandInProposal, HandInError> {
    use HandInError as E;
    let ledger = observation.ledger;
    if balances.scope() != expected.account || ledger.actor != expected {
        return Err(E::WrongScope);
    }
    if !observation.complete_raw_ledger
        || !valid_list(ledger.raw_accepted)
        || !valid_list(ledger.raw_completed)
        || ledger
            .raw_accepted
            .iter()
            .any(|id| ledger.raw_completed.contains(id))
    {
        return Err(E::InvalidLedger);
    }
    if !ledger.current_owner_and_original_eligible || !observation.town_phase {
        return Err(E::Ineligible);
    }
    if ledger.raw_completed.contains(&QUEST) {
        return Ok(HandInProposal::AlreadyCompleted);
    }
    if !observation.original_hand_in_confirmed || !ledger.raw_accepted.contains(&QUEST) {
        return Err(E::Ineligible);
    }
    // Narrow source-normal reward context, not a claim that the original
    // server rejects all other already accepted or boosted roles.
    if !(75..100).contains(&ledger.level)
        || observation.progression.level() != ledger.level
        || observation.quest_drug_active != Some(false)
        || observation.growth_contract_active != Some(false)
    {
        return Err(E::UnsupportedRewardContext);
    }
    if !observation.canonical_material_authority_confirmed || !ledger.lock_evidence_complete {
        return Err(E::UnknownMaterialAuthority);
    }
    if !ledger.locked.is_empty() {
        return Err(E::Locked);
    }
    let report = npc::inspect(balances, expected, ledger, QUEST).map_err(E::Native)?;
    if !report.objective_ready {
        return Ok(HandInProposal::ObjectiveIncomplete {
            remaining: report.remaining,
        });
    }
    let progression = observation
        .progression
        .plan_verified_amount(BASE_ORDINARY_EXP);
    // 3623 is the only direct successor and its minimum is 75. In this
    // branch it cannot raise the level floor. Any actual level transition
    // still belongs to the full skill/account progression owner.
    if progression.after.level() != progression.before.level() {
        return Err(E::LevelTransitionDeferred);
    }
    let gold_after = observation
        .role_gold
        .checked_add(GOLD_REWARD)
        .filter(|&gold| gold <= i32::MAX as u32)
        .ok_or(E::Overflow)?;
    let mut rows = balances.rows();
    let row = rows
        .iter_mut()
        .find(|r| r.item == SharedMaterialKind::ColorlessCube.item())
        .ok_or(E::InvalidLedger)?;
    row.quantity = row
        .quantity
        .checked_sub(u64::from(MATERIAL_COST))
        .ok_or(E::InvalidLedger)?;
    let mut scope = balances.scope();
    scope.revision = scope.revision.checked_add(1).ok_or(E::Overflow)?;
    let after_pool = SharedMaterialBalances::restore_complete(scope, &rows).map_err(E::Shared)?;
    let mut accepted: Vec<u16> = ledger
        .raw_accepted
        .iter()
        .copied()
        .filter(|&id| id != QUEST)
        .collect();
    let mut completed = ledger.raw_completed.to_vec();
    completed.push(QUEST);
    let extras = missing_child_entries(&accepted, &completed);
    accepted.extend(extras);
    Ok(HandInProposal::Candidate(Box::new(HandInCandidate {
        actor: expected,
        before_pool: balances.clone(),
        after_pool,
        gold_before: observation.role_gold,
        gold_after,
        progression,
        accepted,
        completed,
    })))
}
