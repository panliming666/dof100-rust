//! Original 3145 ordinary scenario metadata, separate from the tutorial.
//! This closed catalog does not establish a paid entry, actor death, clear, or reward.
use crate::native_story::{RoomPhase, StoryEntry};

pub const QUEST: u16 = 3145;
pub const DUNGEON: u32 = 3;
pub const MAZE: u8 = 1;
pub const FIRST_MAP: u32 = 76121;
pub const TARGET_MAP: u32 = 76126;
pub const GATE_TOWN: u32 = 38;
pub const GATE_AREA: u32 = 2;
pub const GATE_ID: u32 = 2;
pub const MIN_LEVEL: u8 = 1;
pub const FIXED_DIFFICULTY: u8 = 0;
/// Original Door.StartCost metadata, not a debit receipt.
pub const START_COST: u8 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Actor {
    pub placement: u16,
    pub template: u32,
    pub level: u8,
    /// Explicit original ExtendedRoom.Teams entry, if any.
    pub team_override: Option<u32>,
    pub hostile: bool,
    pub boss: bool,
}

const fn enemy(placement: u16, template: u32, level: u8) -> Actor {
    Actor {
        placement,
        template,
        level,
        team_override: None,
        hostile: true,
        boss: false,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Room {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub actors: &'static [Actor],
}

static ROOMS: &[Room] = &[
    Room {
        map: 76121,
        x: 0,
        y: 1,
        actors: &[
            enemy(402, 1, 3),
            enemy(403, 1, 3),
            enemy(404, 1, 3),
            enemy(405, 1, 3),
        ],
    },
    Room {
        map: 76122,
        x: 1,
        y: 1,
        actors: &[
            enemy(406, 1, 3),
            enemy(407, 1, 3),
            enemy(408, 1, 3),
            enemy(409, 1, 3),
            enemy(410, 2, 3),
        ],
    },
    Room {
        map: 76123,
        x: 2,
        y: 1,
        actors: &[
            enemy(411, 1, 3),
            enemy(412, 1, 3),
            enemy(413, 1, 3),
            enemy(414, 2, 3),
            enemy(415, 2, 3),
            enemy(416, 2, 3),
            enemy(417, 1, 3),
        ],
    },
    Room {
        map: 76124,
        x: 2,
        y: 0,
        actors: &[
            enemy(418, 1, 3),
            enemy(419, 11, 3),
            enemy(420, 1, 3),
            enemy(421, 1, 3),
            enemy(422, 1, 3),
        ],
    },
    Room {
        map: 76125,
        x: 3,
        y: 0,
        actors: &[
            enemy(423, 11, 3),
            enemy(424, 2, 3),
            enemy(425, 2, 3),
            enemy(426, 11, 3),
            enemy(427, 1, 5),
            enemy(428, 2, 3),
        ],
    },
    Room {
        map: 76126,
        x: 4,
        y: 0,
        actors: &[
            Actor {
                placement: 429,
                template: 107000903,
                level: 3,
                team_override: Some(100),
                hostile: true,
                boss: true,
            },
            Actor {
                placement: 430,
                template: 107000906,
                level: 3,
                team_override: Some(0),
                hostile: false,
                boss: false,
            },
        ],
    },
];

pub fn route(quest: u16, dungeon: u32, maze: u8) -> Option<&'static [Room]> {
    ((quest, dungeon, maze) == (QUEST, DUNGEON, MAZE)).then_some(ROOMS)
}

pub fn room(quest: u16, dungeon: u32, maze: u8, map: u32) -> Option<&'static Room> {
    route(quest, dungeon, maze)?.iter().find(|r| r.map == map)
}

/// Adjacent cells in the verified ordered layout. Not proof of an open door
/// or permission to move there in an actual combat session.
pub fn adjacent_cells(from: u32, to: u32) -> bool {
    ROOMS.windows(2).any(|pair| {
        (pair[0].map == from && pair[1].map == to) || (pair[0].map == to && pair[1].map == from)
    })
}

/// Observed native entry facts; only an existing original admission service
/// may attest the selected character, quest eligibility and paid entry.
/// No arbitrary request may be treated as a trusted observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CurrentRoomObservation {
    pub entry: StoryEntry,
    pub quest: u16,
    pub dungeon: u32,
    pub maze: u8,
    pub map: u32,
    pub phase: RoomPhase,
    pub selected: bool,
    pub ordinary_story: bool,
    pub active_eligible_quest: bool,
    pub completed_quest: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorObservation {
    pub entry: StoryEntry,
    pub map: u32,
    pub placement: u16,
    pub template: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservationError {
    WrongEntry,
    RouteMismatch,
    Ineligible,
    NotLoaded,
    WrongMap,
    UnknownActor,
    NonHostile,
    WrongTemplate,
}

/// Validate the source membership of a current loaded hostile placement.
/// Even successful membership is not a death or a durable combat event.
pub fn hostile_membership(
    current: CurrentRoomObservation,
    observed: ActorObservation,
) -> Result<Actor, ObservationError> {
    use ObservationError as E;
    if current.entry != observed.entry {
        return Err(E::WrongEntry);
    }
    if route(current.quest, current.dungeon, current.maze).is_none() {
        return Err(E::RouteMismatch);
    }
    if !current.selected
        || !current.ordinary_story
        || !current.active_eligible_quest
        || current.completed_quest
    {
        return Err(E::Ineligible);
    }
    if current.phase != RoomPhase::Loaded {
        return Err(E::NotLoaded);
    }
    if current.map != observed.map {
        return Err(E::WrongMap);
    }
    let current_room =
        room(current.quest, current.dungeon, current.maze, current.map).ok_or(E::WrongMap)?;
    let actor = current_room
        .actors
        .iter()
        .find(|a| a.placement == observed.placement)
        .ok_or(E::UnknownActor)?;
    if !actor.hostile {
        return Err(E::NonHostile);
    }
    if actor.template != observed.template {
        return Err(E::WrongTemplate);
    }
    Ok(*actor)
}
