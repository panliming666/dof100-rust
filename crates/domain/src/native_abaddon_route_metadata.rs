//! Static Abaddon DGN/MAP room data from C# 71493a5,
//! AbaddonCN.Pvf.cs (ccb09acac722c19029ef81a172c5acff710f24b5).
//! Links is the original integer metadata, not live door state.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomMetadata {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub links: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutMetadata {
    pub dungeon: u32,
    pub first_map: u32,
    pub boss_map: u32,
    pub rooms: &'static [RoomMetadata],
}

const fn room(map: u32, x: u8, y: u8, links: u8) -> RoomMetadata {
    RoomMetadata {
        map,
        x,
        y,
        links,
    }
}

pub const LAYOUTS: [LayoutMetadata; 5] = [
    LayoutMetadata {
        dungeon: 100000157,
        first_map: 100000229,
        boss_map: 100000239,
        rooms: &[
            room(100000229, 0, 0, 1),
            room(100000230, 1, 0, 5),
            room(100000231, 2, 0, 5),
            room(100000232, 3, 0, 5),
            room(100000233, 4, 0, 5),
            room(100000234, 5, 0, 5),
            room(100000235, 6, 0, 5),
            room(100000236, 7, 0, 5),
            room(100000237, 8, 0, 5),
            room(100000238, 9, 0, 5),
            room(100000239, 10, 0, 4),
        ],
    },
    LayoutMetadata {
        dungeon: 100000158,
        first_map: 100000240,
        boss_map: 100000250,
        rooms: &[
            room(100000240, 0, 0, 1),
            room(100000241, 1, 0, 5),
            room(100000242, 2, 0, 5),
            room(100000243, 3, 0, 5),
            room(100000244, 4, 0, 5),
            room(100000245, 5, 0, 5),
            room(100000246, 6, 0, 5),
            room(100000247, 7, 0, 5),
            room(100000248, 8, 0, 5),
            room(100000249, 9, 0, 5),
            room(100000250, 10, 0, 4),
        ],
    },
    LayoutMetadata {
        dungeon: 100000159,
        first_map: 100000251,
        boss_map: 100000261,
        rooms: &[
            room(100000251, 0, 0, 1),
            room(100000252, 1, 0, 13),
            room(100000253, 2, 0, 5),
            room(100000254, 3, 0, 13),
            room(100000255, 4, 0, 5),
            room(100000256, 5, 0, 5),
            room(100000257, 6, 0, 5),
            room(100000258, 7, 0, 5),
            room(100000259, 8, 0, 5),
            room(100000260, 9, 0, 5),
            room(100000261, 10, 0, 4),
            room(100000262, 1, 1, 3),
            room(100000263, 2, 1, 5),
            room(100000264, 3, 1, 6),
        ],
    },
    LayoutMetadata {
        dungeon: 100000160,
        first_map: 100000274,
        boss_map: 100000284,
        rooms: &[
            room(100000271, 0, 0, 9),
            room(100000272, 1, 0, 5),
            room(100000273, 2, 0, 4),
            room(100000274, 0, 1, 3),
            room(100000275, 1, 1, 5),
            room(100000276, 2, 1, 5),
            room(100000277, 3, 1, 5),
            room(100000278, 4, 1, 5),
            room(100000279, 5, 1, 5),
            room(100000280, 6, 1, 5),
            room(100000281, 7, 1, 5),
            room(100000282, 8, 1, 5),
            room(100000283, 9, 1, 5),
            room(100000284, 10, 1, 4),
        ],
    },
    LayoutMetadata {
        dungeon: 100000161,
        first_map: 100000291,
        boss_map: 100000289,
        rooms: &[
            room(100000285, 0, 0, 9),
            room(100000286, 1, 0, 5),
            room(100000287, 2, 0, 12),
            room(100000288, 0, 1, 10),
            room(100000289, 1, 1, 8),
            room(100000290, 2, 1, 10),
            room(100000291, 0, 2, 3),
            room(100000292, 1, 2, 7),
            room(100000293, 2, 2, 6),
        ],
    },
];

pub fn layout(dungeon: u32) -> Option<&'static LayoutMetadata> {
    LAYOUTS.iter().find(|row| row.dungeon == dungeon)
}
