//! Original full-room clear objectives for nine exact ordinary scenarios.
//! The path order is the original door order, NOT the raw map table order.
//! No combat, generic route movement, network, database or rewards.
use crate::{AccountId, CharacterId};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FullClearRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
}

const fn room(map: u32, x: u8, y: u8) -> FullClearRoom {
    FullClearRoom { map, x, y }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FullClearRoute {
    pub quest: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub first: u32,
    pub target: u32,
    pub rooms: &'static [FullClearRoom],
}

static ROUTES: &[FullClearRoute] = &[
    FullClearRoute {
        quest: 3536,
        dungeon: 89,
        maze: 1,
        first: 92314,
        target: 92318,
        rooms: &[
            room(92314, 5, 1),
            room(92313, 4, 1),
            room(92317, 4, 2),
            room(92316, 3, 2),
            room(92315, 2, 2),
            room(92312, 2, 1),
            room(92311, 2, 0),
            room(92310, 1, 0),
            room(92318, 0, 0),
        ],
    },
    FullClearRoute {
        quest: 3543,
        dungeon: 83,
        maze: 4,
        first: 92370,
        target: 92380,
        rooms: &[
            room(92370, 0, 0),
            room(92371, 1, 0),
            room(92372, 2, 0),
            room(92373, 2, 1),
            room(92374, 2, 2),
            room(92375, 3, 2),
            room(92377, 4, 2),
            room(92376, 4, 1),
            room(92378, 5, 1),
            room(92379, 5, 2),
            room(92380, 5, 3),
        ],
    },
    FullClearRoute {
        quest: 3551,
        dungeon: 85,
        maze: 3,
        first: 92444,
        target: 92452,
        rooms: &[
            room(92444, 0, 1),
            room(92445, 1, 1),
            room(92449, 1, 0),
            room(92446, 2, 0),
            room(92447, 3, 0),
            room(92448, 4, 0),
            room(92450, 5, 0),
            room(92451, 5, 1),
            room(92452, 6, 1),
        ],
    },
    FullClearRoute {
        quest: 3552,
        dungeon: 85,
        maze: 4,
        first: 92453,
        target: 92461,
        rooms: &[
            room(92453, 0, 1),
            room(92454, 0, 2),
            room(92458, 1, 2),
            room(92455, 1, 1),
            room(92457, 1, 0),
            room(92456, 2, 0),
            room(92459, 3, 0),
            room(92460, 3, 1),
            room(92461, 3, 2),
        ],
    },
    FullClearRoute {
        quest: 3553,
        dungeon: 85,
        maze: 5,
        first: 92463,
        target: 92472,
        rooms: &[
            room(92463, 0, 0),
            room(92462, 1, 0),
            room(92465, 1, 1),
            room(92469, 1, 2),
            room(92464, 2, 2),
            room(92466, 3, 2),
            room(92468, 4, 2),
            room(92471, 5, 2),
            room(92470, 5, 1),
            room(92472, 6, 1),
        ],
    },
    FullClearRoute {
        quest: 3639,
        dungeon: 72,
        maze: 1,
        first: 91831,
        target: 91837,
        rooms: &[
            room(91831, 0, 1),
            room(91832, 1, 1),
            room(91833, 2, 1),
            room(91834, 3, 1),
            room(91835, 4, 1),
            room(91839, 5, 1),
            room(91838, 5, 0),
            room(91836, 4, 0),
            room(91837, 3, 0),
        ],
    },
    FullClearRoute {
        quest: 3666,
        dungeon: 76,
        maze: 2,
        first: 313051,
        target: 313059,
        rooms: &[
            room(313051, 0, 0),
            room(313058, 1, 0),
            room(313057, 1, 1),
            room(313056, 2, 1),
            room(313055, 2, 2),
            room(313053, 2, 3),
            room(313052, 1, 3),
            room(313054, 1, 4),
            room(313059, 0, 4),
        ],
    },
    FullClearRoute {
        quest: 3751,
        dungeon: 104,
        maze: 2,
        first: 76620,
        target: 76628,
        rooms: &[
            room(76620, 1, 0),
            room(76621, 1, 1),
            room(76622, 0, 1),
            room(76623, 0, 2),
            room(76624, 0, 3),
            room(76625, 1, 3),
            room(76626, 2, 3),
            room(76627, 3, 3),
            room(76628, 3, 2),
        ],
    },
    FullClearRoute {
        quest: 3876,
        dungeon: 195,
        maze: 2,
        first: 70540,
        target: 70548,
        rooms: &[
            room(70540, 3, 3),
            room(70541, 2, 3),
            room(70542, 1, 3),
            room(70543, 0, 3),
            room(70544, 0, 2),
            room(70545, 1, 2),
            room(70546, 2, 2),
            room(70547, 2, 1),
            room(70548, 2, 0),
        ],
    },
];

pub fn routes() -> &'static [FullClearRoute] {
    ROUTES
}

pub fn route(quest: u16, dungeon: u32, maze: u8) -> Option<&'static FullClearRoute> {
    routes()
        .iter()
        .find(|r| (r.quest, r.dungeon, r.maze) == (quest, dungeon, maze))
}

/// The future server must bind this identity to an actual original entrance
/// and selected role. It is an opaque internal identity, not packet data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FullClearEntry {
    pub account: AccountId,
    pub character: CharacterId,
    pub stamp: NonZeroU64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FullClearStage {
    Fighting,
    Started,
    Published,
}

/// Current server-validated ordinary, loaded story route and quest state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FullClearSnapshot {
    pub entry: FullClearEntry,
    pub quest: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub map: u32,
    pub current_player: bool,
    pub ordinary_story: bool,
    pub loaded: bool,
    /// Whether the target quest is still legitimately accepted.
    pub accepted: bool,
    /// Trusted persisted objective-ready flag, distinct from completed quest.
    pub ready: bool,
    pub stage: FullClearStage,
}

/// Verified native room-clear evidence from the actual combat/room service.
/// This represents the original StoryRoomCleared predicate (including a
/// legitimately empty loaded room); a client-provided map ID proves nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FullClearEvidence {
    pub entry: FullClearEntry,
    pub map: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FullClearError {
    UnknownRoute,
    NotCurrentPlayer,
    NotOrdinaryStory,
    RoomNotLoaded,
    UnknownRoom,
    NoSuchCell,
    WrongStage,
    NotAdjacent,
    CurrentRoomUncleared,
    NotTerminal,
    MissingClear,
    QuestNotAccepted,
    AlreadyReady,
    ReadyNotSaved,
    EntryAlreadySettled,
}

fn current(
    snapshot: FullClearSnapshot,
) -> Result<(&'static FullClearRoute, usize), FullClearError> {
    if !snapshot.current_player {
        return Err(FullClearError::NotCurrentPlayer);
    }
    if !snapshot.ordinary_story {
        return Err(FullClearError::NotOrdinaryStory);
    }
    if !snapshot.loaded {
        return Err(FullClearError::RoomNotLoaded);
    }
    let route = route(snapshot.quest, snapshot.dungeon, snapshot.maze)
        .ok_or(FullClearError::UnknownRoute)?;
    let position = route
        .rooms
        .iter()
        .position(|r| r.map == snapshot.map)
        .ok_or(FullClearError::UnknownRoom)?;
    Ok((route, position))
}

fn cleared(snapshot: FullClearSnapshot, map: u32, evidence: &[FullClearEvidence]) -> bool {
    evidence
        .iter()
        .any(|e| e.entry == snapshot.entry && e.map == map)
}

/// The route's ordinary-cell branch: only the previous or next native
/// room in original door order is allowed, after clearing the current room.
/// No route transition is executed; the caller owns actual C45 and loading.
pub fn plan_move_to_cell(
    snapshot: FullClearSnapshot,
    x: u8,
    y: u8,
    evidence: &[FullClearEvidence],
) -> Result<FullClearRoom, FullClearError> {
    let (route, from) = current(snapshot)?;
    if snapshot.stage != FullClearStage::Fighting {
        return Err(FullClearError::WrongStage);
    }
    let to = route
        .rooms
        .iter()
        .position(|r| (r.x, r.y) == (x, y))
        .ok_or(FullClearError::NoSuchCell)?;
    if from.abs_diff(to) != 1 {
        return Err(FullClearError::NotAdjacent);
    }
    if !cleared(snapshot, snapshot.map, evidence) {
        return Err(FullClearError::CurrentRoomUncleared);
    }
    Ok(route.rooms[to])
}

/// No room can be replaced by duplicates, foreign-run or foreign-map proof.
pub fn missing_rooms(
    snapshot: FullClearSnapshot,
    evidence: &[FullClearEvidence],
) -> Result<usize, FullClearError> {
    let (route, _) = current(snapshot)?;
    Ok(route
        .rooms
        .iter()
        .filter(|room| !cleared(snapshot, room.map, evidence))
        .count())
}

fn terminal_and_full(
    snapshot: FullClearSnapshot,
    evidence: &[FullClearEvidence],
) -> Result<(), FullClearError> {
    let (route, _) = current(snapshot)?;
    if snapshot.map != route.target {
        return Err(FullClearError::NotTerminal);
    }
    if missing_rooms(snapshot, evidence)? > 0 {
        return Err(FullClearError::MissingClear);
    }
    Ok(())
}

/// Propose only the native objective-ready flag, never a completed quest.
/// A successfully persisted flag is required by the actual settlement gate.
pub fn plan_ready(
    snapshot: FullClearSnapshot,
    evidence: &[FullClearEvidence],
) -> Result<u16, FullClearError> {
    terminal_and_full(snapshot, evidence)?;
    if snapshot.stage != FullClearStage::Fighting {
        return Err(FullClearError::WrongStage);
    }
    if !snapshot.accepted {
        return Err(FullClearError::QuestNotAccepted);
    }
    if snapshot.ready {
        return Err(FullClearError::AlreadyReady);
    }
    Ok(snapshot.quest)
}

fn ready_and_full(
    snapshot: FullClearSnapshot,
    evidence: &[FullClearEvidence],
) -> Result<(), FullClearError> {
    terminal_and_full(snapshot, evidence)?;
    if !snapshot.ready {
        return Err(FullClearError::ReadyNotSaved);
    }
    Ok(())
}

/// Propose normal settlement start after all rooms and the original ready flag.
pub fn plan_settlement_start(
    snapshot: FullClearSnapshot,
    evidence: &[FullClearEvidence],
) -> Result<FullClearEntry, FullClearError> {
    ready_and_full(snapshot, evidence)?;
    if snapshot.stage != FullClearStage::Fighting {
        return Err(FullClearError::WrongStage);
    }
    Ok(snapshot.entry)
}

/// The persisted clear key must be committed atomically with actual original
/// rewards/progression by the real server. The result is only a proposal.
pub fn plan_settlement_commit(
    snapshot: FullClearSnapshot,
    evidence: &[FullClearEvidence],
    last_receipt: Option<FullClearEntry>,
) -> Result<FullClearEntry, FullClearError> {
    ready_and_full(snapshot, evidence)?;
    if snapshot.stage != FullClearStage::Started {
        return Err(FullClearError::WrongStage);
    }
    if last_receipt == Some(snapshot.entry) {
        return Err(FullClearError::EntryAlreadySettled);
    }
    Ok(snapshot.entry)
}
