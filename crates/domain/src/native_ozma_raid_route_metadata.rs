//! Static CN100 Ozma raid map metadata only.
//! Source: C# a29b631, ozma-raid-layouts.json (043696ddd04f546d100b62fd4e1a01465561da35).
//! Repeated maps and repeated coordinates are preserved as source facts.
//! No raid phase, admission, movement, combat or reward rules are encoded.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomMetadata {
    pub map: u32,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutMetadata {
    pub dungeon: u32,
    pub first_map: u32,
    pub boss_map: u32,
    pub rooms: &'static [RoomMetadata],
}

const fn room(map: u32, x: u8, y: u8) -> RoomMetadata {
    RoomMetadata { map, x, y }
}

const fn descriptor(
    dungeon: u32,
    first_map: u32,
    boss_map: u32,
    rooms: &'static [RoomMetadata],
) -> LayoutMetadata {
    LayoutMetadata {
        dungeon,
        first_map,
        boss_map,
        rooms,
    }
}

const ROOMS_0: &[RoomMetadata] = &[
    room(100002958, 0, 0),
    room(100002960, 1, 0),
    room(100002957, 0, 1),
    room(100002961, 1, 1),
    room(100002962, 2, 1),
    room(100002964, 3, 1),
    room(100002966, 1, 2),
    room(100002968, 2, 2),
];

const ROOMS_1: &[RoomMetadata] = &[
    room(100002217, 0, 0),
    room(100002218, 1, 0),
    room(100002219, 2, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_2: &[RoomMetadata] = &[
    room(100002207, 4, 0),
    room(100002208, 1, 0),
    room(100002209, 2, 0),
    room(100002210, 3, 0),
    room(100002211, 0, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_3: &[RoomMetadata] = &[
    room(100002227, 0, 0),
    room(100002228, 1, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_4: &[RoomMetadata] = &[
    room(100002197, 0, 0),
    room(100002198, 1, 0),
    room(100002199, 2, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_5: &[RoomMetadata] = &[
    room(100003121, 1, 1),
    room(100003123, 2, 1),
    room(100003125, 3, 1),
    room(100003126, 0, 0),
    room(100003127, 1, 0),
    room(100003128, 2, 0),
    room(100003129, 3, 0),
    room(100003130, 4, 0),
];

const ROOMS_6: &[RoomMetadata] = &[
    room(100002177, 0, 0),
    room(100002178, 1, 0),
    room(100002180, 2, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_7: &[RoomMetadata] = &[
    room(100002171, 0, 0),
    room(100002170, 1, 0),
    room(100002169, 2, 0),
    room(100002168, 3, 0),
    room(100002167, 4, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_8: &[RoomMetadata] = &[
    room(100002190, 0, 0),
    room(100002187, 1, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_9: &[RoomMetadata] = &[
    room(100002160, 1, 0),
    room(100002157, 0, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_10: &[RoomMetadata] = &[
    room(100002237, 0, 0),
    room(100002239, 1, 0),
    room(100002240, 2, 0),
    room(100002241, 3, 0),
    room(100002243, 4, 0),
    room(100002247, 0, 1),
    room(100002246, 1, 1),
    room(100002249, 3, 1),
    room(100002250, 4, 1),
];

const ROOMS_11: &[RoomMetadata] = &[
    room(100002873, 0, 0),
    room(100002874, 1, 0),
    room(100002875, 2, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_12: &[RoomMetadata] = &[
    room(100002887, 0, 0),
    room(100002886, 1, 0),
    room(100002885, 2, 0),
    room(100002884, 3, 0),
    room(100002883, 4, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_13: &[RoomMetadata] = &[
    room(100002895, 2, 0),
    room(100002894, 1, 0),
    room(100002893, 0, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_14: &[RoomMetadata] = &[
    room(100002904, 1, 0),
    room(100002903, 0, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_15: &[RoomMetadata] = &[
    room(100002913, 0, 0),
    room(100002914, 1, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_16: &[RoomMetadata] = &[
    room(100002933, 0, 0),
    room(100002934, 1, 0),
    room(100002935, 2, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_17: &[RoomMetadata] = &[
    room(100002943, 0, 0),
    room(100002944, 1, 0),
    room(100002200, 0, 1),
    room(100002201, 1, 1),
    room(100002202, 0, 2),
    room(100002203, 1, 2),
];

const ROOMS_18: &[RoomMetadata] = &[
    room(100002923, 0, 0),
    room(100002924, 1, 0),
    room(100003235, 0, 1),
    room(100003236, 1, 1),
    room(100003237, 0, 2),
    room(100003238, 1, 2),
    room(100003250, 0, 3),
    room(100003251, 1, 3),
    room(100003252, 0, 4),
    room(100003253, 1, 4),
];

const ROOMS_19: &[RoomMetadata] = &[
    room(100002925, 0, 0),
    room(100002926, 1, 0),
    room(100003235, 0, 1),
    room(100003236, 1, 1),
    room(100003237, 0, 2),
    room(100003238, 1, 2),
    room(100003250, 0, 3),
    room(100003251, 1, 3),
    room(100003252, 0, 4),
    room(100003253, 1, 4),
];

const ROOMS_20: &[RoomMetadata] = &[
    room(100002927, 0, 0),
    room(100002928, 1, 0),
    room(100003235, 0, 1),
    room(100003236, 1, 1),
    room(100003237, 0, 2),
    room(100003238, 1, 2),
    room(100003250, 0, 3),
    room(100003251, 1, 3),
    room(100003252, 0, 4),
    room(100003253, 1, 4),
];

const ROOMS_21: &[RoomMetadata] = &[
    room(400004348, 4, 0),
    room(400004347, 3, 0),
    room(400004346, 2, 0),
    room(400004345, 2, 1),
    room(400004344, 1, 1),
    room(400004343, 1, 0),
    room(400004342, 0, 0),
    room(100002915, 0, 2),
    room(100002916, 1, 2),
];

const ROOMS_22: &[RoomMetadata] = &[
    room(400004349, 3, 0),
    room(400004350, 3, 1),
    room(400004352, 2, 1),
    room(400004351, 1, 1),
    room(400004353, 0, 1),
    room(100002915, 0, 2),
    room(100002916, 1, 2),
];

const ROOMS_23: &[RoomMetadata] = &[
    room(400004355, 0, 0),
    room(400004356, 1, 0),
    room(400004357, 2, 0),
    room(400004358, 1, 1),
    room(400004359, 2, 1),
    room(400004360, 2, 0),
    room(400004361, 3, 0),
    room(400004362, 4, 0),
    room(400004363, 5, 0),
    room(100002915, 0, 2),
    room(100002916, 1, 2),
];

const ROOMS_24: &[RoomMetadata] = &[
    room(400004364, 0, 0),
    room(400004365, 1, 0),
    room(100002915, 0, 2),
    room(100002916, 1, 2),
];

const ROOMS_25: &[RoomMetadata] = &[
    room(400004366, 0, 0),
    room(400004367, 1, 0),
    room(400004368, 2, 0),
    room(400004369, 3, 0),
    room(400004370, 4, 0),
    room(100002915, 0, 2),
    room(100002918, 1, 2),
];

pub const LAYOUTS: [LayoutMetadata; 31] = [
    descriptor(100000592, 100002957, 100002964, ROOMS_0),
    descriptor(100000593, 100002217, 100002219, ROOMS_1),
    descriptor(100000594, 100002207, 100002211, ROOMS_2),
    descriptor(100000595, 100002227, 100002228, ROOMS_3),
    descriptor(100000596, 100002197, 100002199, ROOMS_4),
    descriptor(100000597, 100003128, 100003121, ROOMS_5),
    descriptor(100000598, 100002180, 100002177, ROOMS_6),
    descriptor(100000599, 100002171, 100002167, ROOMS_7),
    descriptor(100000600, 100002190, 100002187, ROOMS_8),
    descriptor(100000601, 100002160, 100002157, ROOMS_9),
    descriptor(100000602, 100002240, 100002243, ROOMS_10),
    descriptor(100000603, 100002873, 100002875, ROOMS_11),
    descriptor(100000604, 100002887, 100002883, ROOMS_12),
    descriptor(100000605, 100002895, 100002893, ROOMS_13),
    descriptor(100000606, 100002904, 100002903, ROOMS_14),
    descriptor(100000607, 100002913, 100002914, ROOMS_15),
    descriptor(100000608, 100002933, 100002935, ROOMS_16),
    descriptor(100000609, 100002943, 100002944, ROOMS_17),
    descriptor(100000610, 100002923, 100002924, ROOMS_18),
    descriptor(100000611, 100002925, 100002926, ROOMS_19),
    descriptor(100000612, 100002927, 100002928, ROOMS_20),
    descriptor(400001551, 400004342, 400004348, ROOMS_21),
    descriptor(400001552, 400004349, 400004353, ROOMS_22),
    descriptor(400001553, 400004355, 400004363, ROOMS_23),
    descriptor(400001554, 400004364, 400004365, ROOMS_24),
    descriptor(400001555, 400004366, 400004370, ROOMS_25),
    descriptor(400001556, 400004342, 400004348, ROOMS_21),
    descriptor(400001557, 400004349, 400004353, ROOMS_22),
    descriptor(400001558, 400004355, 400004363, ROOMS_23),
    descriptor(400001559, 400004364, 400004365, ROOMS_24),
    descriptor(400001560, 400004366, 400004370, ROOMS_25),
];

pub fn layout(dungeon: u32) -> Option<&'static LayoutMetadata> {
    LAYOUTS.iter().find(|row| row.dungeon == dungeon)
}
