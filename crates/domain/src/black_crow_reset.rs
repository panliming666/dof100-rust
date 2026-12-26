//! Verified Weekly/Solo BlackCrow directed routes and pure trusted cooldown reset decision.
//! No payment, client packets, combat reports, cooldown mutation, actual rewards or persistence.
use crate::{AccountId, CharacterId};
use std::{collections::BTreeSet, num::NonZeroU64};

pub const BLACK_CROW_WEEKLY_DUNGEON: u32 = 100000521;
pub const BLACK_CROW_SOLO_DUNGEON: u32 = 100002663;
/// .NET DateTimeOffset ticks; exactly 1500 seconds. No rounding to displayed countdown.
pub const BLACK_CROW_LIMIT_TICKS: i64 = 15_000_000_000;

const CELLS: [(u8, u8); 30] = [
    (0, 1),
    (1, 1),
    (1, 0),
    (1, 2),
    (2, 0),
    (2, 1),
    (2, 2),
    (3, 0),
    (3, 1),
    (3, 2),
    (4, 0),
    (5, 0),
    (6, 0),
    (6, 2),
    (7, 0),
    (7, 2),
    (8, 0),
    (8, 1),
    (8, 2),
    (9, 1),
    (10, 0),
    (10, 1),
    (10, 2),
    (11, 0),
    (11, 2),
    (12, 0),
    (12, 2),
    (13, 0),
    (13, 1),
    (14, 1),
];
const EXITS: [&[usize]; 30] = [
    &[1, 2, 3],
    &[5],
    &[4],
    &[6, 9],
    &[7],
    &[8],
    &[9],
    &[10],
    &[11, 13],
    &[8],
    &[8],
    &[12],
    &[14],
    &[15, 18],
    &[16],
    &[18],
    &[17],
    &[19],
    &[17],
    &[21],
    &[23],
    &[20, 22],
    &[24, 26],
    &[25],
    &[26],
    &[27],
    &[28],
    &[28],
    &[29],
    &[],
];
const WEEKLY_MAPS: [[u32; 30]; 3] = [
    [
        100001852, 100001853, 100001884, 100001879, 100001878, 100001857, 100001890, 100001885,
        100001858, 100001859, 100001854, 100001886, 100001855, 100001860, 100001887, 100001891,
        100001856, 100001862, 100001861, 100001863, 100001888, 100001864, 100001867, 100001865,
        100001892, 100001889, 100001868, 100001866, 100001869, 100001870,
    ],
    [
        100002077, 100002078, 100002098, 100002097, 100002096, 100002082, 100002104, 100002099,
        100002083, 100002084, 100002079, 100002100, 100002080, 100002085, 100002101, 100002105,
        100002081, 100002087, 100002086, 100002088, 100002102, 100002089, 100002092, 100002090,
        100002106, 100002103, 100002093, 100002091, 100002094, 100002095,
    ],
    [
        100002112, 100002113, 100002133, 100002132, 100002131, 100002117, 100002139, 100002134,
        100002118, 100002119, 100002114, 100002135, 100002115, 100002120, 100002136, 100002140,
        100002116, 100002122, 100002121, 100002123, 100002137, 100002124, 100002127, 100002125,
        100002141, 100002138, 100002128, 100002126, 100002129, 100002130,
    ],
];
const SOLO_MAPS: [[u32; 30]; 3] = [
    [
        100003912, 100003913, 100003933, 100003932, 100003931, 100003917, 100003939, 100003934,
        100003918, 100003919, 100003914, 100003935, 100003915, 100003920, 100003936, 100003940,
        100003916, 100003922, 100003921, 100003923, 100003937, 100003924, 100003927, 100003925,
        100003941, 100003938, 100003928, 100003926, 100003929, 100003930,
    ],
    [
        100003947, 100003948, 100003968, 100003967, 100003966, 100003952, 100003974, 100003969,
        100003953, 100003954, 100003949, 100003970, 100003950, 100003955, 100003971, 100003975,
        100003951, 100003957, 100003956, 100003958, 100003972, 100003959, 100003962, 100003960,
        100003976, 100003973, 100003963, 100003961, 100003964, 100003965,
    ],
    [
        100003982, 100003983, 100004003, 100004002, 100004001, 100003987, 100004009, 100004004,
        100003988, 100003989, 100003984, 100004005, 100003985, 100003990, 100004006, 100004010,
        100003986, 100003992, 100003991, 100003993, 100004007, 100003994, 100003997, 100003995,
        100004011, 100004008, 100003998, 100003996, 100003999, 100004000,
    ],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlackCrowMode {
    WeeklyParty,
    Solo,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlackCrowRoute {
    mode: BlackCrowMode,
    maze: u8,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlackCrowResetError {
    UnsupportedMode,
    InvalidMaze,
    InvalidRoster,
    IncompleteAuthority,
    WrongRun,
    WrongOwner,
    StaleVersion,
    InvalidClock,
    Expired,
    MemberMismatch,
    NotActive,
    NotPaid,
    WrongRoom,
    NotLoaded,
    Dead,
    NotCleared,
    AlreadyUsed,
    RevisionOverflow,
}
impl BlackCrowRoute {
    /// Only actual mode0/521 and mode6/2663. Reject Guide, Squad, daily and unknown pairs.
    pub fn new(dungeon: u32, mode: u16, maze: u8) -> Result<Self, BlackCrowResetError> {
        let mode = match (dungeon, mode) {
            (BLACK_CROW_WEEKLY_DUNGEON, 0) => BlackCrowMode::WeeklyParty,
            (BLACK_CROW_SOLO_DUNGEON, 6) => BlackCrowMode::Solo,
            _ => return Err(BlackCrowResetError::UnsupportedMode),
        };
        if maze >= 3 {
            return Err(BlackCrowResetError::InvalidMaze);
        }
        Ok(Self { mode, maze })
    }
    pub fn mode(self) -> BlackCrowMode {
        self.mode
    }
    pub fn dungeon(self) -> u32 {
        match self.mode {
            BlackCrowMode::WeeklyParty => BLACK_CROW_WEEKLY_DUNGEON,
            BlackCrowMode::Solo => BLACK_CROW_SOLO_DUNGEON,
        }
    }
    pub fn native_mode(self) -> u16 {
        match self.mode {
            BlackCrowMode::WeeklyParty => 0,
            BlackCrowMode::Solo => 6,
        }
    }
    pub fn maze(self) -> u8 {
        self.maze
    }
    pub fn maps(self) -> &'static [u32; 30] {
        match self.mode {
            BlackCrowMode::WeeklyParty => &WEEKLY_MAPS[usize::from(self.maze)],
            BlackCrowMode::Solo => &SOLO_MAPS[usize::from(self.maze)],
        }
    }
    pub fn room_at(self, x: u8, y: u8) -> Option<u32> {
        CELLS
            .iter()
            .position(|&cell| cell == (x, y))
            .map(|i| self.maps()[i])
    }
    pub fn first_map(self) -> u32 {
        self.maps()[0]
    }
    pub fn boss_map(self) -> u32 {
        self.maps()[29]
    }
    pub fn reset_map(self) -> u32 {
        self.maps()[21]
    }
    /// Original directed warp/door relation, not proof of combat or actual travel.
    pub fn can_move(self, from: u32, x: u8, y: u8) -> bool {
        self.maps()
            .iter()
            .position(|&id| id == from)
            .is_some_and(|i| i != 29 && EXITS[i].iter().any(|&to| CELLS[to] == (x, y)))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BlackCrowRole {
    pub owner: AccountId,
    pub character: CharacterId,
}
/// Trusted host-local run ID, not a C1851 field or a player authentication token.
/// Party 0 is only the one-member fallback observed in the source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlackCrowRunKey {
    pub run: NonZeroU64,
    pub party: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlackCrowEvidenceCompleteness {
    Unknown,
    CompleteTrustedSyntheticRoster,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlackCrowEntryObservation {
    pub completeness: BlackCrowEvidenceCompleteness,
    pub key: BlackCrowRunKey,
    pub route: BlackCrowRoute,
    pub started_at_ticks: i64,
    pub members: Vec<BlackCrowRole>,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlackCrowPhase {
    Dungeon,
    Other,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlackCrowLoadedRoom {
    Unknown,
    TrustedLoaded { map: u32 },
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlackCrowRoomClear {
    UnknownOrNotCleared,
    TrustedCleared,
}
/// Current authoritative member observation after real host checks. No packet or caller-provided
/// bool alone proves payment, current selection, loading or combat; that integration is absent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlackCrowBattleMember {
    pub role: BlackCrowRole,
    pub key: BlackCrowRunKey,
    pub entry_dungeon: u32,
    pub mode: u16,
    pub special_kind: u8,
    pub phase: BlackCrowPhase,
    pub current_selected_owner: bool,
    pub paid_open: bool,
    pub entered_at_ticks: i64,
    pub settlement_started: bool,
    pub settlement_published: bool,
    pub map: u32,
    pub loaded_room: BlackCrowLoadedRoom,
    pub clear: BlackCrowRoomClear,
    pub dead: bool,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlackCrowResetObservation {
    pub completeness: BlackCrowEvidenceCompleteness,
    pub key: BlackCrowRunKey,
    pub expected_revision: u64,
    pub now_ticks: i64,
    pub members: Vec<BlackCrowBattleMember>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlackCrowResetDecision {
    pub key: BlackCrowRunKey,
    pub role: BlackCrowRole,
    pub map: u32,
    pub previous_revision: u64,
    pub next_revision: u64,
}
/// Volatile pure synthetic run model. The set records one decision per character in this
/// exact run, not an authorization to execute any cooldown, packet, payment or reward.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BlackCrowResetRun {
    route: BlackCrowRoute,
    key: BlackCrowRunKey,
    started_at_ticks: i64,
    members: BTreeSet<BlackCrowRole>,
    revision: u64,
    used: BTreeSet<CharacterId>,
}
impl BlackCrowResetRun {
    pub fn new_trusted(entry: BlackCrowEntryObservation) -> Result<Self, BlackCrowResetError> {
        use BlackCrowResetError as E;
        if entry.completeness != BlackCrowEvidenceCompleteness::CompleteTrustedSyntheticRoster {
            return Err(E::IncompleteAuthority);
        }
        let count = entry.members.len();
        if !(1..=4).contains(&count)
            || (entry.route.mode() == BlackCrowMode::Solo && count != 1)
            || (entry.key.party == 0 && count != 1)
        {
            return Err(E::InvalidRoster);
        }
        if entry.started_at_ticks < 0
            || entry
                .started_at_ticks
                .checked_add(BLACK_CROW_LIMIT_TICKS)
                .is_none()
        {
            return Err(E::InvalidClock);
        }
        let mut members = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for role in entry.members {
            // Native character ID uses the established nonzero u16 identity range.
            if role.character.get() > u64::from(u16::MAX)
                || !ids.insert(role.character)
                || !members.insert(role)
            {
                return Err(E::InvalidRoster);
            }
        }
        Ok(Self {
            route: entry.route,
            key: entry.key,
            started_at_ticks: entry.started_at_ticks,
            members,
            revision: entry.revision,
            used: BTreeSet::new(),
        })
    }
    pub fn route(&self) -> BlackCrowRoute {
        self.route
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn used_by(&self, role: BlackCrowRole) -> Result<bool, BlackCrowResetError> {
        if !self.members.contains(&role) {
            return Err(BlackCrowResetError::WrongOwner);
        }
        Ok(self.used.contains(&role.character))
    }

    /// Consume only this synthetic run's per-character decision. Failed observations never alter
    /// the set or version. Input scope is the closed, trusted, actually loaded scene subset.
    pub fn record_reset(
        &mut self,
        caller: BlackCrowRole,
        observation: &BlackCrowResetObservation,
    ) -> Result<BlackCrowResetDecision, BlackCrowResetError> {
        use BlackCrowResetError as E;
        if observation.completeness != BlackCrowEvidenceCompleteness::CompleteTrustedSyntheticRoster
        {
            return Err(E::IncompleteAuthority);
        }
        if observation.key != self.key {
            return Err(E::WrongRun);
        }
        if observation.expected_revision != self.revision {
            return Err(E::StaleVersion);
        }
        if !self.members.contains(&caller) {
            return Err(E::WrongOwner);
        }
        // A trusted sample must not predate entry; on ordinary samples match the original
        // strict upper boundary, not the rounded display countdown.
        let elapsed = observation
            .now_ticks
            .checked_sub(self.started_at_ticks)
            .ok_or(E::InvalidClock)?;
        if elapsed < 0 {
            return Err(E::InvalidClock);
        }
        if elapsed >= BLACK_CROW_LIMIT_TICKS {
            return Err(E::Expired);
        }
        if observation.members.len() != self.members.len() {
            return Err(E::MemberMismatch);
        }
        let mut seen = BTreeSet::new();
        let mut selected = None;
        let map = self.route.reset_map();
        for member in &observation.members {
            if !self.members.contains(&member.role) || !seen.insert(member.role) {
                return Err(E::MemberMismatch);
            }
            if member.key != self.key
                || member.entry_dungeon != self.route.dungeon()
                || member.mode != self.route.native_mode()
            {
                return Err(E::WrongRun);
            }
            if member.special_kind != 11
                || member.phase != BlackCrowPhase::Dungeon
                || !member.current_selected_owner
                || member.settlement_started
                || member.settlement_published
                || member.entered_at_ticks < self.started_at_ticks
                || member.entered_at_ticks > observation.now_ticks
            {
                return Err(E::NotActive);
            }
            if !member.paid_open {
                return Err(E::NotPaid);
            }
            if member.map != map {
                return Err(E::WrongRoom);
            }
            if member.role == caller {
                selected = Some(member);
            }
        }
        let member = selected.ok_or(E::MemberMismatch)?;
        if member.dead {
            return Err(E::Dead);
        }
        // Actual C# solo pre-clear exception requires own SpecialPeerReadyMap; party uses trusted
        // clear. This model only accepts already loaded caller scenes, not abnormal pre-load state.
        if member.loaded_room != (BlackCrowLoadedRoom::TrustedLoaded { map }) {
            return Err(E::NotLoaded);
        }
        if self.route.mode() == BlackCrowMode::WeeklyParty
            && member.clear != BlackCrowRoomClear::TrustedCleared
        {
            return Err(E::NotCleared);
        }
        if self.used.contains(&caller.character) {
            return Err(E::AlreadyUsed);
        }
        let next_revision = self.revision.checked_add(1).ok_or(E::RevisionOverflow)?;
        let decision = BlackCrowResetDecision {
            key: self.key,
            role: caller,
            map,
            previous_revision: self.revision,
            next_revision,
        };
        self.used.insert(caller.character);
        self.revision = next_revision;
        Ok(decision)
    }
}

/// Original CN100 Black Crow countdown display only, not the strict reset
/// deadline or an entry decision. C# 246b876 BlackCrowRun.cs b41f603c:
/// Clamp(Ceiling(1500 - elapsed.TotalSeconds), 0, 1500).
///
/// The synthetic observation is elapsed .NET ticks (100 ns), not a run
/// timestamp. Clamp before division to avoid overflow at either i64 extreme.
pub const fn black_crow_remaining_display_seconds(elapsed_ticks: i64) -> u32 {
    const TICKS_PER_SECOND: i64 = 10_000_000;
    let limit_seconds = (BLACK_CROW_LIMIT_TICKS / TICKS_PER_SECOND) as u32;
    if elapsed_ticks <= 0 {
        return limit_seconds;
    }
    if elapsed_ticks >= BLACK_CROW_LIMIT_TICKS {
        return 0;
    }
    // Ceiling(N - elapsed) = N - floor(elapsed) for integral N.
    limit_seconds - (elapsed_ticks / TICKS_PER_SECOND) as u32
}
