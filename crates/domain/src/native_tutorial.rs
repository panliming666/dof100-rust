//! Ordinary tutorial routes and trusted, offline completion planning only.
use crate::{AccountId, CharacterId, native_fresh_role::NativeFreshRoleProfile};
use std::{collections::BTreeSet, num::NonZeroU64};
#[path = "native_tutorial_catalog.rs"]
mod catalog;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TutorialRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub enemies: &'static [u16],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TutorialRoute {
    pub job: u8,
    pub dungeon: u32,
    pub rooms: &'static [TutorialRoom],
    pub boss_map: u32,
    pub boss_actors: &'static [u16],
}

pub fn ordinary_tutorial(job: u8) -> Option<&'static TutorialRoute> {
    catalog::ROUTES.get(usize::from(job))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TutorialScope {
    pub owner: AccountId,
    pub character: CharacterId,
    pub run: NonZeroU64,
    /// Synthetic observation revision; not a client packet sequence.
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TutorialError {
    RouteMismatch,
    WrongRun,
    Stale,
    NotPending,
    WrongRoom,
    DuplicateRoom,
    UnknownActor,
    DuplicateActor,
    NotCleared,
    RevisionOverflow,
    AlreadyCommitted,
    WrongCompletion,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TutorialReturn {
    pub town: u16,
    pub area: u8,
    pub x: u16,
    pub y: u16,
    pub direction: u8,
}

/// A completed combat observation can only produce this uncommitted candidate.
/// No production tutorial flag, reward, map change or save is performed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PendingTutorialCompletion {
    origin: TutorialScope,
    settled: TutorialScope,
    dungeon: u32,
    boss_map: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    Pending,
    Settled(PendingTutorialCompletion),
    Returned,
}

#[derive(Debug, Eq, PartialEq)]
pub struct NativeTutorialRun {
    origin: TutorialScope,
    scope: TutorialScope,
    route: &'static TutorialRoute,
    loaded: Option<TutorialRoom>,
    phase: Phase,
}

impl NativeTutorialRun {
    /// The host must already own a selected fresh profile and allocate a
    /// distinct run identity. Neither a client nor a packet grants identity.
    pub fn start(
        scope: TutorialScope,
        profile: &NativeFreshRoleProfile,
        requested_dungeon: u32,
    ) -> Result<Self, TutorialError> {
        let route =
            ordinary_tutorial(profile.career().job()).ok_or(TutorialError::RouteMismatch)?;
        if profile.tutorial_finished() || route.dungeon != requested_dungeon {
            return Err(TutorialError::RouteMismatch);
        }
        Ok(Self {
            origin: scope,
            scope,
            route,
            loaded: None,
            phase: Phase::Pending,
        })
    }

    pub fn scope(&self) -> TutorialScope {
        self.scope
    }

    pub fn route(&self) -> &'static TutorialRoute {
        self.route
    }

    // Fixed original tutorial drop planning reads only this actual loaded
    // room observation; no new mapping, traversal or mutation is exposed.
    pub(crate) fn fixed_gold_can_start(&self) -> bool {
        self.loaded.is_none() && self.phase == Phase::Pending
    }

    pub(crate) fn fixed_gold_loaded_room(&self) -> Option<TutorialRoom> {
        if self.phase == Phase::Returned {
            None
        } else {
            self.loaded
        }
    }

    fn verify(&self, scope: TutorialScope) -> Result<(), TutorialError> {
        if scope.owner != self.scope.owner
            || scope.character != self.scope.character
            || scope.run != self.scope.run
        {
            return Err(TutorialError::WrongRun);
        }
        if scope.revision != self.scope.revision {
            return Err(TutorialError::Stale);
        }
        Ok(())
    }

    fn next_scope(&self) -> Result<TutorialScope, TutorialError> {
        Ok(TutorialScope {
            revision: self
                .scope
                .revision
                .checked_add(1)
                .ok_or(TutorialError::RevisionOverflow)?,
            ..self.scope
        })
    }

    /// Accept ONLY a trusted host observation of the actually loaded map.
    /// This checks original coordinates, not traversal legality or combat.
    pub fn observe_loaded(
        &mut self,
        scope: TutorialScope,
        map: u32,
        x: u8,
        y: u8,
    ) -> Result<(), TutorialError> {
        self.verify(scope)?;
        if self.phase != Phase::Pending {
            return Err(TutorialError::NotPending);
        }
        let room = *self
            .route
            .rooms
            .iter()
            .find(|r| (r.map, r.x, r.y) == (map, x, y))
            .ok_or(TutorialError::WrongRoom)?;
        if self.loaded.is_none() && self.route.rooms.first() != Some(&room) {
            return Err(TutorialError::WrongRoom);
        }
        if self.loaded == Some(room) {
            return Err(TutorialError::DuplicateRoom);
        }
        let next = self.next_scope()?;
        self.loaded = Some(room);
        self.scope = next;
        Ok(())
    }

    /// Independent trusted combat subsystem supplies the actual defeated actor
    /// set for this room, never a C42/C46/C117 request or client report. This
    /// module does not implement or attest that subsystem.
    pub fn observe_settlement(
        &mut self,
        scope: TutorialScope,
        map: u32,
        defeated: &[u16],
    ) -> Result<PendingTutorialCompletion, TutorialError> {
        self.verify(scope)?;
        if self.phase != Phase::Pending {
            return Err(TutorialError::NotPending);
        }
        let room = self
            .loaded
            .filter(|r| r.map == map && map == self.route.boss_map)
            .ok_or(TutorialError::WrongRoom)?;
        let mut killed = BTreeSet::new();
        for actor in defeated {
            if !room.enemies.contains(actor) && !self.route.boss_actors.contains(actor) {
                return Err(TutorialError::UnknownActor);
            }
            if !killed.insert(*actor) {
                return Err(TutorialError::DuplicateActor);
            }
        }
        let all_enemies =
            !room.enemies.is_empty() && room.enemies.iter().all(|a| killed.contains(a));
        let all_bosses = !self.route.boss_actors.is_empty()
            && self.route.boss_actors.iter().all(|a| killed.contains(a));
        // Fixed 7115 actor table has no alternative boss-only clearance.
        if !(all_enemies || (self.route.dungeon != 7115 && all_bosses)) {
            return Err(TutorialError::NotCleared);
        }
        let next = self.next_scope()?;
        let candidate = PendingTutorialCompletion {
            origin: self.origin,
            settled: next,
            dungeon: self.route.dungeon,
            boss_map: room.map,
        };
        self.phase = Phase::Settled(candidate);
        self.scope = next;
        Ok(candidate)
    }

    /// Read-only check of the exact settled candidate belonging to this run.
    /// No return, reward, saved-state mutation or committed proof is produced.
    pub fn verify_settled_candidate(
        &self,
        origin: TutorialScope,
        candidate: PendingTutorialCompletion,
    ) -> Result<(), TutorialError> {
        if self.origin != origin
            || candidate.origin != origin
            || self.phase != Phase::Settled(candidate)
            || candidate.settled != self.scope
            || candidate.dungeon != self.route.dungeon
            || candidate.boss_map != self.route.boss_map
        {
            return Err(TutorialError::WrongCompletion);
        }
        Ok(())
    }

    /// Pure return planning using an explicit synthetic store confirmation.
    /// It is NOT real persistent confirmation or a production return command.
    pub fn plan_synthetic_return(
        &mut self,
        proof: SyntheticTutorialCompletion,
    ) -> Result<TutorialReturn, TutorialError> {
        if self.phase != Phase::Settled(proof.candidate) || self.scope != proof.candidate.settled {
            return Err(TutorialError::WrongCompletion);
        }
        self.scope = self.next_scope()?;
        self.phase = Phase::Returned;
        Ok(TutorialReturn {
            town: 38,
            area: 0,
            x: 1677,
            y: 222,
            direction: 5,
        })
    }
}

/// Explicit in-memory synthetic confirmation store. Real role storage has
/// no tutorial commit yet; do not use this as a production receipt issuer.
#[derive(Debug)]
pub struct SyntheticTutorialCompletionStore {
    origin: TutorialScope,
    dungeon: u32,
    saved: Option<PendingTutorialCompletion>,
}

/// Sealed synthetic receipt, only minted by the synthetic store.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SyntheticTutorialCompletion {
    candidate: PendingTutorialCompletion,
}

impl SyntheticTutorialCompletionStore {
    pub fn pending(run: &NativeTutorialRun) -> Result<Self, TutorialError> {
        if run.phase != Phase::Pending || run.scope != run.origin || run.loaded.is_some() {
            return Err(TutorialError::NotPending);
        }
        Ok(Self {
            origin: run.origin,
            dungeon: run.route.dungeon,
            saved: None,
        })
    }

    pub fn commit(
        &mut self,
        candidate: PendingTutorialCompletion,
    ) -> Result<SyntheticTutorialCompletion, TutorialError> {
        if candidate.origin != self.origin || candidate.dungeon != self.dungeon {
            return Err(TutorialError::WrongCompletion);
        }
        if self.saved.is_some() {
            return Err(TutorialError::AlreadyCommitted);
        }
        self.saved = Some(candidate);
        Ok(SyntheticTutorialCompletion { candidate })
    }
}
