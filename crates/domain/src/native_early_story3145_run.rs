//! Pure run observation for the exact original 3145 ordinary story route.
//! Trusted host observations only: no entry authority, hit validation, EXP,
//! drops, settlement, quest readiness, persistence or client acknowledgements.
use crate::{
    native_early_story3145::{self as catalog, Actor, ActorObservation, CurrentRoomObservation},
    native_story::{RoomPhase, StoryEntry},
};
use std::collections::{BTreeMap, BTreeSet};

const DOORS: [&[u8]; 2] = [b"AAJFE", b"BFGAA"];

/// The original bidirectional door mask for the exact route, not an open
/// door/actual movement receipt. No additional full-clear rule applies.
pub fn has_original_door(from: u32, to: u32) -> bool {
    let Some(here) = catalog::room(catalog::QUEST, catalog::DUNGEON, catalog::MAZE, from) else {
        return false;
    };
    let Some(next) = catalog::room(catalog::QUEST, catalog::DUNGEON, catalog::MAZE, to) else {
        return false;
    };
    let dx = i16::from(next.x) - i16::from(here.x);
    let dy = i16::from(next.y) - i16::from(here.y);
    let outgoing = match (dx, dy) {
        (1, 0) => 1,
        (0, -1) => 2,
        (-1, 0) => 4,
        (0, 1) => 8,
        _ => return false,
    };
    let incoming = (outgoing >> 2) | ((outgoing & 3) << 2);
    let at = |x: u8, y: u8| {
        DOORS
            .get(usize::from(y))
            .and_then(|row| row.get(usize::from(x)))
            .map_or(0, |cell| *cell - b'A')
    };
    at(here.x, here.y) & outgoing != 0 && at(next.x, next.y) & incoming != 0
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdmissionObservation {
    pub entry: StoryEntry,
    pub quest: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub first_map: u32,
    /// Actual selected ordinary/admitted native route fact from its owner.
    /// Never interpret this as a paid entry merely because the route exists.
    pub original_admission_confirmed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RoomVisit {
    pub entry: StoryEntry,
    pub map: u32,
    /// Observer-local visit identity, not a native client packet field.
    pub ordinal: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LoadObservation {
    pub visit: RoomVisit,
    pub original_load_confirmed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MoveObservation {
    pub from: RoomVisit,
    pub to_map: u32,
    pub original_move_confirmed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CombatObservation {
    pub visit: RoomVisit,
    pub placement: u16,
    pub template: u32,
    /// Owner reports a genuinely accepted original combat event for the
    /// still-current selected eligible role and live run.
    /// Membership and this boolean do not implement that authority.
    pub original_death_confirmed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RunError {
    UnsupportedRoute,
    AdmissionNotConfirmed,
    WrongVisit,
    NotConfirmed,
    NotLoaded,
    WrongDoor,
    VisitOverflow,
    InvalidActor(catalog::ObservationError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadResult {
    Loaded,
    AlreadyLoaded,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CombatResult {
    Observed(Actor),
    AlreadyObserved,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EarlyStoryRunObservation {
    visit: RoomVisit,
    loaded: bool,
    killed: BTreeMap<u32, BTreeSet<u16>>,
}

impl EarlyStoryRunObservation {
    pub fn start(source: AdmissionObservation) -> Result<Self, RunError> {
        if catalog::route(source.quest, source.dungeon, source.maze).is_none()
            || source.first_map != catalog::FIRST_MAP
        {
            return Err(RunError::UnsupportedRoute);
        }
        if !source.original_admission_confirmed {
            return Err(RunError::AdmissionNotConfirmed);
        }
        Ok(Self {
            visit: RoomVisit {
                entry: source.entry,
                map: source.first_map,
                ordinal: 0,
            },
            loaded: false,
            killed: BTreeMap::new(),
        })
    }

    pub fn visit(&self) -> RoomVisit {
        self.visit
    }

    pub fn loaded(&self) -> bool {
        self.loaded
    }

    pub fn observed_placements(&self, map: u32) -> impl Iterator<Item = u16> + '_ {
        self.killed
            .get(&map)
            .into_iter()
            .flat_map(|ids| ids.iter().copied())
    }

    /// True only for a loaded current visit when every hostile placement is
    /// observed. This is not the owner of actual room clear/settlement.
    pub fn current_enemy_set_observed(&self) -> bool {
        if !self.loaded {
            return false;
        }
        let Some(room) = catalog::room(
            catalog::QUEST,
            catalog::DUNGEON,
            catalog::MAZE,
            self.visit.map,
        ) else {
            return false;
        };
        let Some(killed) = self.killed.get(&self.visit.map) else {
            return false;
        };
        room.actors
            .iter()
            .filter(|a| a.hostile)
            .all(|a| killed.contains(&a.placement))
    }

    /// Observe actual accepted C37 for the current visit. Duplicate load is
    /// harmless; it does not reset enemy observations.
    pub fn observe_load(&mut self, observation: LoadObservation) -> Result<LoadResult, RunError> {
        if observation.visit != self.visit {
            return Err(RunError::WrongVisit);
        }
        if !observation.original_load_confirmed {
            return Err(RunError::NotConfirmed);
        }
        if self.loaded {
            return Ok(LoadResult::AlreadyLoaded);
        }
        self.loaded = true;
        Ok(LoadResult::Loaded)
    }

    /// Observe a source-legal door transition already approved by the owner.
    /// C45 changes the selected room to awaiting load; only C37 loads it.
    /// The original 3145 door rule does not require all enemies cleared.
    pub fn observe_move(&mut self, observation: MoveObservation) -> Result<RoomVisit, RunError> {
        if observation.from != self.visit {
            return Err(RunError::WrongVisit);
        }
        if !self.loaded {
            return Err(RunError::NotLoaded);
        }
        if !observation.original_move_confirmed {
            return Err(RunError::NotConfirmed);
        }
        if !has_original_door(self.visit.map, observation.to_map) {
            return Err(RunError::WrongDoor);
        }
        let ordinal = self
            .visit
            .ordinal
            .checked_add(1)
            .ok_or(RunError::VisitOverflow)?;
        self.visit = RoomVisit {
            entry: self.visit.entry,
            map: observation.to_map,
            ordinal,
        };
        self.loaded = false;
        Ok(self.visit)
    }

    pub fn observe_combat(
        &mut self,
        observation: CombatObservation,
    ) -> Result<CombatResult, RunError> {
        if observation.visit != self.visit {
            return Err(RunError::WrongVisit);
        }
        if !self.loaded {
            return Err(RunError::NotLoaded);
        }
        if !observation.original_death_confirmed {
            return Err(RunError::NotConfirmed);
        }
        let actor = catalog::hostile_membership(
            CurrentRoomObservation {
                entry: self.visit.entry,
                quest: catalog::QUEST,
                dungeon: catalog::DUNGEON,
                maze: catalog::MAZE,
                map: self.visit.map,
                phase: RoomPhase::Loaded,
                // The trusted admission established this route; the current
                // event owner must also attest ongoing original eligibility.
                selected: true,
                ordinary_story: true,
                active_eligible_quest: true,
                completed_quest: false,
            },
            ActorObservation {
                entry: observation.visit.entry,
                map: observation.visit.map,
                placement: observation.placement,
                template: observation.template,
            },
        )
        .map_err(RunError::InvalidActor)?;
        if !self
            .killed
            .entry(self.visit.map)
            .or_default()
            .insert(actor.placement)
        {
            return Ok(CombatResult::AlreadyObserved);
        }
        Ok(CombatResult::Observed(actor))
    }
}
