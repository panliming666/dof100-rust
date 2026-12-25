//! Static WDM 48 Legend/Ekern room layout facts only.
//! Source: C# 71493a5, Ekern.Pvf.cs (aac12e4f6c11de9d177645fc60d9e41cdea2a2b1).
//! The same coordinates can contain distinct maps in layered layouts.
//! This catalogue does not determine admission, movement or gameplay state.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomMetadata {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutMetadata {
    pub dungeon: u32,
    pub maze: u8,
    pub first_map: u32,
    pub boss_map: u32,
    pub rooms: &'static [RoomMetadata],
}

const fn room(map: u32, x: u8, y: u8, layer: bool) -> RoomMetadata {
    RoomMetadata {
        map,
        x,
        y,
        layer,
    }
}

pub const LAYOUTS: [LayoutMetadata; 3] = [
    LayoutMetadata {
        dungeon: 5097,
        maze: 0,
        first_map: 74199,
        boss_map: 74195,
        rooms: &[
            room(74199, 4, 0, false),
            room(74204, 4, 0, true),
            room(74198, 3, 0, false),
            room(74214, 3, 1, false),
            room(74213, 2, 1, false),
            room(74197, 2, 0, false),
            room(74196, 1, 0, false),
            room(74195, 0, 0, false),
        ],
    },
    LayoutMetadata {
        dungeon: 5097,
        maze: 1,
        first_map: 74218,
        boss_map: 74203,
        rooms: &[
            room(74218, 0, 0, false),
            room(74205, 0, 0, true),
            room(74200, 1, 0, false),
            room(74215, 2, 0, false),
            room(74201, 2, 1, false),
            room(74202, 3, 1, false),
            room(74203, 4, 1, false),
        ],
    },
    LayoutMetadata {
        dungeon: 5098,
        maze: 0,
        first_map: 300001,
        boss_map: 300002,
        rooms: &[
            room(300001, 0, 2, false),
            room(300003, 1, 2, false),
            room(300006, 2, 2, false),
            room(300005, 2, 1, false),
            room(300004, 1, 1, false),
            room(300002, 1, 0, false),
        ],
    },
];

pub fn layout(dungeon: u32, maze: u8) -> Option<&'static LayoutMetadata> {
    LAYOUTS
        .iter()
        .find(|row| row.dungeon == dungeon && row.maze == maze)
}
