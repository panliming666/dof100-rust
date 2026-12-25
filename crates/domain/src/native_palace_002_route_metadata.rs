//! Static CN100 Palace dungeon 100000002 source layouts.
//! Original PalaceAndMines.Pvf.cs (63a9719e). No live door or move policy.

pub const PALACE_002_SOURCE_DUNGEON: u32 = 100000002;
pub const PALACE_002_SOURCE_MAZES: [u8; 4] = [0, 1, 2, 3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace002SourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace002SourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: &'static [Palace002SourceRoom],
    /// Raw source rows (two characters per grid cell), not open doors.
    pub raw_door_rows: &'static [&'static str],
}

const fn room(map: u32, x: u8, y: u8) -> Palace002SourceRoom {
    Palace002SourceRoom {
        map,
        x,
        y,
        layer: false,
    }
}

static ROOMS_0: [Palace002SourceRoom; 11] = [
    room(100000030, 1, 0),
    room(100000029, 0, 0),
    room(100000031, 2, 0),
    room(100000038, 0, 1),
    room(100000040, 2, 1),
    room(100000035, 0, 2),
    room(100000036, 1, 2),
    room(100000037, 2, 2),
    room(100000041, 0, 3),
    room(100000042, 1, 3),
    room(100000043, 2, 3),
];
const DOORS_0: &[&str] = &["JJFFMM", "KKAAKK", "LLFFOO", "DDFFGG"];

static ROOMS_1: [Palace002SourceRoom; 11] = [
    room(100000057, 1, 3),
    room(100000044, 0, 0),
    room(100000045, 1, 0),
    room(100000046, 2, 0),
    room(100000050, 0, 1),
    room(100000051, 1, 1),
    room(100000052, 2, 1),
    room(100000047, 0, 2),
    room(100000049, 2, 2),
    room(100000056, 0, 3),
    room(100000058, 2, 3),
];
const DOORS_1: &[&str] = &["JJFFMM", "LLFFOO", "KKAAKK", "DDFFGG"];

static ROOMS_2: [Palace002SourceRoom; 9] = [
    room(100000066, 1, 2),
    room(100000059, 0, 0),
    room(100000060, 1, 0),
    room(100000062, 2, 0),
    room(100000063, 0, 1),
    room(100000064, 1, 1),
    room(100000065, 2, 1),
    room(100000068, 2, 2),
    room(100000069, 3, 2),
];
const DOORS_2: &[&str] = &["JJNNMMAA", "DDOOKKAA", "AACCDDEE"];

static ROOMS_3: [Palace002SourceRoom; 9] = [
    room(100000077, 2, 0),
    room(100000074, 0, 0),
    room(100000075, 1, 0),
    room(100000078, 1, 1),
    room(100000079, 2, 1),
    room(100000080, 3, 1),
    room(100000081, 1, 2),
    room(100000083, 2, 2),
    room(100000084, 3, 2),
];
const DOORS_3: &[&str] = &["BBMMIIAA", "AAKKLLMM", "AADDHHGG"];

/// Explicit source maze lookup; no random selection or entry authorization.
pub const fn palace_002_source_layout(dungeon: u32, maze: u8) -> Option<Palace002SourceLayout> {
    if dungeon != PALACE_002_SOURCE_DUNGEON {
        return None;
    }
    let (start, end, rooms, raw_door_rows): (u32, u32, &[Palace002SourceRoom], &[&str]) = match maze
    {
        0 => (100000030, 100000042, &ROOMS_0, DOORS_0),
        1 => (100000057, 100000045, &ROOMS_1, DOORS_1),
        2 => (100000066, 100000069, &ROOMS_2, DOORS_2),
        3 => (100000077, 100000074, &ROOMS_3, DOORS_3),
        _ => return None,
    };
    Some(Palace002SourceLayout {
        dungeon,
        maze,
        start,
        end,
        rooms,
        raw_door_rows,
    })
}

impl Palace002SourceLayout {
    pub fn source_room(&self, map: u32) -> Option<Palace002SourceRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }

    /// Static source cell membership; holes are not synthesized from
    /// the raw rows and do not become usable rooms.
    pub fn source_room_at(&self, x: u8, y: u8) -> Option<Palace002SourceRoom> {
        self.rooms
            .iter()
            .copied()
            .find(|room| (room.x, room.y) == (x, y))
    }
}
