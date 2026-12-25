//! Closed battle-pass fact witness for the source-known shared-material
//! quest transactions. Reuse the original pass planner; no role, account,
//! quest, battle-pass or receipt persistence is implemented here.
use super::{BattlePass, BattlePassContext, BattlePassError};
use crate::native_shared_materials::SharedMaterialActorScope;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestTransactionKind {
    Explicit3622HandIn,
    Explicit3729ParentHandIn,
    Event3763Child,
}

impl QuestTransactionKind {
    pub fn fact_count(self) -> u32 {
        match self {
            Self::Explicit3622HandIn | Self::Explicit3729ParentHandIn => 1,
            Self::Event3763Child => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuestTransactionWitness {
    pub actor: SharedMaterialActorScope,
    pub kind: QuestTransactionKind,
    /// Future authoritative native quest owner has validated this exact
    /// original transaction candidate. Not a client command or success flag.
    pub original_candidate_verified: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum PassSnapshot<'a> {
    /// Only an authoritative absence observation may initialize a pass.
    KnownAbsent,
    Existing {
        revision: i64,
        pass: &'a BattlePass,
    },
    Unobserved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PassPlanError {
    WrongAccount,
    WrongScope,
    StalePass,
    UnverifiedQuest,
    UnknownPass,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoPassChange {
    EventChild,
    ActivityClosed,
    InvalidPeriodOrState,
    Unchanged,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestPassCandidate {
    actor: SharedMaterialActorScope,
    kind: QuestTransactionKind,
    before_revision: Option<i64>,
    after_revision: i64,
    before: Option<BattlePass>,
    after: BattlePass,
}

impl QuestPassCandidate {
    pub fn actor(&self) -> SharedMaterialActorScope {
        self.actor
    }
    pub fn kind(&self) -> QuestTransactionKind {
        self.kind
    }
    pub fn before_revision(&self) -> Option<i64> {
        self.before_revision
    }
    pub fn after_revision(&self) -> i64 {
        self.after_revision
    }
    pub fn before(&self) -> Option<&BattlePass> {
        self.before.as_ref()
    }
    pub fn after(&self) -> &BattlePass {
        &self.after
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum QuestPassPlan {
    NoChange(NoPassChange),
    Candidate(Box<QuestPassCandidate>),
}

/// Plan the exact optional original pass-side effect. The actual quest
/// owner must compare both pass and role/account versions and commit the
/// whole quest together with this candidate. On a real quest commit failure,
/// discard the candidate; this function cannot save or restore a pass.
pub fn plan(
    expected: SharedMaterialActorScope,
    witness: QuestTransactionWitness,
    context: BattlePassContext,
    expected_pass_revision: Option<i64>,
    snapshot: PassSnapshot<'_>,
) -> Result<QuestPassPlan, PassPlanError> {
    use PassPlanError as E;
    if context.owner != expected.account.owner {
        return Err(E::WrongAccount);
    }
    if witness.actor != expected {
        return Err(E::WrongScope);
    }
    if !witness.original_candidate_verified {
        return Err(E::UnverifiedQuest);
    }
    // Original CommitWithPassFact early exits before reading or refreshing
    // pass state for event child count0 or closed Activity2520.
    if witness.kind.fact_count() == 0 {
        return Ok(QuestPassPlan::NoChange(NoPassChange::EventChild));
    }
    if !context.activity_open {
        return Ok(QuestPassPlan::NoChange(NoPassChange::ActivityClosed));
    }
    let (revision, before, mut next) = match snapshot {
        PassSnapshot::KnownAbsent => {
            if expected_pass_revision.is_some() {
                return Err(E::StalePass);
            }
            (None, None, BattlePass::new(context.owner))
        }
        PassSnapshot::Existing { revision, pass } => {
            if pass.owner() != context.owner {
                return Err(E::WrongAccount);
            }
            if expected_pass_revision != Some(revision) {
                return Err(E::StalePass);
            }
            if !(0..i64::MAX).contains(&revision) {
                return Ok(QuestPassPlan::NoChange(NoPassChange::InvalidPeriodOrState));
            }
            (Some(revision), Some(pass.clone()), pass.clone())
        }
        PassSnapshot::Unobserved => return Err(E::UnknownPass),
    };
    let original = next.clone();
    let today = match next.check_context(context) {
        Ok(today) => today,
        Err(BattlePassError::WrongAccount) => return Err(E::WrongAccount),
        Err(_) => return Ok(QuestPassPlan::NoChange(NoPassChange::InvalidPeriodOrState)),
    };
    // Exact existing original period selection + login refresh; no second
    // calendar or fact algorithm. Fact 13, count1, param=-1, closed kinds only.
    if next.refresh_inner(today).is_err() || next.apply_fact(13, 1, -1).is_err() {
        // An invalid pass side observation cannot authorize any pass change.
        // The original quest itself may still be valid and independently
        // committed; no successful quest result is implied here.
        return Ok(QuestPassPlan::NoChange(NoPassChange::InvalidPeriodOrState));
    }
    if next == original {
        return Ok(QuestPassPlan::NoChange(NoPassChange::Unchanged));
    }
    Ok(QuestPassPlan::Candidate(Box::new(QuestPassCandidate {
        actor: expected,
        kind: witness.kind,
        before_revision: revision,
        after_revision: revision.unwrap_or(0) + 1,
        before,
        after: next,
    })))
}
