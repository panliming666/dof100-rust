//! Static current CN100 end-rift dungeon 100002512 source layouts.
//! Original WatcherDungeons.Pvf.cs (a8b59da7): eight maze variants.
//! No weight/draw, entry, movement, pursuit, combat or settlement.

pub const END_RIFT_SOURCE_DUNGEON: u32 = 100002512;
pub const END_RIFT_SOURCE_MAZES: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EndRiftSourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EndRiftSourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: [EndRiftSourceRoom; 11],
}

const COORDINATES: [[(u8, u8); 11]; 2] = [
    [
        (0, 1),
        (1, 0),
        (2, 0),
        (3, 0),
        (1, 1),
        (2, 1),
        (3, 1),
        (1, 2),
        (2, 2),
        (3, 2),
        (4, 1),
    ],
    [
        (1, 0),
        (0, 1),
        (1, 1),
        (2, 1),
        (0, 2),
        (1, 2),
        (2, 2),
        (0, 3),
        (1, 3),
        (2, 3),
        (1, 4),
    ],
];

const MAPS: [[u32; 11]; 8] = [
    [
        100003454, 100003464, 100003456, 100003457, 100003458, 100003459, 100003460, 100003461,
        100003462, 100003472, 100003473,
    ],
    [
        100003454, 100003455, 100003456, 100003466, 100003458, 100003459, 100003460, 100003470,
        100003462, 100003463, 100003473,
    ],
    [
        100003454, 100003455, 100003465, 100003457, 100003458, 100003459, 100003460, 100003461,
        100003471, 100003463, 100003473,
    ],
    [
        100003454, 100003455, 100003456, 100003457, 100003467, 100003459, 100003469, 100003461,
        100003462, 100003463, 100003473,
    ],
    [
        100003474, 100003494, 100003476, 100003487, 100003488, 100003489, 100003490, 100003491,
        100003492, 100003502, 100003503,
    ],
    [
        100003474, 100003475, 100003476, 100003496, 100003488, 100003489, 100003490, 100003500,
        100003492, 100003493, 100003503,
    ],
    [
        100003474, 100003475, 100003476, 100003487, 100003497, 100003489, 100003499, 100003491,
        100003492, 100003493, 100003503,
    ],
    [
        100003474, 100003475, 100003495, 100003487, 100003488, 100003489, 100003490, 100003491,
        100003501, 100003493, 100003503,
    ],
];

const fn room(map: u32, (x, y): (u8, u8)) -> EndRiftSourceRoom {
    EndRiftSourceRoom {
        map,
        x,
        y,
        layer: false,
    }
}

/// Explicit source-only maze selection. The other Watcher dungeon
/// 100002511 is a separate layout family and not represented here.
pub const fn end_rift_source_layout(dungeon: u32, maze: u8) -> Option<EndRiftSourceLayout> {
    if dungeon != END_RIFT_SOURCE_DUNGEON || maze > 7 {
        return None;
    }
    let maps = MAPS[maze as usize];
    let points = COORDINATES[(maze / 4) as usize];
    let mut rooms = [room(maps[0], points[0]); 11];
    let mut i = 1;
    while i < rooms.len() {
        rooms[i] = room(maps[i], points[i]);
        i += 1;
    }
    Some(EndRiftSourceLayout {
        dungeon,
        maze,
        start: maps[0],
        end: maps[maps.len() - 1],
        rooms,
    })
}

impl EndRiftSourceLayout {
    pub fn source_room(&self, map: u32) -> Option<EndRiftSourceRoom> {
        self.rooms.iter().copied().find(|r| r.map == map)
    }
}
