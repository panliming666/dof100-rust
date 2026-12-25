//! Closed 3763 child-step resume candidate. The shared material and role
//! proposals must be committed together by a future real native owner.
//! No success reply, player creation, durable write or parent reward.
use crate::{
    native_quest_steps::{missing_child_entries, parent_ready},
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialError, SharedMaterialRow,
    },
    native_shared_npc_materials::{self as npc, NpcLedgerObservation, NpcMaterialError},
};
use std::collections::BTreeSet;

pub const PARENT: u16 = 3729;
pub const CHILD: u16 = 3763;
pub const FIRST_CHILD: u16 = 3762;
pub const PARENT_PREVIOUS: u16 = 3710;
pub const CHILD_GOLD: u32 = 6768;

#[derive(Clone, Copy, Debug)]
pub struct ParentResumeObservation<'a> {
    pub ledger: NpcLedgerObservation<'a>,
    pub complete_raw_ledger: bool,
    pub town_phase: bool,
    /// Actual parent eligibility and RequirementsMet, not merely the NPC
    /// meeting guard. This applies to explicit original parent resume.
    pub parent_requirements_confirmed: bool,
    /// Actual canonical authoritative account/role view has no conflicting
    /// fixed-slot lock, attribute or physical legacy row metadata.
    pub canonical_material_authority_confirmed: bool,
    pub role_gold: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResumeError {
    WrongScope,
    Ineligible,
    InvalidLedger,
    UnknownMaterialAuthority,
    Locked,
    Overflow,
    Native(NpcMaterialError),
    Shared(SharedMaterialError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChildCandidate {
    actor: SharedMaterialActorScope,
    before_pool: SharedMaterialBalances,
    after_pool: SharedMaterialBalances,
    role_gold_before: u32,
    role_gold_after: u32,
    accepted: Vec<u16>,
    completed: Vec<u16>,
}

impl ChildCandidate {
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
        self.role_gold_before
    }
    pub fn role_gold_after(&self) -> u32 {
        self.role_gold_after
    }
    pub fn accepted_candidate(&self) -> &[u16] {
        &self.accepted
    }
    pub fn completed_candidate(&self) -> &[u16] {
        &self.completed
    }
    /// Applies only IF the actual child transaction is committed.
    pub fn clear_child_dialogue_on_commit(&self) -> u16 {
        CHILD
    }
    /// Both actual children would be complete after that transaction.
    /// Parent remains active, with its own independent reward/commit.
    pub fn parent_ready_after_commit(&self) -> bool {
        parent_ready(PARENT, &self.completed, &self.completed) == Some(true)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResumeCandidate {
    NoPendingEventChild { parent_ready: bool },
    ObjectiveIncomplete { remaining: u32 },
    Child(Box<ChildCandidate>),
}

fn valid_list(ids: &[u16]) -> bool {
    !ids.contains(&0) && ids.iter().copied().collect::<BTreeSet<_>>().len() == ids.len()
}

/// Original explicit parent revisit may resume only the current event
/// child. 3763 is the final child, so no later step is invented here.
/// The returned candidate is not a debit or saved dialogue.
pub fn plan_resume(
    balances: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    observation: ParentResumeObservation<'_>,
) -> Result<ResumeCandidate, ResumeError> {
    use ResumeError as E;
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
    if !observation.town_phase
        || !ledger.current_owner_and_original_eligible
        || !observation.parent_requirements_confirmed
        || !(1..=100).contains(&ledger.level)
        || !ledger.raw_accepted.contains(&PARENT)
        || ledger.raw_completed.contains(&PARENT)
        || !ledger.raw_completed.contains(&PARENT_PREVIOUS)
    {
        return Err(E::Ineligible);
    }
    if !observation.canonical_material_authority_confirmed || !ledger.lock_evidence_complete {
        return Err(E::UnknownMaterialAuthority);
    }
    // Migrated shared authority has no legal fixed-slot metadata; the
    // read-only objective preview alone is not permission to debit.
    if !ledger.locked.is_empty() {
        return Err(E::Locked);
    }
    if ledger.raw_completed.contains(&CHILD) && !ledger.raw_completed.contains(&FIRST_CHILD) {
        return Err(E::InvalidLedger);
    }
    if !ledger.raw_completed.contains(&FIRST_CHILD) || ledger.raw_completed.contains(&CHILD) {
        return Ok(ResumeCandidate::NoPendingEventChild {
            parent_ready: parent_ready(PARENT, ledger.raw_completed, ledger.raw_completed)
                == Some(true),
        });
    }
    if !ledger.raw_accepted.contains(&CHILD) {
        return Err(E::InvalidLedger);
    }
    let report = npc::inspect(balances, expected, ledger, CHILD).map_err(E::Native)?;
    if !report.objective_ready {
        return Ok(ResumeCandidate::ObjectiveIncomplete {
            remaining: report.remaining,
        });
    }
    let role_gold_after = observation
        .role_gold
        .checked_add(CHILD_GOLD)
        .filter(|&gold| gold <= i32::MAX as u32)
        .ok_or(E::Overflow)?;
    // Only the source-known four debits, each once, on a private complete
    // candidate. No ambient account credit or generic debit API.
    let mut rows: [SharedMaterialRow; 12] = balances.rows();
    for &(kind, count) in report.definition.requirements {
        let row = rows
            .iter_mut()
            .find(|r| r.item == kind.item())
            .ok_or(E::InvalidLedger)?;
        row.quantity = row
            .quantity
            .checked_sub(u64::from(count))
            .ok_or(E::InvalidLedger)?;
    }
    let mut scope = balances.scope();
    scope.revision = scope.revision.checked_add(1).ok_or(E::Overflow)?;
    let after_pool = SharedMaterialBalances::restore_complete(scope, &rows).map_err(E::Shared)?;
    let mut accepted: Vec<u16> = ledger
        .raw_accepted
        .iter()
        .copied()
        .filter(|&id| id != CHILD)
        .collect();
    let mut completed = ledger.raw_completed.to_vec();
    completed.push(CHILD);
    let extra = missing_child_entries(&accepted, &completed);
    accepted.extend(extra);
    let candidate = ChildCandidate {
        actor: expected,
        before_pool: balances.clone(),
        after_pool,
        role_gold_before: observation.role_gold,
        role_gold_after,
        accepted,
        completed,
    };
    Ok(ResumeCandidate::Child(Box::new(candidate)))
}
