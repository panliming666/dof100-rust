//! Exact closed ordinary job9 tutorial XP-event projection, not actual combat, gear wear, drops,
//! shared account side effects, committed role state, or protocol authorization.
use crate::{
    AccountId, CharacterId, NativeRealmKey,
    native_fresh_role::NativeFreshRoleProfile,
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp, experience_for_level},
    native_tutorial::{TutorialRoom, ordinary_tutorial},
};
use std::num::NonZeroU64;

pub const NATIVE_JOB9_TUTORIAL_LEDGER_BYTES: usize = 47;
const MAGIC: &[u8; 4] = b"J9T1";
const KILL_XP: u64 = 78;
const ALL_KILLS: u16 = u16::MAX;
const ROOM_COUNT: usize = 7;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9TutorialScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub character: CharacterId,
    pub run: NonZeroU64,
}

/// The host must independently verify current combat actor death; a raw C39, client amount,
/// or supplied identity is not authority. Scope/local revision are not network sequence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedJob9TutorialDeath {
    pub scope: NativeJob9TutorialScope,
    pub expected_revision: u64,
    pub map: u32,
    pub actor: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9TutorialXpError {
    WrongCareer,
    WrongScope,
    Stale,
    WrongRoom,
    RoomNotCleared,
    UnknownActor,
    AlreadyComplete,
    NotComplete,
    InconsistentExperience,
    InvalidLedger,
}

/// Pure terminal marker candidate; actual storage must atomically publish it with the same
/// verified last XP event. It does not prove completion or permit a return.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9TutorialCompletion {
    scope: NativeJob9TutorialScope,
    revision: u64,
}

impl NativeJob9TutorialCompletion {
    pub fn scope(self) -> NativeJob9TutorialScope {
        self.scope
    }
    pub fn revision(self) -> u64 {
        self.revision
    }
}

/// Staged proof description only. On a same-current-room/current-revision replay, next is
/// unchanged and both progression and completion are absent; no duplicate side effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9TutorialDeathPlan {
    next: NativeJob9TutorialXpLedger,
    progression: Option<LevelProgressionPlan>,
    completion: Option<NativeJob9TutorialCompletion>,
}

impl NativeJob9TutorialDeathPlan {
    pub fn next(&self) -> &NativeJob9TutorialXpLedger {
        &self.next
    }
    pub fn progression(&self) -> Option<LevelProgressionPlan> {
        self.progression
    }
    pub fn completion(&self) -> Option<NativeJob9TutorialCompletion> {
        self.completion
    }
}

/// Immutable staged event witness. It stores event bits, not a second writable XP balance.
/// Local revision is seven confirmed loads plus sixteen confirmed deaths at complete.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9TutorialXpLedger {
    scope: NativeJob9TutorialScope,
    room: Option<u8>,
    killed: u16,
    revision: u64,
}

fn verified_rooms() -> Result<&'static [TutorialRoom], NativeJob9TutorialXpError> {
    use NativeJob9TutorialXpError as E;
    let route = ordinary_tutorial(9).ok_or(E::InvalidLedger)?;
    if route.dungeon != 10001
        || route.boss_map != 61013
        || !route.boss_actors.is_empty()
        || route.rooms.len() != ROOM_COUNT
        || route
            .rooms
            .iter()
            .zip([0, 2, 2, 3, 4, 4, 1])
            .enumerate()
            .any(|(i, (room, count))| {
                room.map != 61007 + i as u32
                    || room.x != i as u8
                    || room.y != 0
                    || room.enemies.len() != count
                    || room
                        .enemies
                        .iter()
                        .enumerate()
                        .any(|(j, &actor)| actor != 401 + j as u16)
            })
    {
        return Err(E::InvalidLedger);
    }
    Ok(route.rooms)
}

fn check_birth(birth: &NativeFreshRoleProfile) -> Result<(), NativeJob9TutorialXpError> {
    if birth.career().job() != 9
        || birth.career().branch() != 0
        || birth.career().level() != 1
        || birth.career().awakening_stage() != 0
        || birth.progression() != OriginalLevelXp::level_one()
        || birth.sp_spent() != 0
        || birth.tutorial_finished()
        || !birth.raw_accepted_quests().is_empty()
        || !birth.raw_completed_quests().is_empty()
    {
        return Err(NativeJob9TutorialXpError::WrongCareer);
    }
    Ok(())
}

fn prefix_mask(count: usize) -> u16 {
    // The verified catalog has exactly sixteen placements. u32 intermediate prevents shift16.
    ((1_u32 << count) - 1) as u16
}

fn before_room(rooms: &[TutorialRoom], index: usize) -> usize {
    rooms[..index].iter().map(|room| room.enemies.len()).sum()
}

impl NativeJob9TutorialXpLedger {
    pub fn start(
        scope: NativeJob9TutorialScope,
        birth: &NativeFreshRoleProfile,
        actual_xp: OriginalLevelXp,
        tutorial_finished: bool,
    ) -> Result<Self, NativeJob9TutorialXpError> {
        use NativeJob9TutorialXpError as E;
        check_birth(birth)?;
        verified_rooms()?;
        if tutorial_finished {
            return Err(E::AlreadyComplete);
        }
        if actual_xp != OriginalLevelXp::level_one() {
            return Err(E::InconsistentExperience);
        }
        Ok(Self {
            scope,
            room: None,
            killed: 0,
            revision: 0,
        })
    }

    pub fn scope(&self) -> NativeJob9TutorialScope {
        self.scope
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn loaded_room(&self) -> Option<TutorialRoom> {
        let rooms = verified_rooms().ok()?;
        self.room
            .and_then(|idx| rooms.get(usize::from(idx)).copied())
    }
    pub fn credited_count(&self) -> u32 {
        self.killed.count_ones()
    }
    pub fn killed_mask(&self) -> u16 {
        self.killed
    }
    pub fn is_complete(&self) -> bool {
        self.room == Some(6) && self.killed == ALL_KILLS
    }

    fn verify_scope(
        &self,
        scope: NativeJob9TutorialScope,
        revision: u64,
    ) -> Result<(), NativeJob9TutorialXpError> {
        use NativeJob9TutorialXpError as E;
        if self.scope != scope {
            return Err(E::WrongScope);
        }
        if self.revision != revision {
            return Err(E::Stale);
        }
        Ok(())
    }

    fn validate(&self, actual_xp: OriginalLevelXp) -> Result<(), NativeJob9TutorialXpError> {
        use NativeJob9TutorialXpError as E;
        let rooms = verified_rooms()?;
        if let Some(index) = self.room {
            let i = usize::from(index);
            let room = rooms.get(i).ok_or(E::InvalidLedger)?;
            let start = before_room(rooms, i);
            let prior = prefix_mask(start);
            let through = prefix_mask(start + room.enemies.len());
            if self.killed & prior != prior
                || self.killed & !through != 0
                || self.revision != u64::from(index) + 1 + u64::from(self.credited_count())
            {
                return Err(E::InvalidLedger);
            }
        } else if self.killed != 0 || self.revision != 0 {
            return Err(E::InvalidLedger);
        }
        // Source job9 normal route only. A committed external role, not ledger, owns its XP.
        let expected = u64::from(self.credited_count()) * KILL_XP;
        if actual_xp.total_exp() != expected
            || actual_xp.level() != if expected < 1000 { 1 } else { 2 }
        {
            return Err(E::InconsistentExperience);
        }
        Ok(())
    }

    /// Observed actual load at the exact next room/coordinates (no skipping or invented path).
    /// An exact current-room observation at the current revision is a C37 readiness replay:
    /// no new room, experience, revision, or terminal marker, even after the last death.
    /// This narrow oracle traversal is not a general C45 navigation implementation.
    pub fn plan_loaded(
        &self,
        scope: NativeJob9TutorialScope,
        expected_revision: u64,
        actual_xp: OriginalLevelXp,
        map: u32,
        x: u8,
        y: u8,
    ) -> Result<Self, NativeJob9TutorialXpError> {
        use NativeJob9TutorialXpError as E;
        self.verify_scope(scope, expected_revision)?;
        self.validate(actual_xp)?;
        if let Some(room) = self.loaded_room().filter(|room| room.map == map) {
            return if (room.x, room.y) == (x, y) {
                Ok(self.clone())
            } else {
                Err(E::WrongRoom)
            };
        }
        if self.is_complete() {
            return Err(E::AlreadyComplete);
        }
        let rooms = verified_rooms()?;
        let index = match self.room {
            None => 0,
            Some(index) => {
                let i = usize::from(index);
                let end = before_room(rooms, i) + rooms[i].enemies.len();
                if self.killed != prefix_mask(end) {
                    return Err(E::RoomNotCleared);
                }
                i + 1
            }
        };
        let room = rooms.get(index).ok_or(E::WrongRoom)?;
        if (room.map, room.x, room.y) != (map, x, y) {
            return Err(E::WrongRoom);
        }
        let mut next = self.clone();
        next.room = Some(index as u8);
        next.revision += 1;
        next.validate(actual_xp)?;
        Ok(next)
    }

    /// Trusted current-room actor death produces a staged XP change (never accepts an amount).
    /// Stale evidence is rejected even if a previous actor happens to have a receipt. A retry
    /// observed again at the current revision/current loaded map is successful no-op data only.
    pub fn plan_observed_death(
        &self,
        evidence: TrustedJob9TutorialDeath,
        actual_xp: OriginalLevelXp,
    ) -> Result<NativeJob9TutorialDeathPlan, NativeJob9TutorialXpError> {
        use NativeJob9TutorialXpError as E;
        self.verify_scope(evidence.scope, evidence.expected_revision)?;
        self.validate(actual_xp)?;
        let rooms = verified_rooms()?;
        let i = usize::from(self.room.ok_or(E::WrongRoom)?);
        let room = rooms.get(i).ok_or(E::WrongRoom)?;
        if room.map != evidence.map {
            return Err(E::WrongRoom);
        }
        let actor_index = room
            .enemies
            .iter()
            .position(|&actor| actor == evidence.actor)
            .ok_or(E::UnknownActor)?;
        let bit = 1_u16 << (before_room(rooms, i) + actor_index);
        if self.killed & bit != 0 {
            return Ok(NativeJob9TutorialDeathPlan {
                next: self.clone(),
                progression: None,
                completion: None,
            });
        }
        if self.is_complete() {
            return Err(E::AlreadyComplete);
        }
        let progression = actual_xp.plan_verified_amount(KILL_XP);
        let mut next = self.clone();
        next.killed |= bit;
        next.revision += 1;
        next.validate(progression.after)?;
        let completion = if next.is_complete() {
            Some(next.completion_candidate(progression.after)?)
        } else {
            None
        };
        Ok(NativeJob9TutorialDeathPlan {
            next,
            progression: Some(progression),
            completion,
        })
    }

    pub fn completion_candidate(
        &self,
        actual_xp: OriginalLevelXp,
    ) -> Result<NativeJob9TutorialCompletion, NativeJob9TutorialXpError> {
        self.validate(actual_xp)?;
        if !self.is_complete() {
            return Err(NativeJob9TutorialXpError::NotComplete);
        }
        Ok(NativeJob9TutorialCompletion {
            scope: self.scope,
            revision: self.revision,
        })
    }

    /// Original floor only after the complete supported route: no user-driven mid-run grant.
    /// Actual sixteen kills already produce 1248/Lv2, so C475 has zero XP delta.
    pub fn plan_c475_after_complete(
        &self,
        scope: NativeJob9TutorialScope,
        expected_revision: u64,
        actual_xp: OriginalLevelXp,
    ) -> Result<LevelProgressionPlan, NativeJob9TutorialXpError> {
        self.verify_scope(scope, expected_revision)?;
        self.completion_candidate(actual_xp)?;
        let floor =
            experience_for_level(2).map_err(|_| NativeJob9TutorialXpError::InvalidLedger)?;
        let remaining = if actual_xp.level() < 2 {
            floor.saturating_sub(actual_xp.total_exp())
        } else {
            0
        };
        Ok(actual_xp.plan_verified_amount(remaining))
    }

    /// J9T1 is an independent canonical witness, NOT NPL3 or a trusted persistence receipt.
    /// Layout: magic, realm/owner/role/run four LE u64, room cursor or ff, LE mask u16,
    /// deterministic local revision LE u64. No XP, gameplay flags, or unknown bytes embedded.
    pub fn encode_canonical(&self) -> [u8; NATIVE_JOB9_TUTORIAL_LEDGER_BYTES] {
        let mut bytes = [0_u8; NATIVE_JOB9_TUTORIAL_LEDGER_BYTES];
        bytes[..4].copy_from_slice(MAGIC);
        bytes[4..12].copy_from_slice(&self.scope.realm.get().to_le_bytes());
        bytes[12..20].copy_from_slice(&self.scope.owner.get().to_le_bytes());
        bytes[20..28].copy_from_slice(&self.scope.character.get().to_le_bytes());
        bytes[28..36].copy_from_slice(&self.scope.run.get().to_le_bytes());
        bytes[36] = self.room.unwrap_or(u8::MAX);
        bytes[37..39].copy_from_slice(&self.killed.to_le_bytes());
        bytes[39..47].copy_from_slice(&self.revision.to_le_bytes());
        bytes
    }

    /// Only validate bytes against independently known birth, current role XP and exact scope.
    /// No restart authority, migration or proof that these events actually occurred.
    pub fn decode_canonical(
        bytes: &[u8],
        expected_scope: NativeJob9TutorialScope,
        birth: &NativeFreshRoleProfile,
        actual_xp: OriginalLevelXp,
    ) -> Result<Self, NativeJob9TutorialXpError> {
        use NativeJob9TutorialXpError as E;
        check_birth(birth)?;
        if bytes.len() != NATIVE_JOB9_TUTORIAL_LEDGER_BYTES || &bytes[..4] != MAGIC {
            return Err(E::InvalidLedger);
        }
        let initial = Self {
            scope: expected_scope,
            room: None,
            killed: 0,
            revision: 0,
        }
        .encode_canonical();
        if bytes[4..36] != initial[4..36] {
            return Err(E::WrongScope);
        }
        let room = match bytes[36] {
            0..=6 => Some(bytes[36]),
            u8::MAX => None,
            _ => return Err(E::InvalidLedger),
        };
        let ledger = Self {
            scope: expected_scope,
            room,
            killed: u16::from_le_bytes(bytes[37..39].try_into().map_err(|_| E::InvalidLedger)?),
            revision: u64::from_le_bytes(bytes[39..47].try_into().map_err(|_| E::InvalidLedger)?),
        };
        ledger.validate(actual_xp)?;
        if ledger.encode_canonical().as_slice() != bytes {
            return Err(E::InvalidLedger);
        }
        Ok(ledger)
    }
}
