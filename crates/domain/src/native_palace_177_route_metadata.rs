//! Static CN100 dungeon 100000177 from PalaceAndMines.Pvf.cs (63a9719e).
//! The terminal room is source row two, not the last array element.

pub const PALACE_177_SOURCE_DUNGEON: u32 = 100000177;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace177SourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace177SourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: &'static [Palace177SourceRoom],
    /// Raw source rows only; not dynamic doors or movement authority.
    pub raw_door_rows: &'static [&'static str],
}

const fn room(map: u32, x: u8, y: u8) -> Palace177SourceRoom {
    Palace177SourceRoom {
        map,
        x,
        y,
        layer: false,
    }
}

static ROOMS: [Palace177SourceRoom; 11] = [
    room(100000384, 0, 1),
    room(100000383, 5, 0),
    room(100000385, 1, 1),
    room(100000386, 2, 1),
    room(100000387, 3, 1),
    room(100000388, 4, 1),
    room(100000389, 5, 1),
    room(100000390, 1, 2),
    room(100000391, 2, 2),
    room(100000392, 3, 2),
    room(100000393, 4, 2),
];

const RAW_DOORS: &[&str] = &["AAAAAAAAAAII", "BBNNNNNNNNGG", "AADDHHHHGGAA"];

/// Exact source layout lookup only; no entry or live move permission.
pub const fn palace_177_source_layout(dungeon: u32, maze: u8) -> Option<Palace177SourceLayout> {
    if dungeon != PALACE_177_SOURCE_DUNGEON || maze != 0 {
        return None;
    }
    Some(Palace177SourceLayout {
        dungeon,
        maze,
        start: 100000384,
        end: 100000383,
        rooms: &ROOMS,
        raw_door_rows: RAW_DOORS,
    })
}

impl Palace177SourceLayout {
    pub fn source_room(&self, map: u32) -> Option<Palace177SourceRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }

    pub fn source_room_at(&self, x: u8, y: u8) -> Option<Palace177SourceRoom> {
        self.rooms
            .iter()
            .copied()
            .find(|room| (room.x, room.y) == (x, y))
    }
}
