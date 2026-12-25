//! A bounded all-ordinary-hunt snapshot and one-event dry-run proposal.
//! The external owner must attest completeness, eligibility and event authority.
//! Neither an accepted snapshot nor a proposal is a durable combat receipt.

use crate::{
    AccountId, CharacterId,
    native_hunts::{
        HuntCreditSource, HuntEligibility, NativeHuntError, VerifiedHuntCredit, definition,
        plan_credit, project_quest,
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HuntSnapshotVersion {
    pub owner: AccountId,
    pub character: CharacterId,
    pub revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HuntSnapshotRow {
    pub quest: u16,
    pub counts: Vec<i32>,
    pub eligibility: HuntEligibility,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HuntBatchError {
    Incomplete,
    DuplicateQuest,
    MismatchedActiveSet,
    Ineligible,
    StaleVersion,
    InvalidEvent,
    Native(NativeHuntError),
}

impl From<NativeHuntError> for HuntBatchError {
    fn from(error: NativeHuntError) -> Self {
        Self::Native(error)
    }
}

/// Pure immutable copy of an externally verified, complete active-list snapshot.
/// This deliberately supports only ordinary known hunts whose raw/effective
/// active sets agree. Mixed, filtered, deferred-source or incomplete lists
/// must wait for the actual quest subsystem, not publish a partial N561.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedHuntSnapshot {
    version: HuntSnapshotVersion,
    rows: Vec<HuntSnapshotRow>,
}

impl TrustedHuntSnapshot {
    pub fn new(
        version: HuntSnapshotVersion,
        complete: bool,
        accepted: &[u16],
        effective_accepted: &[u16],
        mut rows: Vec<HuntSnapshotRow>,
    ) -> Result<Self, HuntBatchError> {
        if !complete {
            return Err(HuntBatchError::Incomplete);
        }
        let mut raw = accepted.to_vec();
        let mut effective = effective_accepted.to_vec();
        raw.sort_unstable();
        effective.sort_unstable();
        rows.sort_unstable_by_key(|row| row.quest);
        if raw.windows(2).any(|pair| pair[0] == pair[1])
            || effective.windows(2).any(|pair| pair[0] == pair[1])
            || rows.windows(2).any(|pair| pair[0].quest == pair[1].quest)
        {
            return Err(HuntBatchError::DuplicateQuest);
        }
        if raw != effective
            || rows.len() != raw.len()
            || rows.iter().zip(&raw).any(|(row, id)| row.quest != *id)
        {
            return Err(HuntBatchError::MismatchedActiveSet);
        }
        for row in &rows {
            let entry = definition(row.quest).ok_or(NativeHuntError::UnknownQuest)?;
            if entry.source != HuntCreditSource::Ordinary {
                return Err(NativeHuntError::DeferredCreditSource.into());
            }
            project_quest(row.quest, &row.counts)?;
            let eligibility = row.eligibility;
            if !eligibility.accepted
                || eligibility.completed
                || !eligibility.step_eligible
                || !eligibility.character_eligible
            {
                return Err(HuntBatchError::Ineligible);
            }
        }
        Ok(Self { version, rows })
    }

    pub fn version(&self) -> HuntSnapshotVersion {
        self.version
    }

    pub fn rows(&self) -> &[HuntSnapshotRow] {
        &self.rows
    }

    pub fn check_version(&self, expected: HuntSnapshotVersion) -> Result<(), HuntBatchError> {
        if expected != self.version {
            return Err(HuntBatchError::StaleVersion);
        }
        Ok(())
    }
}

/// A dry-run batch. Its version is the input version, not a newly saved
/// revision. Candidate rows cannot be supplied directly to the projection API.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeHuntBatchPlan {
    base: HuntSnapshotVersion,
    candidate: Vec<HuntSnapshotRow>,
    changed: Vec<u16>,
}

impl NativeHuntBatchPlan {
    pub fn base_version(&self) -> HuntSnapshotVersion {
        self.base
    }

    pub fn candidate_rows(&self) -> &[HuntSnapshotRow] {
        &self.candidate
    }

    pub fn changed_quests(&self) -> &[u16] {
        &self.changed
    }
}

/// Plan all matching known ordinary hunts for the same externally verified
/// event. No calls mutate the source. The caller must save all changes and
/// consume the unique actor event in its future actual transaction. This
/// function deliberately does not create or claim to consume that receipt.
pub fn plan_hunt_batch(
    snapshot: &TrustedHuntSnapshot,
    expected: HuntSnapshotVersion,
    credit: VerifiedHuntCredit,
) -> Result<Option<NativeHuntBatchPlan>, HuntBatchError> {
    snapshot.check_version(expected)?;
    if !(0..=4).contains(&credit.difficulty) || credit.dungeon == 0 || credit.monster == 0 {
        return Err(HuntBatchError::InvalidEvent);
    }
    if !credit.unconsumed {
        return Ok(None);
    }
    let mut candidate = snapshot.rows.clone();
    let mut changed = Vec::new();
    for row in &mut candidate {
        if let Some(next) = plan_credit(row.quest, &row.counts, row.eligibility, credit)? {
            row.counts = next;
            changed.push(row.quest);
        }
    }
    Ok((!changed.is_empty()).then_some(NativeHuntBatchPlan {
        base: snapshot.version,
        candidate,
        changed,
    }))
}
