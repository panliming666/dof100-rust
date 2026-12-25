//! Static CN100 0526_Pre_Sanctus_Bellum map descriptions.
//! Original Sanctuary.Pvf.cs (aa6cc4ca), not event/access or movement policy.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SanctuarySourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SanctuarySourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: [SanctuarySourceRoom; 6],
}

pub const SANCTUARY_SOURCE_KEYS: [(u32, u8); 9] = [
    (400002112, 0),
    (400002113, 0),
    (400002114, 0),
    (400002115, 0),
    (400002115, 1),
    (400002116, 0),
    (400002116, 1),
    (400002117, 0),
    (400002117, 1),
];

const fn source_room(map: u32, x: u8) -> SanctuarySourceRoom {
    SanctuarySourceRoom {
        map,
        x,
        y: 0,
        layer: false,
    }
}

/// Only the nine explicitly listed original layouts. The first three
/// have only maze 0; maze 1 is a known hidden layout for the last three.
/// This does not say whether a scenario is available to any role.
pub const fn sanctuary_source_layout(dungeon: u32, maze: u8) -> Option<SanctuarySourceLayout> {
    let maps = match (dungeon, maze) {
        (400002112, 0) => [
            400006466, 400006467, 400006468, 400006469, 400006470, 400006471,
        ],
        (400002113, 0) => [
            400006472, 400006473, 400006474, 400006475, 400006476, 400006477,
        ],
        (400002114, 0) => [
            400006478, 400006479, 400006480, 400006481, 400006482, 400006483,
        ],
        (400002115, 0) => [
            400006484, 400006485, 400006486, 400006487, 400006488, 400006489,
        ],
        (400002115, 1) => [
            400006502, 400006503, 400006504, 400006505, 400006506, 400006507,
        ],
        (400002116, 0) => [
            400006490, 400006491, 400006492, 400006493, 400006494, 400006495,
        ],
        (400002116, 1) => [
            400006508, 400006509, 400006510, 400006511, 400006512, 400006513,
        ],
        (400002117, 0) => [
            400006496, 400006497, 400006498, 400006499, 400006500, 400006501,
        ],
        (400002117, 1) => [
            400006514, 400006515, 400006516, 400006517, 400006518, 400006519,
        ],
        _ => return None,
    };
    Some(SanctuarySourceLayout {
        dungeon,
        maze,
        start: maps[0],
        end: maps[5],
        rooms: [
            source_room(maps[0], 0),
            source_room(maps[1], 1),
            source_room(maps[2], 2),
            source_room(maps[3], 3),
            source_room(maps[4], 4),
            source_room(maps[5], 5),
        ],
    })
}

impl SanctuarySourceLayout {
    pub fn room(&self, map: u32) -> Option<SanctuarySourceRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }

    /// Static two-room geometry only. Does not establish a live role,
    /// return/furthest progress, clear state, or actual move permission.
    pub fn source_coordinates_adjacent(&self, from: u32, to: u32) -> bool {
        match (self.room(from), self.room(to)) {
            (Some(a), Some(b)) => a.x.abs_diff(b.x) == 1 && a.y == b.y,
            _ => false,
        }
    }
}
