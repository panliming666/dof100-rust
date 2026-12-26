//! Verified native scenario terminal rooms and same-cell layer visits.
//! No combat, ordinary door movement, item/EXP awards, or database mutations.
use crate::{AccountId, CharacterId};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub is_layer: bool,
}

const fn room(map: u32, x: u8, y: u8, is_layer: bool) -> StoryRoom {
    StoryRoom {
        map,
        x,
        y,
        is_layer,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryActor {
    pub placement: u16,
    pub monster: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryRoute {
    pub quest: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub first: u32,
    pub opening_boss: u32,
    pub terminal: u32,
    pub rooms: &'static [StoryRoom],
    pub opening_enemy: StoryActor,
    pub terminal_enemy: StoryActor,
}

static NOIRE_FERRA: StoryRoute = StoryRoute {
    quest: 3275,
    dungeon: 239,
    maze: 2,
    first: 70162,
    opening_boss: 70168,
    terminal: 70171,
    rooms: &[
        room(70162, 0, 1, false),
        room(70163, 1, 1, false),
        room(70164, 2, 1, false),
        room(70165, 3, 1, false),
        room(70166, 3, 0, false),
        room(70167, 4, 0, false),
        room(70168, 5, 0, false),
        room(70171, 5, 0, true),
    ],
    opening_enemy: StoryActor {
        placement: 436,
        monster: 70150,
    },
    terminal_enemy: StoryActor {
        placement: 437,
        monster: 70150,
    },
};

static GHOST_TRAIN: StoryRoute = StoryRoute {
    quest: 3581,
    dungeon: 91,
    maze: 0,
    first: 70072,
    opening_boss: 70077,
    terminal: 70078,
    rooms: &[
        room(70072, 0, 0, false),
        room(70074, 1, 0, false),
        room(70075, 2, 0, false),
        room(70076, 3, 0, false),
        room(70077, 4, 0, false),
        room(70073, 0, 0, true),
        room(70078, 4, 0, true),
    ],
    opening_enemy: StoryActor {
        placement: 414,
        monster: 70136,
    },
    terminal_enemy: StoryActor {
        placement: 415,
        monster: 70136,
    },
};

/// These two exact original routes have one enemy in their terminal layer;
/// neither their opening boss nor scene actors are settlement evidence.
pub fn route(quest: u16, dungeon: u32, maze: u8) -> Option<&'static StoryRoute> {
    match (quest, dungeon, maze) {
        (3275, 239, 2) => Some(&NOIRE_FERRA),
        (3581, 91, 0) => Some(&GHOST_TRAIN),
        _ => None,
    }
}

impl StoryRoute {
    pub fn room(&self, map: u32) -> Option<StoryRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }
}

/// Opaque server entry identity. The caller maps its actual C16 entry and
/// selected character to this identity; it is not a field decoded from C39.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryEntry {
    pub account: AccountId,
    pub character: CharacterId,
    pub stamp: NonZeroU64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RoomPhase {
    Loading,
    Loaded,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettlementStage {
    Fighting,
    Started,
    Published,
}

/// Trusted snapshot of the actual current route and previously verified
/// player/ordinary-run authority, not a deserialized client request.
/// The source service must validate selection ownership and route admission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StorySnapshot {
    pub entry: StoryEntry,
    pub quest: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub map: u32,
    pub phase: RoomPhase,
    pub settlement: SettlementStage,
    pub current_player: bool,
    pub ordinary_story: bool,
}

/// Evidence recorded by the actual server death path for a current entry.
/// The caller must validate the full native death report, loaded actor,
/// phase, hostile placement and replay before creating this evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedStoryDeath {
    pub entry: StoryEntry,
    pub map: u32,
    pub actor: StoryActor,
}

/// Only a genuine successful room load can establish a base-room cache.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LoadedStoryBase {
    pub entry: StoryEntry,
    pub room: StoryRoom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LayerTransition {
    EnterLayer,
    ReturnToBase,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VisitPayload {
    Full,
    Revisit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LayerVisit {
    pub target: StoryRoom,
    pub transition: LayerTransition,
    pub payload: VisitPayload,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StoryError {
    UnsupportedRoute,
    NotCurrentPlayer,
    NotOrdinaryStory,
    RoomNotLoaded,
    WrongRoom,
    WrongCell,
    NoLayer,
    MissingTerminalDeath,
    WrongSettlementStage,
    EntryAlreadySettled,
}

fn current_route(snapshot: StorySnapshot) -> Result<&'static StoryRoute, StoryError> {
    if !snapshot.current_player {
        return Err(StoryError::NotCurrentPlayer);
    }
    if !snapshot.ordinary_story {
        return Err(StoryError::NotOrdinaryStory);
    }
    if snapshot.phase != RoomPhase::Loaded {
        return Err(StoryError::RoomNotLoaded);
    }
    route(snapshot.quest, snapshot.dungeon, snapshot.maze).ok_or(StoryError::UnsupportedRoute)
}

/// Same-cell layer branch only, as in the verified original C45 transition.
/// The ordinary door/path branch is deliberately absent. Entering a layer
/// always loads the full map. A return reuses its base only after actual C37
/// completed that exact base load in the same entry. Never alter cache state.
pub fn plan_layer_visit(
    snapshot: StorySnapshot,
    x: u8,
    y: u8,
    loaded_base: Option<LoadedStoryBase>,
) -> Result<LayerVisit, StoryError> {
    let route = current_route(snapshot)?;
    let here = route.room(snapshot.map).ok_or(StoryError::WrongRoom)?;
    if (here.x, here.y) != (x, y) {
        return Err(StoryError::WrongCell);
    }
    let target = route
        .rooms
        .iter()
        .copied()
        .find(|room| (room.x, room.y) == (x, y) && room.is_layer != here.is_layer)
        .ok_or(StoryError::NoLayer)?;
    let transition = if target.is_layer {
        LayerTransition::EnterLayer
    } else {
        LayerTransition::ReturnToBase
    };
    let payload = if !target.is_layer
        && loaded_base.is_some_and(|loaded| loaded.entry == snapshot.entry && loaded.room == target)
    {
        VisitPayload::Revisit
    } else {
        VisitPayload::Full
    };
    Ok(LayerVisit {
        target,
        transition,
        payload,
    })
}

fn exact_terminal(
    snapshot: StorySnapshot,
    deaths: &[VerifiedStoryDeath],
) -> Result<(), StoryError> {
    let route = current_route(snapshot)?;
    if snapshot.map != route.terminal {
        return Err(StoryError::WrongRoom);
    }
    if !deaths.iter().any(|death| {
        death.entry == snapshot.entry
            && death.map == snapshot.map
            && death.actor == route.terminal_enemy
    }) {
        return Err(StoryError::MissingTerminalDeath);
    }
    Ok(())
}

/// Propose the once-only transition to the normal settlement-started state.
/// The caller must atomically publish the result of the verified combat event.
pub fn plan_settlement_start(
    snapshot: StorySnapshot,
    deaths: &[VerifiedStoryDeath],
) -> Result<StoryEntry, StoryError> {
    exact_terminal(snapshot, deaths)?;
    if snapshot.settlement != SettlementStage::Fighting {
        return Err(StoryError::WrongSettlementStage);
    }
    Ok(snapshot.entry)
}

/// Same terminal evidence is mandatory for C46-like durable settlement.
/// Receipt is only a proposed replay key, not a saved clear, reward, or ACK.
/// Persist all actual original quest/clear/loot changes with that key in one
/// transaction before considering the clear published.
pub fn plan_settlement_commit(
    snapshot: StorySnapshot,
    deaths: &[VerifiedStoryDeath],
    last_receipt: Option<StoryEntry>,
) -> Result<StoryEntry, StoryError> {
    exact_terminal(snapshot, deaths)?;
    if snapshot.settlement != SettlementStage::Started {
        return Err(StoryError::WrongSettlementStage);
    }
    if last_receipt == Some(snapshot.entry) {
        return Err(StoryError::EntryAlreadySettled);
    }
    Ok(snapshot.entry)
}

/// Original raw grid-cell number from a complete synthetic character grid.
/// C# StoryRouteDoors.Pvf.cs 79031d18 L714-715: known out-of-range
/// coordinates return 0; in-range cells are the original letter minus A.
/// Only the source alphabet A..P is accepted. Unknown or invalid grids
/// are not interpreted as empty. No door semantics or movement rule.
pub fn raw_story_grid_cell(grid: Option<&[&str]>, x: u8, y: u8) -> Option<u8> {
    let rows = grid?;
    if rows
        .iter()
        .any(|row| !row.bytes().all(|byte| (b'A'..=b'P').contains(&byte)))
    {
        return None;
    }
    Some(
        rows.get(usize::from(y))
            .and_then(|row| row.as_bytes().get(usize::from(x)))
            .map_or(0, |&byte| byte - b'A'),
    )
}
