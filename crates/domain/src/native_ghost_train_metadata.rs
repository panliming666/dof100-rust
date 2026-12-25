//! Source-derived CN100 Ghost Train quest 3581 metadata only.
//! Original source: epic-quest-layouts.json.gz 91ea24f9 and
//! epic-quest-rooms.json.gz ef88fe9c, runtime room replacement
//! extended-quest-rooms.json 304a7bcd, SirocoQuestChain.cs b22cd251.

pub const QUEST: u16 = 3581;
pub const PREVIOUS_QUEST: u16 = 3580;
pub const MINIMUM_LEVEL: u8 = 73;
pub const DUNGEON: u32 = 91;
pub const MAZE: u8 = 0;
pub const FIRST_MAP: u32 = 70072;
pub const RAW_BOSS_MAP: u32 = 70077;
pub const RESOLVED_BOSS_MAP: u32 = 70078;
pub const RAW_TARGET_MAP: u32 = 0;
pub const HUNT_TEMPLATE: u32 = 70136;
pub const HUNT_COUNT: u16 = 1;
/// Source labels only, not cinematic execution or actor-removal instructions.
pub const ENDING_LAYER_CUE: u16 = 2447;
pub const ENDING_ACTOR_CUE: u16 = 2448;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GhostTrainRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

const fn room(map: u32, x: u8, layer: bool) -> GhostTrainRoom {
    GhostTrainRoom {
        map,
        x,
        y: 0,
        layer,
    }
}

const ROOMS: &[GhostTrainRoom] = &[
    room(70072, 0, false),
    room(70074, 1, false),
    room(70075, 2, false),
    room(70076, 3, false),
    room(70077, 4, false),
    room(70073, 0, true),
    room(70078, 4, true),
];

pub fn rooms() -> &'static [GhostTrainRoom] {
    ROOMS
}

pub fn room_at(x: u8, y: u8, layer: bool) -> Option<GhostTrainRoom> {
    ROOMS
        .iter()
        .find(|r| (r.x, r.y, r.layer) == (x, y, layer))
        .copied()
}

pub fn room_by_map(map: u32) -> Option<GhostTrainRoom> {
    ROOMS.iter().find(|r| r.map == map).copied()
}

/// Exact source row information for the two ending cells. An index or
/// enemy flag here describes source metadata, not an observed live actor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GhostTrainActorMetadata {
    pub placement: u16,
    pub template: u32,
    pub level: u8,
    /// Last three raw fields of the actual six-field room row.
    pub raw_tail: [u8; 3],
    pub enemy: bool,
    pub explicit_team: Option<u32>,
    pub explicit_native_index: Option<u32>,
}

const BASE_ACTORS: &[GhostTrainActorMetadata] = &[GhostTrainActorMetadata {
    placement: 414,
    template: HUNT_TEMPLATE,
    level: 76,
    raw_tail: [3, 0, 255],
    enemy: true,
    explicit_team: None,
    explicit_native_index: None,
}];

const LAYER_ACTORS: &[GhostTrainActorMetadata] = &[
    GhostTrainActorMetadata {
        placement: 415,
        template: HUNT_TEMPLATE,
        level: 76,
        raw_tail: [3, 0, 255],
        enemy: true,
        explicit_team: Some(100),
        explicit_native_index: None,
    },
    GhostTrainActorMetadata {
        placement: 416,
        template: 65478,
        level: 76,
        raw_tail: [0, 0, 255],
        enemy: false,
        explicit_team: Some(0),
        explicit_native_index: None,
    },
    GhostTrainActorMetadata {
        placement: 418,
        template: 10710,
        level: 76,
        raw_tail: [5, 0, 255],
        enemy: false,
        explicit_team: None,
        explicit_native_index: Some(0),
    },
];

/// No lookup of unknown or non-ending room actor data.
pub fn ending_room_actor_metadata(map: u32) -> Option<&'static [GhostTrainActorMetadata]> {
    match map {
        RAW_BOSS_MAP => Some(BASE_ACTORS),
        RESOLVED_BOSS_MAP => Some(LAYER_ACTORS),
        _ => None,
    }
}
