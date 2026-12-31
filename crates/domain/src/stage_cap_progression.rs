//! Product-owned CAP-STG-01--08 account progression rules.
//! Immutable business state only; no world access, grant, route, persistence, or
//! authorization. The fixed original CN100 progression remains unchanged.
use crate::content_stage::ContentStage as Stage;
use crate::{AccountId, CharacterId};
use std::collections::{BTreeMap, BTreeSet};

const RULE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrdinaryRaid {
    Anton,
    Luke,
}

/// The immutable v1 product rule; independent of original CN100 data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageChainSpec {
    next: Stage,
    version: u32,
    fame: u32,
    items: [u32; 5],
    required_rounds: usize,
    raid: OrdinaryRaid,
    tasks: [u32; 5],
}

/// Known rule data only; 95/100 rules are intentionally not configured.
pub fn stage_chain_spec(stage: Stage) -> Option<StageChainSpec> {
    Some(match stage {
        Stage::Level86 => StageChainSpec {
            next: Stage::Level90,
            version: RULE_VERSION,
            fame: 9_500,
            items: [100070158, 100170142, 100120151, 100220137, 100270134],
            required_rounds: 20,
            raid: OrdinaryRaid::Anton,
            tasks: [60005, 60006, 60007, 60008, 60001],
        },
        Stage::Level90 => StageChainSpec {
            next: Stage::Level95,
            version: RULE_VERSION,
            fame: 10_600,
            items: [100070550, 100170518, 100120543, 100220518, 100270514],
            required_rounds: 20,
            raid: OrdinaryRaid::Luke,
            tasks: [60009, 60010, 60011, 60012, 60002],
        },
        Stage::Level95 | Stage::Level100 => return None,
    })
}

impl StageChainSpec {
    pub fn next_stage(self) -> Stage {
        self.next
    }
    pub fn rule_version(self) -> u32 {
        self.version
    }
    pub fn fame_threshold(self) -> u32 {
        self.fame
    }
    pub fn set_items(self) -> [u32; 5] {
        self.items
    }
    pub fn required_rounds(self) -> usize {
        self.required_rounds
    }
    pub fn ordinary_raid(self) -> OrdinaryRaid {
        self.raid
    }
    /// Fame, parallel parent, set recovery, twenty rounds, final solo.
    pub fn task_ids(self) -> [u32; 5] {
        self.tasks
    }
}

// Ordered authoritative event coordinates, not client timestamps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point {
    seq: u64,
    unix: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Header {
    account: AccountId,
    stage: Stage,
    version: u32,
    at: Point,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct OwnRole {
    account: AccountId,
    role: CharacterId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Fame {
    role: OwnRole,
    actual: u32,
}

// Snapshot of the deleted instance, retained by the actual transaction producer.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Deleted {
    role: OwnRole,
    instance: u64,
    item: u32,
    backpack: bool,
    unlocked: bool,
    unworn: bool,
    crafting_audit_ref: u64,
}

// Only an actual atomic commit may eventually produce this receipt. The pure
// example cannot delete items and never accepts a planned deletion as a receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WholeSetDeleted {
    submitter: OwnRole,
    tx_id: u64,
    before_inventory_revision: u64,
    after_inventory_revision: u64,
    items: [Deleted; 5],
}

// Actual complete raid aggregator would need a separately reviewed producer;
// these fields only model its contract. Round id is stable within a raid type.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Round {
    id: u64,
    raid: OrdinaryRaid,
    normal: bool,
    started: Point,
    finished: Point,
    all_stages_same_round: bool,
    success: bool,
    final_settled: bool,
    contributor: OwnRole,
    // Actual participation in this completed round, not a roster snapshot,
    // observer position, damage threshold, or reward eligibility assumption.
    contributor_participation_verified: bool,
    // Union of actual participants throughout the round; for final solo this
    // must be backed by independently reviewed complete history, including
    // joins/leaves and legitimate same-role reconnects, not endpoint equality.
    players: BTreeSet<OwnRole>,
    reliable_complete_participant_history: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Acceptance {
    at: Point,
    fame: Fame,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Final {
    accepted: Acceptance,
    opening_fame: Fame,
    settlement_fame: Fame,
    round: Round,
}

// Intentionally no production receipt construction until separately reviewed
// actual game producer contracts exist. Inline tests alone construct these.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "private reviewed receipt variants await actual game producers"
    )
)]
#[derive(Clone, Debug, PartialEq, Eq)]
enum Fact {
    Fame(Fame),
    WholeSetDeleted(Box<WholeSetDeleted>),
    CompleteNormalRound(Round),
    FinalAccepted(Fame),
    FinalCompleted(Final),
}

/// Opaque receipt. No public constructor, serialization, or conversion exists.
/// The future producer must be separately reviewed and bind actual game facts.
/// A caller cannot construct or deserialize a receipt from arbitrary values.
/// ```compile_fail
/// use dof100_domain::stage_cap_progression::ReviewedReceipt;
/// let _forged = ReviewedReceipt {};
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct ReviewedReceipt {
    h: Header,
    fact: Fact,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Chain {
    fame: Option<(Point, Fame)>,
    set: Option<(Point, WholeSetDeleted)>,
    rounds: BTreeMap<u64, Round>,
    final_since: Option<Point>,
    accepted: Option<Acceptance>,
    unlocked: Option<(Point, Final)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StagePhase {
    Locked,
    Fame,
    Parallel,
    Final,
    Unlocked,
    Unconfigured,
}

/// Opaque immutable account state. It is not current-owner proof or admission.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountProgress {
    account: AccountId,
    rule_version: u32,
    revision: u64,
    last_seq: u64,
    c86: Chain,
    c90: Chain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StageProgressError {
    Scope,
    Version,
    WrongPhase,
    Stale,
    InvalidReceipt,
    Overflow,
}

impl AccountProgress {
    /// A fresh mathematical state only. Not a migration or actual account grant.
    pub fn new(account: AccountId) -> Self {
        Self {
            account,
            rule_version: RULE_VERSION,
            revision: 0,
            last_seq: 0,
            c86: Chain::default(),
            c90: Chain::default(),
        }
    }

    fn chain(&self, stage: Stage) -> Option<&Chain> {
        match stage {
            Stage::Level86 => Some(&self.c86),
            Stage::Level90 => Some(&self.c90),
            _ => None,
        }
    }

    /// Qualification only, never actual server release or content admission.
    pub fn qualified_stage(&self) -> Stage {
        if self.c86.unlocked.is_none() {
            return Stage::Level86;
        }
        let second = stage_chain_spec(Stage::Level86).unwrap().next;
        if self.c90.unlocked.is_some() {
            stage_chain_spec(second).unwrap().next
        } else {
            second
        }
    }

    pub fn phase(&self, stage: Stage) -> StagePhase {
        let Some(c) = self.chain(stage) else {
            return StagePhase::Unconfigured;
        };
        if c.unlocked.is_some() {
            return StagePhase::Unlocked;
        }
        if self.qualified_stage() != stage {
            return StagePhase::Locked;
        }
        if c.final_since.is_some() {
            StagePhase::Final
        } else if c.fame.is_some() {
            StagePhase::Parallel
        } else {
            StagePhase::Fame
        }
    }

    fn owns(&self, role: OwnRole) -> bool {
        role.account == self.account
    }

    fn fame_ok(&self, f: &Fame, s: StageChainSpec) -> bool {
        self.owns(f.role) && f.actual >= s.fame
    }

    fn round_ok(&self, r: &Round, s: StageChainSpec, h: Header) -> bool {
        self.owns(r.contributor)
            && r.id != 0
            && r.raid == s.raid
            && r.normal
            && r.all_stages_same_round
            && r.success
            && r.final_settled
            && r.contributor_participation_verified
            && r.started.seq > 0
            && r.started.seq < r.finished.seq
            && r.finished == h.at
            && r.started.unix <= r.finished.unix
            && r.players.contains(&r.contributor)
    }

    /// Pure clone-on-success transition. Identity/version are checked even for
    /// retries; no mutation or side effects occur on failure or no-op.
    pub fn apply(&self, receipt: &ReviewedReceipt) -> Result<Self, StageProgressError> {
        let h = receipt.h;
        if h.account != self.account {
            return Err(StageProgressError::Scope);
        }
        let s = stage_chain_spec(h.stage).ok_or(StageProgressError::Version)?;
        if h.version != self.rule_version || self.rule_version != s.version {
            return Err(StageProgressError::Version);
        }
        let old = self.chain(h.stage).ok_or(StageProgressError::Version)?;
        // Exact committed retries are idempotent even after a phase advances.
        let replay = match &receipt.fact {
            Fact::Fame(f) => old.fame.as_ref() == Some(&(h.at, *f)),
            Fact::WholeSetDeleted(d) => old.set.as_ref() == Some(&(h.at, (**d).clone())),
            Fact::CompleteNormalRound(r) => old.rounds.get(&r.id) == Some(r) && r.finished == h.at,
            Fact::FinalAccepted(f) => old.accepted == Some(Acceptance { at: h.at, fame: *f }),
            Fact::FinalCompleted(f) => old.unlocked.as_ref() == Some(&(h.at, f.clone())),
        };
        if replay {
            return Ok(self.clone());
        }
        if h.at.seq <= self.last_seq {
            return Err(StageProgressError::Stale);
        }
        if h.stage != self.qualified_stage() {
            return Err(StageProgressError::WrongPhase);
        }
        let phase = self.phase(h.stage);
        match &receipt.fact {
            Fact::Fame(f) if phase == StagePhase::Fame => {
                if !self.fame_ok(f, s) {
                    return Err(StageProgressError::InvalidReceipt);
                }
            }
            Fact::WholeSetDeleted(d) if phase == StagePhase::Parallel => {
                let ids = d.items.iter().map(|i| i.item).collect::<BTreeSet<_>>();
                let instances = d.items.iter().map(|i| i.instance).collect::<BTreeSet<_>>();
                if old.set.is_some()
                    || !self.owns(d.submitter)
                    || d.tx_id == 0
                    || d.before_inventory_revision.checked_add(1)
                        != Some(d.after_inventory_revision)
                    || ids != s.items.into_iter().collect()
                    || instances.len() != 5
                    || instances.contains(&0)
                    || !d.items.iter().all(|i| {
                        i.role == d.submitter
                            && i.backpack
                            && i.unlocked
                            && i.unworn
                            && i.crafting_audit_ref != 0
                    })
                {
                    return Err(StageProgressError::InvalidReceipt);
                }
            }
            Fact::CompleteNormalRound(r) if phase == StagePhase::Parallel => {
                // No historical settlement replay. Stage 2 counts complete
                // settlements after opening; only final explicitly requires
                // an entirely new round after acceptance.
                if !self.round_ok(r, s, h)
                    || r.finished.seq <= old.fame.as_ref().unwrap().0.seq
                    || old.rounds.contains_key(&r.id)
                {
                    return Err(StageProgressError::InvalidReceipt);
                }
                if old.rounds.len() == s.required_rounds {
                    return Ok(self.clone());
                }
            }
            Fact::FinalAccepted(f) if phase == StagePhase::Final => {
                if !self.fame_ok(f, s) {
                    return Err(StageProgressError::InvalidReceipt);
                }
            }
            Fact::FinalCompleted(f) if phase == StagePhase::Final => {
                let r = &f.round;
                let Some(a) = &old.accepted else {
                    return Err(StageProgressError::InvalidReceipt);
                };
                let role = a.fame.role;
                // The actual producer must separately check current fame at
                // opening, not wait until settlement; this pure receipt merely
                // verifies the bound source records at all three checkpoints.
                if a != &f.accepted
                    || !self.fame_ok(&f.opening_fame, s)
                    || !self.fame_ok(&f.settlement_fame, s)
                    || f.opening_fame.role != role
                    || f.settlement_fame.role != role
                    || r.contributor != role
                    || !self.round_ok(r, s, h)
                    || !r.reliable_complete_participant_history
                    || r.players != BTreeSet::from([role])
                    || old.rounds.contains_key(&r.id)
                    || r.started.seq <= a.at.seq
                    || a.at.seq <= old.final_since.unwrap().seq
                    || r.started.unix < a.at.unix
                {
                    return Err(StageProgressError::InvalidReceipt);
                }
            }
            _ => return Err(StageProgressError::WrongPhase),
        }
        let mut next = self.clone();
        let c = match h.stage {
            Stage::Level86 => &mut next.c86,
            Stage::Level90 => &mut next.c90,
            _ => return Err(StageProgressError::Version),
        };
        match &receipt.fact {
            Fact::Fame(f) => c.fame = Some((h.at, *f)),
            Fact::WholeSetDeleted(d) => c.set = Some((h.at, (**d).clone())),
            Fact::CompleteNormalRound(r) => {
                c.rounds.insert(r.id, r.clone());
            }
            Fact::FinalAccepted(f) => c.accepted = Some(Acceptance { at: h.at, fame: *f }),
            Fact::FinalCompleted(f) => c.unlocked = Some((h.at, f.clone())),
        }
        if c.final_since.is_none() && c.set.is_some() && c.rounds.len() == s.required_rounds {
            c.final_since = Some(h.at);
        }
        next.revision = self
            .revision
            .checked_add(1)
            .ok_or(StageProgressError::Overflow)?;
        next.last_seq = h.at.seq;
        Ok(next)
    }

    /// Account overlay only. No copied character quest state, no reward issuance,
    /// and no authority to complete an existing game quest.
    pub fn view(&self, stage: Stage) -> Option<StageProgressView> {
        let s = stage_chain_spec(stage)?;
        let c = self.chain(stage)?;
        Some(StageProgressView {
            stage,
            tasks: s.tasks,
            phase: self.phase(stage),
            recovered: c.set.is_some(),
            completed_rounds: c.rounds.len(),
        })
    }
    pub fn account(&self) -> AccountId {
        self.account
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn rule_version(&self) -> u32 {
        self.rule_version
    }
}

/// Immutable read-only task display; cannot be used as a receipt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageProgressView {
    stage: Stage,
    tasks: [u32; 5],
    phase: StagePhase,
    recovered: bool,
    completed_rounds: usize,
}
impl StageProgressView {
    pub fn stage(self) -> Stage {
        self.stage
    }
    pub fn task_ids(self) -> [u32; 5] {
        self.tasks
    }
    pub fn phase(self) -> StagePhase {
        self.phase
    }
    pub fn recovered(self) -> bool {
        self.recovered
    }
    pub fn completed_rounds(self) -> usize {
        self.completed_rounds
    }
}
// Do not dump raw receipt/audit records in ordinary Debug output.
impl std::fmt::Debug for AccountProgress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccountProgress")
            .field("revision", &self.revision)
            .field("qualified_stage", &self.qualified_stage())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn account(id: u64) -> AccountId {
        AccountId::new(id).unwrap()
    }

    fn player(owner: u64, role: u64) -> OwnRole {
        OwnRole {
            account: account(owner),
            role: CharacterId::new(role).unwrap(),
        }
    }

    fn own(role: u64) -> OwnRole {
        player(7, role)
    }

    fn point(seq: u64) -> Point {
        Point {
            seq,
            unix: 1_700_000_000 + seq as i64,
        }
    }

    fn rec(stage: Stage, seq: u64, fact: Fact) -> ReviewedReceipt {
        ReviewedReceipt {
            h: Header {
                account: account(7),
                stage,
                version: RULE_VERSION,
                at: point(seq),
            },
            fact,
        }
    }

    fn fame(role: u64, value: u32) -> Fame {
        Fame {
            role: own(role),
            actual: value,
        }
    }

    fn set(stage: Stage) -> WholeSetDeleted {
        WholeSetDeleted {
            submitter: own(2),
            tx_id: 91,
            before_inventory_revision: 3,
            after_inventory_revision: 4,
            items: stage_chain_spec(stage).unwrap().items.map(|item| Deleted {
                role: own(2),
                instance: u64::from(item),
                item,
                backpack: true,
                unlocked: true,
                unworn: true,
                crafting_audit_ref: 1,
            }),
        }
    }

    fn round(stage: Stage, id: u64, start: u64, end: u64, solo: bool) -> Round {
        let contributor = own(3);
        let mut players = BTreeSet::from([contributor]);
        if !solo {
            players.insert(player(8, 3)); // same numeric role id, different account
        }
        Round {
            id,
            raid: stage_chain_spec(stage).unwrap().raid,
            normal: true,
            started: point(start),
            finished: point(end),
            all_stages_same_round: true,
            success: true,
            final_settled: true,
            contributor,
            contributor_participation_verified: true,
            players,
            reliable_complete_participant_history: true,
        }
    }

    fn feed(s: &AccountProgress, stage: Stage, seq: u64, fact: Fact) -> AccountProgress {
        s.apply(&rec(stage, seq, fact)).unwrap()
    }

    fn parallel(s: &AccountProgress, stage: Stage, base: u64, set_first: bool) -> AccountProgress {
        let spec = stage_chain_spec(stage).unwrap();
        let mut a = feed(s, stage, base, Fact::Fame(fame(1, spec.fame)));
        let gear = rec(stage, base + 1, Fact::WholeSetDeleted(Box::new(set(stage))));
        if set_first {
            a = a.apply(&gear).unwrap();
            assert_eq!(a, a.apply(&gear).unwrap());
        }
        for n in 0..20 {
            let end = base + 3 + n * 3;
            a = feed(
                &a,
                stage,
                end,
                Fact::CompleteNormalRound(round(stage, n + 1, end - 1, end, false)),
            );
        }
        if !set_first {
            assert_eq!(a.phase(stage), StagePhase::Parallel);
            let cap = feed(
                &a,
                stage,
                base + 64,
                Fact::CompleteNormalRound(round(stage, 99, base + 63, base + 64, false)),
            );
            assert_eq!(a, cap);
            a = feed(
                &a,
                stage,
                base + 65,
                Fact::WholeSetDeleted(Box::new(set(stage))),
            );
        }
        assert_eq!(a.phase(stage), StagePhase::Final);
        assert_eq!(a.view(stage).unwrap().completed_rounds(), 20);
        assert!(a.view(stage).unwrap().recovered());
        a
    }

    fn final_stage(s: &AccountProgress, stage: Stage, seq: u64) -> AccountProgress {
        let value = stage_chain_spec(stage).unwrap().fame;
        let a = feed(s, stage, seq, Fact::FinalAccepted(fame(3, value)));
        let accepted = a.chain(stage).unwrap().accepted.unwrap();
        let f = Final {
            accepted,
            opening_fame: fame(3, value),
            settlement_fame: fame(3, value),
            round: round(stage, 101, seq + 1, seq + 2, true),
        };
        let r = rec(stage, seq + 2, Fact::FinalCompleted(f));
        let b = a.apply(&r).unwrap();
        assert_eq!(b, b.apply(&r).unwrap());
        b
    }

    #[test]
    fn both_parallel_orders_and_two_account_transitions() {
        let initial = AccountProgress::new(account(7));
        assert_eq!(initial.qualified_stage(), Stage::Level86);
        assert_eq!(initial.phase(Stage::Level90), StagePhase::Locked);
        let a = parallel(&initial, Stage::Level86, 10, false);
        let b = final_stage(&a, Stage::Level86, 80);
        assert_eq!(b.qualified_stage(), Stage::Level90);
        assert_eq!(b.phase(Stage::Level86), StagePhase::Unlocked);
        let c = parallel(&b, Stage::Level90, 100, true);
        let d = final_stage(&c, Stage::Level90, 180);
        assert_eq!(d.qualified_stage(), Stage::Level95);
        assert_eq!(d.qualified_stage().min(Stage::Level90), Stage::Level90);
        assert_eq!(d.phase(Stage::Level95), StagePhase::Unconfigured);
        assert_eq!(
            d.view(Stage::Level86).unwrap().task_ids(),
            [60005, 60006, 60007, 60008, 60001]
        );
        assert_eq!(
            d.view(Stage::Level90).unwrap().task_ids(),
            [60009, 60010, 60011, 60012, 60002]
        );
        assert_eq!(initial.revision, 0);
        assert_eq!(
            AccountProgress::new(account(8)).qualified_stage(),
            Stage::Level86
        );
    }

    #[test]
    fn rejects_invalid_sets_and_nonordinary_or_incomplete_rounds() {
        let s = AccountProgress::new(account(7));
        let stage = Stage::Level86;
        assert!(s.apply(&rec(stage, 1, Fact::Fame(fame(1, 9499)))).is_err());
        assert!(
            s.apply(&rec(
                stage,
                3,
                Fact::CompleteNormalRound(round(stage, 1, 2, 3, false))
            ))
            .is_err()
        );
        let a = feed(&s, stage, 10, Fact::Fame(fame(1, 9500)));
        for case in 0..9 {
            let mut d = set(stage);
            match case {
                0 => d.items[0].role = own(3),
                1 => d.items[0].instance = d.items[1].instance,
                2 => d.items[0].item = d.items[1].item,
                3 => d.items[0].unlocked = false,
                4 => d.items[0].unworn = false,
                5 => d.items[0].backpack = false,
                6 => d.items[0].role = player(8, 2),
                7 => d.tx_id = 0,
                _ => d.after_inventory_revision = d.before_inventory_revision,
            }
            assert!(
                a.apply(&rec(stage, 12, Fact::WholeSetDeleted(Box::new(d))))
                    .is_err()
            );
        }
        for case in 0..6 {
            let mut r = round(stage, 1, 11, 12, false);
            match case {
                0 => r.normal = false,
                1 => r.success = false,
                2 => r.final_settled = false,
                3 => r.all_stages_same_round = false,
                4 => r.raid = OrdinaryRaid::Luke,
                _ => r.contributor = player(8, 3),
            }
            assert!(
                a.apply(&rec(stage, 12, Fact::CompleteNormalRound(r)))
                    .is_err()
            );
        }
        let r = rec(
            stage,
            12,
            Fact::CompleteNormalRound(round(stage, 1, 11, 12, false)),
        );
        let b = a.apply(&r).unwrap();
        assert_eq!(b, b.apply(&r).unwrap());
        let mut conflict = r.clone();
        if let Fact::CompleteNormalRound(ref mut x) = conflict.fact {
            x.finished = point(13);
            x.contributor = own(4); // another same-account role in same round
            x.players.insert(own(4));
        }
        conflict.h.at = point(13);
        assert!(b.apply(&conflict).is_err());
        let mut foreign = rec(stage, 14, Fact::WholeSetDeleted(Box::new(set(stage))));
        foreign.h.account = account(8);
        assert!(b.apply(&foreign).is_err());
        let mut version = rec(stage, 14, Fact::WholeSetDeleted(Box::new(set(stage))));
        version.h.version = 2;
        assert!(b.apply(&version).is_err());
        assert_eq!(b.view(stage).unwrap().completed_rounds(), 1);
        let after_set = feed(&b, stage, 14, Fact::WholeSetDeleted(Box::new(set(stage))));
        let mut other_set = set(stage);
        other_set.tx_id += 1;
        assert!(
            after_set
                .apply(&rec(stage, 15, Fact::WholeSetDeleted(Box::new(other_set))))
                .is_err()
        );
        assert_eq!(after_set.view(stage).unwrap().completed_rounds(), 1);
    }

    #[test]
    fn rejects_final_reuse_participant_history_and_each_fame_check() {
        let stage = Stage::Level86;
        let s = parallel(&AccountProgress::new(account(7)), stage, 10, true);
        assert!(
            s.apply(&rec(stage, 80, Fact::FinalAccepted(fame(3, 9499))))
                .is_err()
        );
        let a = feed(&s, stage, 80, Fact::FinalAccepted(fame(3, 9500)));
        let accepted = a.chain(stage).unwrap().accepted.unwrap();
        for case in 0..8 {
            let mut f = Final {
                accepted,
                opening_fame: fame(3, 9500),
                settlement_fame: fame(3, 9500),
                round: round(stage, 101, 81, 82, true),
            };
            match case {
                0 => f.opening_fame.actual = 9499,
                1 => f.settlement_fame.actual = 9499,
                2 => {
                    f.round.players.insert(own(4));
                }
                3 => f.round.reliable_complete_participant_history = false,
                4 => f.round.id = 1,
                5 => f.round.started = point(79),
                6 => f.settlement_fame.role = own(4),
                _ => {
                    f.round.players.insert(player(8, 3));
                }
            }
            assert!(a.apply(&rec(stage, 82, Fact::FinalCompleted(f))).is_err());
        }
        assert_eq!(a.qualified_stage(), Stage::Level86);
        assert_eq!(final_stage(&s, stage, 80).qualified_stage(), Stage::Level90);
    }
    #[test]
    fn observer_presence_is_not_participation_or_complete_solo_history() {
        let stage = Stage::Level86;
        let initial = AccountProgress::new(account(7));
        let a = feed(&initial, stage, 10, Fact::Fame(fame(1, 9500)));
        // Even an observed successful normal round with a matching roster
        // cannot count just because this account role appeared as an observer.
        let mut observation = round(stage, 1, 11, 12, false);
        observation.contributor_participation_verified = false;
        assert!(observation.players.contains(&observation.contributor));
        assert!(
            a.apply(&rec(stage, 12, Fact::CompleteNormalRound(observation)))
                .is_err()
        );
        assert_eq!(a.view(stage).unwrap().completed_rounds(), 0);

        let ready = parallel(&initial, stage, 10, true);
        let accepted_state = feed(&ready, stage, 80, Fact::FinalAccepted(fame(3, 9500)));
        let accepted = accepted_state.chain(stage).unwrap().accepted.unwrap();
        let mut final_fact = Final {
            accepted,
            opening_fame: fame(3, 9500),
            settlement_fame: fame(3, 9500),
            round: round(stage, 101, 81, 82, true),
        };
        final_fact.round.contributor_participation_verified = false;
        assert!(
            accepted_state
                .apply(&rec(stage, 82, Fact::FinalCompleted(final_fact.clone())))
                .is_err()
        );
        final_fact.round.contributor_participation_verified = true;
        // Identical start/end singleton observations cannot prove no transient
        // join. A missing full history must be rejected, even if the apparent
        // participant set is one role.
        final_fact.round.reliable_complete_participant_history = false;
        assert!(
            accepted_state
                .apply(&rec(stage, 82, Fact::FinalCompleted(final_fact.clone())))
                .is_err()
        );
        // Full reviewed history exposing a transient same-account alternate
        // role still disproves solo, regardless of equal endpoint snapshots.
        final_fact.round.reliable_complete_participant_history = true;
        final_fact.round.players.insert(own(4));
        assert!(
            accepted_state
                .apply(&rec(stage, 82, Fact::FinalCompleted(final_fact)))
                .is_err()
        );
        assert_eq!(accepted_state.qualified_stage(), Stage::Level86);
    }
}
