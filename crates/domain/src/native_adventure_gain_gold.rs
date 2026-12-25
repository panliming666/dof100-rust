//! Original account challenge gold facts; no credit, storage or authority.
use crate::{AccountId, CharacterId, NativeRealmKey};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

/// Original ChallengeCatalog gain-gold entries, in source order. Each
/// rule is independent (Requires=[]), not a sequential tier.
pub const GAIN_GOLD_RULES: [(i32, i32); 3] = [(58, 1_000_000), (59, 3_000_000), (60, 5_000_000)];

/// Complete semantic contents of the original ChallengeLedger field within
/// the actual account aggregate. No default/implicit genesis; other IDs
/// and fields are carried without normalization or behavior.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedChallengeLedger {
    pub counts: BTreeMap<i32, i32>,
    pub finished: BTreeMap<i32, i32>,
    pub claimed: BTreeSet<i32>,
    pub distinct: BTreeMap<i32, BTreeSet<i32>>,
    pub daily_day: i32,
    pub daily_streak: i32,
    pub gathering_teams: BTreeMap<i32, BTreeSet<i32>>,
    pub gathering_week: i32,
    pub gathering_streak: i32,
}

/// Revision of the observed challenge field of the unique account owner.
/// This type is not a new account or independent mutable ledger authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdventureChallengeScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChallengeGoldActorScope {
    pub account: AdventureChallengeScope,
    pub role: CharacterId,
    pub role_revision: u64,
    pub selection_generation: NonZeroU64,
}

#[derive(Clone, Copy, Debug)]
pub struct CompleteChallengeObservation<'a> {
    pub scope: AdventureChallengeScope,
    pub complete: bool,
    /// Must be an independently observed existing full account field.
    /// Unknown/absent is not interpreted as the original empty genesis.
    pub ledger: Option<&'a ObservedChallengeLedger>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GoldFactSource {
    /// Source pending ordinary card receipt, frozen at the real paid entry.
    StoryCard {
        entry: NonZeroU64,
    },
    /// Source ordinary ground-loot receipt, scoped to its real entry.
    GroundPickup {
        entry: NonZeroU64,
        drop_key: u32,
    },
    /// Original regular C34 does not call CommitDungeonGold.
    ExplicitQuestHandIn,
    Unknown,
}

/// Only a descriptive observation from the real original candidate owner.
/// A future actual transaction must bind the unconsumed receipt, current
/// account/role, positive wallet credit and complete ledger under one lock.
/// A request, role mirror, pending animation or pure plan cannot prove this.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedDungeonGoldFact {
    pub scope: ChallengeGoldActorScope,
    pub source: GoldFactSource,
    pub gold: i32,
    pub original_credit_candidate_verified: bool,
    pub unconsumed_receipt_observed: bool,
    /// Trusted source server UTC seconds for a newly finished objective.
    /// Not used if no new goal is reached; no clock is synthesized here.
    pub finished_at_seconds: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GainGoldPlanError {
    WrongScope,
    UnknownLedger,
    UnverifiedReceipt,
    UnsupportedSource,
    InvalidGold,
    InvalidTargetCount,
    MissingFinishTime,
    InvalidFinishTime,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GainGoldPlan {
    scope: ChallengeGoldActorScope,
    before: ObservedChallengeLedger,
    after: ObservedChallengeLedger,
    newly_finished: Vec<i32>,
}

impl GainGoldPlan {
    pub fn scope(&self) -> ChallengeGoldActorScope {
        self.scope
    }
    pub fn before(&self) -> &ObservedChallengeLedger {
        &self.before
    }
    pub fn after(&self) -> &ObservedChallengeLedger {
        &self.after
    }
    pub fn changed(&self) -> bool {
        self.before != self.after
    }
    pub fn newly_finished(&self) -> &[i32] {
        &self.newly_finished
    }
}

/// Plan only the three original gain-gold counters of a fully observed
/// account. Replaying this pure calculation with an old snapshot is not
/// receipt replay protection. An actual credit must consume its receipt
/// together with role wallet/bag and account ledger in one real transaction.
pub fn plan_adventure_gain_gold(
    expected: ChallengeGoldActorScope,
    observation: CompleteChallengeObservation<'_>,
    fact: ObservedDungeonGoldFact,
) -> Result<GainGoldPlan, GainGoldPlanError> {
    use GainGoldPlanError as E;
    if observation.scope != expected.account || fact.scope != expected {
        return Err(E::WrongScope);
    }
    if !observation.complete {
        return Err(E::UnknownLedger);
    }
    let before = observation.ledger.ok_or(E::UnknownLedger)?;
    if !fact.original_credit_candidate_verified || !fact.unconsumed_receipt_observed {
        return Err(E::UnverifiedReceipt);
    }
    match fact.source {
        GoldFactSource::StoryCard { .. } if !(170..=23_000).contains(&fact.gold) => {
            return Err(E::InvalidGold);
        }
        GoldFactSource::StoryCard { .. } | GoldFactSource::GroundPickup { .. } => {}
        GoldFactSource::ExplicitQuestHandIn | GoldFactSource::Unknown => {
            return Err(E::UnsupportedSource);
        }
    }
    if fact.gold < 0 {
        return Err(E::InvalidGold);
    }
    let mut after = before.clone();
    let mut newly_finished = Vec::new();
    if fact.gold > 0 {
        for (id, goal) in GAIN_GOLD_RULES {
            // Original ChallengeLedger.Enabled skips every already Finished
            // rule, independent of Claimed or its historical count.
            if after.finished.contains_key(&id) {
                continue;
            }
            let old = after.counts.get(&id).copied().unwrap_or(0);
            if !(0..=goal).contains(&old) {
                // Reject corrupt target observations rather than repairing
                // or guessing missing original account history.
                return Err(E::InvalidTargetCount);
            }
            let count = (i64::from(old) + i64::from(fact.gold)).min(i64::from(goal)) as i32;
            if count != old {
                after.counts.insert(id, count);
            }
            if count == goal {
                let seconds = fact.finished_at_seconds.ok_or(E::MissingFinishTime)?;
                let time = i32::try_from(seconds).map_err(|_| E::InvalidFinishTime)?;
                if time <= 0 {
                    return Err(E::InvalidFinishTime);
                }
                after.finished.insert(id, time);
                newly_finished.push(id);
            }
        }
    }
    Ok(GainGoldPlan {
        scope: expected,
        before: before.clone(),
        after,
        newly_finished,
    })
}
