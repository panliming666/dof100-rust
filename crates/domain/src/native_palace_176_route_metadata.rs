//! Static CN100 dungeon 100000176 variants from PalaceAndMines.Pvf.cs (63a9719e).
//! All four source table rows have maze zero and identical endpoints.
//! The row ordinal is a source reference, not a client maze or random draw.

pub const PALACE_176_SOURCE_DUNGEON: u32 = 100000176;
pub const PALACE_176_SOURCE_ORDINALS: [u8; 4] = [0, 1, 2, 3];
pub const PALACE_176_SOURCE_DOOR_ROW: &str = "BBFFFFFFFFFFEE";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace176SourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace176SourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub source_ordinal: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: [Palace176SourceRoom; 7],
}

const MAP_ROWS: [[u32; 7]; 4] = [
    [
        100000356, 100000357, 100000359, 100000361, 100000362, 100000363, 100000364,
    ],
    [
        100000356, 100000459, 100000461, 100000463, 100000464, 100000465, 100000364,
    ],
    [
        100000356, 100000466, 100000468, 100000470, 100000471, 100000472, 100000364,
    ],
    [
        100000356, 100000473, 100000475, 100000477, 100000478, 100000479, 100000364,
    ],
];

const fn room(map: u32, x: u8) -> Palace176SourceRoom {
    Palace176SourceRoom {
        map,
        x,
        y: 0,
        layer: false,
    }
}

/// Describes an explicitly identified original table row. Unknown variants
/// fail closed; no live access, door operation or movement is authorized.
pub const fn palace_176_source_layout(
    dungeon: u32,
    maze: u8,
    source_ordinal: u8,
) -> Option<Palace176SourceLayout> {
    if dungeon != PALACE_176_SOURCE_DUNGEON || maze != 0 || source_ordinal > 3 {
        return None;
    }
    let maps = MAP_ROWS[source_ordinal as usize];
    Some(Palace176SourceLayout {
        dungeon,
        maze,
        source_ordinal,
        start: maps[0],
        end: maps[6],
        rooms: [
            room(maps[0], 0),
            room(maps[1], 1),
            room(maps[2], 2),
            room(maps[3], 3),
            room(maps[4], 4),
            room(maps[5], 5),
            room(maps[6], 6),
        ],
    })
}

impl Palace176SourceLayout {
    pub fn source_room(&self, map: u32) -> Option<Palace176SourceRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }

    /// Raw source door characters only, not opened doors or move rules.
    pub const fn raw_door_row(self) -> &'static str {
        PALACE_176_SOURCE_DOOR_ROW
    }
}
