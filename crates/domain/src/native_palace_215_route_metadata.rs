//! Static CN100 dungeon 100000215 from PalaceAndMines.Pvf.cs (63a9719e).
//! Four distinct source rows share maze zero, endpoints, and raw door data.
//! The source row ordinal is descriptive, not a runtime draw or client maze.

pub const PALACE_215_SOURCE_DUNGEON: u32 = 100000215;
pub const PALACE_215_SOURCE_ORDINALS: [u8; 4] = [0, 1, 2, 3];
pub const PALACE_215_SOURCE_DOOR_ROW: &str = "BBFFFFFFFFFFFFFFEE";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace215SourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace215SourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub source_ordinal: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: [Palace215SourceRoom; 9],
}

const MAP_ROWS: [[u32; 9]; 4] = [
    [
        100000622, 100000623, 100000624, 100000625, 100000626, 100000627, 100000628, 100000629,
        100000651,
    ],
    [
        100000622, 100000630, 100000631, 100000632, 100000633, 100000634, 100000635, 100000636,
        100000651,
    ],
    [
        100000622, 100000637, 100000638, 100000639, 100000640, 100000641, 100000642, 100000643,
        100000651,
    ],
    [
        100000622, 100000644, 100000645, 100000646, 100000647, 100000648, 100000649, 100000650,
        100000651,
    ],
];

const fn room(map: u32, x: u8) -> Palace215SourceRoom {
    Palace215SourceRoom {
        map,
        x,
        y: 0,
        layer: false,
    }
}

/// Explicit source row only; no random choice or door/entry/move permission.
pub const fn palace_215_source_layout(
    dungeon: u32,
    maze: u8,
    source_ordinal: u8,
) -> Option<Palace215SourceLayout> {
    if dungeon != PALACE_215_SOURCE_DUNGEON || maze != 0 || source_ordinal > 3 {
        return None;
    }
    let maps = MAP_ROWS[source_ordinal as usize];
    Some(Palace215SourceLayout {
        dungeon,
        maze,
        source_ordinal,
        start: maps[0],
        end: maps[8],
        rooms: [
            room(maps[0], 0),
            room(maps[1], 1),
            room(maps[2], 2),
            room(maps[3], 3),
            room(maps[4], 4),
            room(maps[5], 5),
            room(maps[6], 6),
            room(maps[7], 7),
            room(maps[8], 8),
        ],
    })
}

impl Palace215SourceLayout {
    pub fn source_room(&self, map: u32) -> Option<Palace215SourceRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }

    /// Raw source character sequence only, not an opened door.
    pub const fn raw_door_row(self) -> &'static str {
        PALACE_215_SOURCE_DOOR_ROW
    }
}
