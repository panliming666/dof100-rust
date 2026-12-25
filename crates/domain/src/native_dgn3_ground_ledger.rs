//! Pure exact ordinary DGN3 ground bookkeeping on one already-admitted run.
//! No actual payment/death authorization, role/asset grant, pickup or network.
//! The real host must keep this with its unique active run and atomic role
//! commit; a decoded/constructed observation is not such authority.
use crate::{
    NativeRealmKey,
    native_dgn3_ground_roll::{NativeDgn3GroundDrop, NativeDgn3GroundRollCandidate},
    native_early_story3145::{DUNGEON, FIRST_MAP, MAZE, QUEST, route},
    native_early_story3145_run::{
        CombatObservation, CombatResult, EarlyStoryRunObservation, RunError,
    },
    native_story::StoryEntry,
};
use std::collections::BTreeMap;

/// Source stamped current paid realm/run observation, not independently
/// valid authentication or a persisted death receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3GroundLedgerStamp {
    pub realm: NativeRealmKey,
    pub entry: StoryEntry,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3GroundLedgerError {
    WrongScope,
    InconsistentRun,
    SourceRollMismatch,
    MissingRoll,
    RollOnReplay,
    Run(RunError),
    Overflow,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3GroundRecord {
    key: u32,
    scene: u16,
    map: u32,
    actor: u16,
    item: NativeDgn3GroundDrop,
}
impl NativeDgn3GroundRecord {
    pub fn key(self) -> u32 {
        self.key
    }
    pub fn scene(self) -> u16 {
        self.scene
    }
    pub fn map(self) -> u32 {
        self.map
    }
    pub fn actor(self) -> u16 {
        self.actor
    }
    pub fn item(self) -> NativeDgn3GroundDrop {
        self.item
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeDgn3GroundLedger {
    stamp: NativeDgn3GroundLedgerStamp,
    // Zero-drop unique deaths are still present. No pickup mutation exists.
    deaths: BTreeMap<(u32, u16), Vec<u32>>,
    rows: Vec<NativeDgn3GroundRecord>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativeDgn3GroundDeath {
    before: NativeDgn3GroundLedger,
    after: NativeDgn3GroundLedger,
    next_run: EarlyStoryRunObservation,
    appended: Vec<NativeDgn3GroundRecord>,
}
impl PendingNativeDgn3GroundDeath {
    pub fn before(&self) -> &NativeDgn3GroundLedger {
        &self.before
    }
    pub fn after(&self) -> &NativeDgn3GroundLedger {
        &self.after
    }
    pub fn next_run(&self) -> &EarlyStoryRunObservation {
        &self.next_run
    }
    pub fn appended(&self) -> &[NativeDgn3GroundRecord] {
        &self.appended
    }
    pub fn changes_observation(&self) -> bool {
        self.before != self.after
    }
}
impl NativeDgn3GroundLedger {
    /// Only a fresh descriptive admission, prior to any C37 or death.
    /// Actual host must have already established the real paid run identity.
    /// No arbitrary old ledger/current-state restore.
    pub fn from_admitted_run(
        realm: NativeRealmKey,
        run: &EarlyStoryRunObservation,
    ) -> Result<Self, NativeDgn3GroundLedgerError> {
        let visit = run.visit();
        if visit.map != FIRST_MAP || visit.ordinal != 0 || run.loaded() {
            return Err(NativeDgn3GroundLedgerError::InconsistentRun);
        }
        let state = Self {
            stamp: NativeDgn3GroundLedgerStamp {
                realm,
                entry: visit.entry,
                revision: 0,
            },
            deaths: BTreeMap::new(),
            rows: Vec::new(),
        };
        state.check_run(run)?;
        Ok(state)
    }
    pub fn stamp(&self) -> NativeDgn3GroundLedgerStamp {
        self.stamp
    }
    pub fn all_rows(&self) -> &[NativeDgn3GroundRecord] {
        &self.rows
    }
    pub fn observed_death_count(&self) -> usize {
        self.deaths.len()
    }
    fn check_run(&self, run: &EarlyStoryRunObservation) -> Result<(), NativeDgn3GroundLedgerError> {
        use NativeDgn3GroundLedgerError as E;
        if self.stamp.entry != run.visit().entry {
            return Err(E::WrongScope);
        }
        let mut count = 0;
        for room in route(QUEST, DUNGEON, MAZE).ok_or(E::InconsistentRun)? {
            for actor in run.observed_placements(room.map) {
                if !self.deaths.contains_key(&(room.map, actor)) {
                    return Err(E::InconsistentRun);
                }
                count += 1;
            }
        }
        if count != self.deaths.len() {
            return Err(E::InconsistentRun);
        }
        Ok(())
    }
    /// All still-unpicked records in an actual current loaded room. The
    /// source retains global scene numbering across room moves and pickups;
    /// this closed ledger deliberately has no pickup operation at all.
    pub fn observe_current_room(
        &self,
        stamp: NativeDgn3GroundLedgerStamp,
        run: &EarlyStoryRunObservation,
    ) -> Result<Vec<NativeDgn3GroundRecord>, NativeDgn3GroundLedgerError> {
        if stamp != self.stamp {
            return Err(NativeDgn3GroundLedgerError::WrongScope);
        }
        self.check_run(run)?;
        if !run.loaded() {
            return Err(NativeDgn3GroundLedgerError::InconsistentRun);
        }
        Ok(self
            .rows
            .iter()
            .filter(|row| row.map == run.visit().map)
            .copied()
            .collect())
    }

    /// Independently verify the same source observer transition, retaining
    /// all map-local unique deaths and exact roll provenance. The returned
    /// observation is a pure staged companion, not a second live authority.
    /// Duplicate observed death consumes no RNG and appends no record.
    pub fn plan_death(
        &self,
        stamp: NativeDgn3GroundLedgerStamp,
        before_run: &EarlyStoryRunObservation,
        observed: CombatObservation,
        roll: Option<&NativeDgn3GroundRollCandidate>,
    ) -> Result<PendingNativeDgn3GroundDeath, NativeDgn3GroundLedgerError> {
        use NativeDgn3GroundLedgerError as E;
        if stamp != self.stamp {
            return Err(E::WrongScope);
        }
        self.check_run(before_run)?;
        let mut next_run = before_run.clone();
        let mut after = self.clone();
        let mut appended = Vec::new();
        match next_run.observe_combat(observed).map_err(E::Run)? {
            CombatResult::AlreadyObserved => {
                if roll.is_some() {
                    return Err(E::RollOnReplay);
                }
                if !self
                    .deaths
                    .contains_key(&(observed.visit.map, observed.placement))
                {
                    return Err(E::InconsistentRun);
                }
            }
            CombatResult::Observed(actor) => {
                let roll = roll.ok_or(E::MissingRoll)?;
                let source = roll.source();
                let current = roll.current();
                if (source.entry, source.map, source.placement, source.template)
                    != (
                        observed.visit.entry,
                        observed.visit.map,
                        observed.placement,
                        observed.template,
                    )
                    || current.entry != before_run.visit().entry
                    || current.map != before_run.visit().map
                    || actor.placement != source.placement
                    || actor.template != source.template
                {
                    return Err(E::SourceRollMismatch);
                }
                let mut keys = Vec::new();
                for &item in roll.drops() {
                    let count = u16::try_from(after.rows.len()).map_err(|_| E::Overflow)?;
                    let scene = 2000u16.checked_add(count).ok_or(E::Overflow)?;
                    let key = 200000u32.checked_add(u32::from(scene)).ok_or(E::Overflow)?;
                    let row = NativeDgn3GroundRecord {
                        key,
                        scene,
                        map: observed.visit.map,
                        actor: actor.placement,
                        item,
                    };
                    after.rows.push(row);
                    appended.push(row);
                    keys.push(key);
                }
                if after
                    .deaths
                    .insert((observed.visit.map, actor.placement), keys)
                    .is_some()
                {
                    return Err(E::InconsistentRun);
                }
                after.stamp.revision = after.stamp.revision.checked_add(1).ok_or(E::Overflow)?;
            }
        }
        after.check_run(&next_run)?;
        Ok(PendingNativeDgn3GroundDeath {
            before: self.clone(),
            after,
            next_run,
            appended,
        })
    }
}
