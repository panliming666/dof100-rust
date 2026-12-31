//! CN100 staged Anton. Only the raid owner may install a visit, after the
//! current raid's phase, party, payment and permissions have been checked.
//! An instance belongs to one visit. This module never awards clears or items.
use crate::town_entry::EntryPacket;
use std::collections::BTreeSet;

#[derive(Debug)]
struct Room {
    map: u32,
    x: u8,
    y: u8,
    doors: u8,
    first_actor: u16,
    monsters: &'static [u32],
}
const fn room(
    map: u32,
    x: u8,
    y: u8,
    doors: u8,
    first_actor: u16,
    monsters: &'static [u32],
) -> Room {
    Room {
        map,
        x,
        y,
        doors,
        first_actor,
        monsters,
    }
}

#[derive(Debug)]
struct Layout {
    rooms: &'static [Room],
    boss: usize,
    coins: u8,
}

// AradForge, Script.stages-86-90-three-challenges-v1, dungeon/anton/{phase1,phase2}.
// DGN greed pairs encode right/up/left/down as 1/2/4/8. The first listed
// MAP is the start. Remaining order fixes actor IDs for a single visit.
// Resolve [monster] directly from each registered MAP. Some older tables
// miss the boss flag, have stale monster codes, or place mobs in empty rooms.
// Every boss in this set is placement zero of the DGN boss cell, including
// the scripted dummy at 32222/32242. Its death is never synthesized.
// DGN 219 declares (0,1) without a registered MAP. Match the reference
// first mapped room (1,1), leaving the absent cell unreachable.
fn layout(dungeon: u32) -> Option<Layout> {
    let (boss, coins, rooms): (usize, u8, &'static [Room]) = match dungeon {
        210 => (3, 12, {
            const MAPS: &[Room] = &[
                room(32200, 0, 0, 1, 402, &[68016, 68016, 68016, 68016, 59056]),
                room(32202, 1, 0, 5, 407, &[58529]),
                room(
                    32201,
                    2,
                    0,
                    5,
                    408,
                    &[68016, 68016, 68016, 68016, 68016, 68016, 68016, 68016],
                ),
                room(32204, 3, 0, 4, 416, &[65664]),
            ];
            MAPS
        }),
        211 => (3, 12, {
            const MAPS: &[Room] = &[
                room(32205, 0, 0, 1, 402, &[68016, 68016, 68016, 68016, 59056]),
                room(32207, 1, 0, 5, 407, &[58529]),
                room(
                    32206,
                    2,
                    0,
                    5,
                    408,
                    &[68016, 68016, 68016, 68016, 68016, 68016, 68016, 68016],
                ),
                room(32208, 3, 0, 4, 416, &[65664]),
            ];
            MAPS
        }),
        212 => (3, 12, {
            const MAPS: &[Room] = &[
                room(32223, 1, 1, 7, 402, &[]),
                room(32221, 0, 1, 1, 402, &[56635]),
                room(32220, 2, 1, 4, 403, &[59055]),
                room(32222, 1, 0, 8, 404, &[70226]),
            ];
            MAPS
        }),
        213 => (1, 12, {
            const MAPS: &[Room] = &[
                room(32235, 0, 4, 2, 402, &[]),
                room(32236, 0, 0, 8, 402, &[64062]),
                room(32230, 0, 1, 10, 403, &[58020]),
                room(
                    32233,
                    0,
                    2,
                    10,
                    404,
                    &[69307, 64060, 64060, 69307, 64060, 64060],
                ),
                room(
                    32232,
                    0,
                    3,
                    10,
                    410,
                    &[56636, 69302, 69302, 69302, 69302, 69302, 69302],
                ),
            ];
            MAPS
        }),
        214 => (3, 12, {
            const MAPS: &[Room] = &[
                room(32243, 1, 1, 7, 402, &[]),
                room(32241, 0, 1, 1, 402, &[56635]),
                room(32240, 2, 1, 4, 403, &[59055]),
                room(32242, 1, 0, 8, 404, &[70226]),
            ];
            MAPS
        }),
        215 => (1, 12, {
            const MAPS: &[Room] = &[
                room(32255, 0, 4, 2, 402, &[]),
                room(32256, 0, 0, 8, 402, &[64062]),
                room(32250, 0, 1, 10, 403, &[58020]),
                room(
                    32253,
                    0,
                    2,
                    10,
                    404,
                    &[69307, 64060, 64060, 69307, 64060, 64060],
                ),
                room(
                    32252,
                    0,
                    3,
                    10,
                    410,
                    &[56636, 69302, 69302, 69302, 69302, 69302, 69302],
                ),
            ];
            MAPS
        }),
        216 => (1, 4, {
            const MAPS: &[Room] = &[
                room(32260, 1, 0, 4, 402, &[]),
                room(32261, 0, 0, 1, 402, &[65660]),
            ];
            MAPS
        }),
        218 => (19, 12, {
            const MAPS: &[Room] = &[
                room(19123, 3, 2, 14, 402, &[]),
                room(
                    19100,
                    0,
                    0,
                    9,
                    402,
                    &[65673, 69307, 64060, 64060, 64060, 64060],
                ),
                room(19101, 1, 0, 13, 408, &[69307, 64060, 64060, 69307]),
                room(19102, 2, 0, 13, 412, &[69307, 64060, 64060, 69307, 69307]),
                room(
                    19103,
                    3,
                    0,
                    12,
                    417,
                    &[69312, 69312, 69312, 69312, 69312, 69312, 69312, 65673],
                ),
                room(19104, 0, 1, 11, 425, &[69307, 64060, 64060, 69307]),
                room(19105, 1, 1, 15, 429, &[69307, 64060, 64060, 69307]),
                room(
                    19106,
                    2,
                    1,
                    15,
                    433,
                    &[69307, 64060, 64060, 69307, 69312, 69312, 69312],
                ),
                room(19107, 3, 1, 14, 440, &[69307, 64060, 64060, 69307]),
                room(
                    19109,
                    1,
                    2,
                    15,
                    444,
                    &[64060, 64060, 68016, 68016, 68016, 68016],
                ),
                room(
                    19110,
                    2,
                    2,
                    15,
                    450,
                    &[68016, 68016, 68016, 68016, 59056, 68016],
                ),
                room(19112, 0, 3, 11, 456, &[69307, 64060, 64060, 69307]),
                room(
                    19113,
                    1,
                    3,
                    15,
                    460,
                    &[65672, 65672, 65672, 69310, 69310, 69310, 65673],
                ),
                room(
                    19114,
                    2,
                    3,
                    15,
                    467,
                    &[65672, 65672, 65672, 69310, 69310, 69310],
                ),
                room(19115, 3, 3, 14, 473, &[69307, 69307, 69307]),
                room(19116, 0, 4, 3, 476, &[65672, 65672, 65672, 65672, 65673]),
                room(19117, 1, 4, 7, 481, &[69307, 64060, 64060, 69307, 59056]),
                room(19118, 2, 4, 7, 486, &[69307, 64060, 64060, 69307]),
                room(
                    19119,
                    3,
                    4,
                    6,
                    490,
                    &[69310, 69310, 69310, 69310, 69310, 69310, 65673],
                ),
                room(19120, 0, 2, 11, 497, &[69311]),
            ];
            MAPS
        }),
        219 => (5, 12, {
            const MAPS: &[Room] = &[
                room(19201, 1, 1, 6, 402, &[59058]),
                room(19202, 1, 0, 9, 403, &[58024]),
                room(
                    19203,
                    2,
                    0,
                    5,
                    404,
                    &[64060, 64060, 64060, 69307, 64060, 64060, 64060, 69307],
                ),
                room(19204, 3, 0, 12, 412, &[58021]),
                room(
                    19205,
                    3,
                    1,
                    3,
                    413,
                    &[69307, 64060, 64060, 64060, 69307, 69307],
                ),
                room(19200, 4, 1, 4, 419, &[64061]),
            ];
            MAPS
        }),
        220 => (1, 12, {
            const MAPS: &[Room] = &[
                room(17193, 0, 0, 1, 402, &[]),
                room(17194, 1, 0, 4, 402, &[65671]),
            ];
            MAPS
        }),
        221 => (3, 12, {
            const MAPS: &[Room] = &[
                room(17183, 3, 0, 4, 402, &[]),
                room(17400, 2, 0, 5, 402, &[69312, 69312, 69312, 69312]),
                room(17182, 1, 0, 5, 406, &[58531]),
                room(17181, 0, 0, 1, 407, &[65650, 69312, 69312, 69312, 69312]),
            ];
            MAPS
        }),
        222 => (3, 12, {
            const MAPS: &[Room] = &[
                room(17186, 0, 3, 2, 402, &[]),
                room(17401, 0, 2, 10, 402, &[69310, 69310, 69310, 69310]),
                room(17185, 0, 1, 10, 406, &[58027]),
                room(17184, 0, 0, 8, 407, &[65674, 69310, 69310, 69310, 69310]),
            ];
            MAPS
        }),
        223 => (3, 12, {
            const MAPS: &[Room] = &[
                room(17187, 0, 0, 1, 402, &[]),
                room(17402, 1, 0, 5, 402, &[65672, 65672, 65672, 65672]),
                room(17188, 2, 0, 5, 406, &[1, 130001]),
                room(
                    17189,
                    3,
                    0,
                    4,
                    408,
                    &[65675, 65672, 65672, 65672, 65672, 65672],
                ),
            ];
            MAPS
        }),
        224 => (3, 12, {
            const MAPS: &[Room] = &[
                room(17190, 0, 0, 8, 402, &[]),
                room(17403, 0, 1, 10, 402, &[65673, 65673, 65673, 65673]),
                room(17191, 0, 2, 10, 406, &[56764]),
                room(17192, 0, 3, 2, 407, &[65676, 65673, 65673, 65673]),
            ];
            MAPS
        }),
        _ => return luke_layout(dungeon),
    };
    Some(Layout { rooms, boss, coins })
}

// AradForge: stage pack, dungeon/luke/ phase 1 and 2. First maze; use the
// horizontal variant 74096 at (3,1). Keep actor ordering local to each visit.
fn luke_layout(dungeon: u32) -> Option<Layout> {
    let (boss, coins, rooms): (usize, u8, &'static [Room]) = match dungeon {
        5054 => (7, 8, {
            const MAPS: &[Room] = &[
                room(74109, 0, 0, 1, 402, &[]),
                room(74110, 1, 0, 5, 402, &[66174, 66174, 66174, 66170, 66170]),
                room(
                    74114,
                    2,
                    0,
                    13,
                    407,
                    &[66173, 66173, 66173, 66170, 66170, 66170],
                ),
                room(
                    74111,
                    2,
                    1,
                    3,
                    413,
                    &[66170, 66170, 66170, 66173, 66173, 66173],
                ),
                room(
                    74115,
                    3,
                    1,
                    6,
                    419,
                    &[66170, 66170, 66170, 66170, 66170, 66170],
                ),
                room(74093, 3, 0, 13, 425, &[59873]),
                room(74116, 4, 0, 5, 426, &[66174, 66174, 66174, 66174]),
                room(74106, 5, 0, 4, 430, &[56673]),
            ];
            MAPS
        }),
        5055 => (4, 8, {
            const MAPS: &[Room] = &[
                room(74129, 0, 0, 1, 402, &[]),
                room(
                    74130,
                    1,
                    0,
                    5,
                    402,
                    &[
                        66178, 66178, 66171, 66171, 66171, 66171, 66178, 66178, 66178,
                    ],
                ),
                room(
                    74131,
                    2,
                    0,
                    5,
                    411,
                    &[66182, 66182, 66181, 66182, 66182, 66182, 66182],
                ),
                room(
                    74132,
                    3,
                    0,
                    5,
                    418,
                    &[
                        66171, 66171, 66171, 66171, 66178, 66178, 66178, 66178, 66178, 66178,
                    ],
                ),
                room(74136, 4, 0, 4, 428, &[59278]),
            ];
            MAPS
        }),
        5056 => (6, 8, {
            const MAPS: &[Room] = &[
                room(74170, 0, 0, 1, 402, &[]),
                room(
                    74171,
                    1,
                    0,
                    5,
                    402,
                    &[
                        66182, 66180, 66180, 66180, 66180, 66180, 66178, 66178, 66178,
                    ],
                ),
                room(74180, 2, 0, 13, 411, &[59171]),
                room(
                    74172,
                    2,
                    1,
                    2,
                    412,
                    &[
                        66178, 66178, 66178, 66178, 66178, 66178, 66178, 66178, 66178, 66178,
                    ],
                ),
                room(
                    74173,
                    3,
                    0,
                    5,
                    422,
                    &[66178, 66178, 66178, 66178, 66178, 66178, 66178, 66178],
                ),
                room(
                    74174,
                    4,
                    0,
                    5,
                    430,
                    &[
                        66178, 66178, 66178, 66178, 66178, 66180, 66180, 66180, 66180, 66180,
                    ],
                ),
                room(74177, 5, 0, 4, 440, &[59095]),
            ];
            MAPS
        }),
        5057 => (4, 0, {
            const MAPS: &[Room] = &[
                room(55851, 0, 0, 1, 402, &[]),
                room(
                    55852,
                    1,
                    0,
                    5,
                    402,
                    &[66177, 66177, 66177, 66180, 66180, 66180, 66180],
                ),
                room(55825, 2, 0, 5, 409, &[59874]),
                room(
                    55826,
                    3,
                    0,
                    5,
                    410,
                    &[66170, 66170, 66170, 66170, 66180, 66180, 66180, 66180],
                ),
                room(55827, 4, 0, 4, 418, &[59875]),
            ];
            MAPS
        }),
        5058 => (6, 0, {
            const MAPS: &[Room] = &[
                room(55853, 0, 1, 1, 402, &[]),
                room(
                    55833,
                    1,
                    0,
                    9,
                    402,
                    &[66170, 66170, 66170, 66170, 66180, 66180, 66180, 66180],
                ),
                room(55834, 2, 0, 5, 410, &[56166]),
                room(
                    55837,
                    3,
                    0,
                    12,
                    411,
                    &[66182, 66182, 66182, 66182, 66170, 66170, 66170, 66170],
                ),
                room(
                    55835,
                    1,
                    1,
                    6,
                    419,
                    &[
                        66181, 66181, 66181, 66180, 66180, 66180, 66180, 66180, 66180, 66170,
                        66170, 66170,
                    ],
                ),
                room(
                    55836,
                    3,
                    1,
                    3,
                    431,
                    &[66170, 66170, 66170, 66170, 66182, 66182, 66182, 66182],
                ),
                room(55838, 4, 1, 4, 439, &[56699, 56698]),
            ];
            MAPS
        }),
        5059 => (6, 0, {
            const MAPS: &[Room] = &[
                room(55839, 0, 0, 1, 402, &[]),
                room(
                    55840,
                    1,
                    0,
                    12,
                    402,
                    &[66183, 66183, 66183, 66183, 66183, 66183],
                ),
                room(
                    55844,
                    3,
                    0,
                    9,
                    408,
                    &[66179, 66179, 66179, 66179, 66171, 66171, 66171, 66171],
                ),
                room(
                    55841,
                    1,
                    1,
                    3,
                    416,
                    &[
                        66177, 66177, 66177, 66171, 66171, 66171, 66171, 66177, 66177,
                    ],
                ),
                room(55842, 2, 1, 5, 425, &[59099]),
                room(
                    55843,
                    3,
                    1,
                    6,
                    426,
                    &[
                        66183, 66183, 66183, 66183, 66183, 66183, 66171, 66171, 66177, 66177, 66177,
                    ],
                ),
                room(55854, 4, 0, 4, 437, &[56068]),
            ];
            MAPS
        }),
        5060 => (4, 0, {
            const MAPS: &[Room] = &[
                room(55828, 0, 0, 1, 402, &[]),
                room(
                    55829,
                    1,
                    0,
                    5,
                    402,
                    &[66179, 66179, 66179, 66177, 66177, 66177],
                ),
                room(55830, 2, 0, 5, 408, &[59098]),
                room(
                    55831,
                    3,
                    0,
                    5,
                    409,
                    &[66179, 66179, 66183, 66183, 66183, 66183],
                ),
                room(55832, 4, 0, 4, 415, &[57156]),
            ];
            MAPS
        }),
        5061 => (1, 0, {
            const MAPS: &[Room] = &[
                room(55849, 0, 0, 1, 402, &[]),
                room(55845, 1, 0, 4, 402, &[66467]),
            ];
            MAPS
        }),
        5062 => (1, 0, {
            const MAPS: &[Room] = &[
                room(55850, 0, 0, 1, 402, &[]),
                room(55846, 1, 0, 4, 402, &[66473]),
            ];
            MAPS
        }),
        5063 => (3, 0, {
            const MAPS: &[Room] = &[
                room(74240, 0, 0, 1, 402, &[]),
                room(
                    74238,
                    1,
                    0,
                    5,
                    402,
                    &[66177, 66177, 66177, 66170, 66170, 66170, 66170],
                ),
                room(74239, 2, 0, 5, 409, &[59171]),
                room(74237, 3, 0, 4, 410, &[56673]),
            ];
            MAPS
        }),
        5064 => (3, 0, {
            const MAPS: &[Room] = &[
                room(74241, 0, 0, 1, 402, &[]),
                room(
                    74242,
                    1,
                    0,
                    5,
                    402,
                    &[66179, 66179, 66179, 66179, 66183, 66183, 66183],
                ),
                room(74243, 2, 0, 5, 409, &[56065]),
                room(74244, 3, 0, 4, 410, &[56066]),
            ];
            MAPS
        }),
        5065 => (3, 0, {
            const MAPS: &[Room] = &[
                room(74234, 1, 0, 13, 402, &[]),
                room(74233, 0, 0, 1, 402, &[59278]),
                room(74235, 2, 0, 4, 403, &[56063]),
                room(74232, 1, 1, 2, 404, &[]),
            ];
            MAPS
        }),
        5066 => (3, 0, {
            const MAPS: &[Room] = &[
                room(74249, 1, 0, 13, 402, &[]),
                room(74248, 0, 0, 1, 402, &[57156]),
                room(74250, 2, 0, 4, 403, &[56068]),
                room(74247, 1, 1, 2, 404, &[]),
            ];
            MAPS
        }),
        5311 => (5, 0, {
            const MAPS: &[Room] = &[
                room(74126, 0, 0, 1, 402, &[]),
                room(
                    74124,
                    1,
                    0,
                    5,
                    402,
                    &[66170, 66170, 66170, 66170, 66180, 66180, 66180, 66180],
                ),
                room(55881, 2, 0, 5, 410, &[56674]),
                room(
                    74127,
                    3,
                    0,
                    5,
                    411,
                    &[66177, 66177, 66177, 66180, 66180, 66180, 66180],
                ),
                room(55882, 4, 0, 5, 418, &[59873]),
                room(55883, 5, 0, 5, 419, &[57155]),
            ];
            MAPS
        }),
        5313 => (5, 0, {
            const MAPS: &[Room] = &[
                room(74160, 0, 0, 1, 402, &[]),
                room(
                    74161,
                    1,
                    0,
                    5,
                    402,
                    &[66179, 66179, 66179, 66177, 66177, 66177],
                ),
                room(55875, 2, 0, 5, 408, &[59096]),
                room(
                    74163,
                    3,
                    0,
                    5,
                    409,
                    &[66179, 66179, 66179, 66183, 66183, 66183, 66183],
                ),
                room(55876, 4, 0, 5, 416, &[59095]),
                room(55877, 5, 0, 4, 417, &[66010, 59872]),
            ];
            MAPS
        }),
        _ => return None,
    };
    Some(Layout { rooms, boss, coins })
}

fn packet(class: u8, opcode: u16, body: impl Into<Vec<u8>>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body: body.into(),
        compressed: false,
    }
}

#[derive(Debug)]
pub(crate) struct AntonRun {
    dungeon: u32,
    difficulty: u8,
    layout: Layout,
    current: usize,
    visited: BTreeSet<usize>,
    killed: BTreeSet<u16>,
    revisit: bool,
    link_destroyed: bool,
}

impl AntonRun {
    pub(crate) fn enter(body: &[u8]) -> Option<Self> {
        // Staged CN100 emits the designated difficulty (2) on the full
        // selector request. Legacy short forms carry 0. A story instance,
        // training mode or challenge extension is not an Anton raid.
        if !matches!(body.len(), 5 | 20 | 25)
            || !(body[4] == 0 || (body.len() == 25 && body[4] == 2))
            || body.len() >= 20
                && (body[5..9] != [0; 4]
                    || !matches!(&body[9..11], [0, 0] | [255, 255])
                    || body[11..].iter().any(|v| *v != 0))
        {
            return None;
        }
        let dungeon = u32::from_le_bytes(body[..4].try_into().ok()?);
        Some(Self {
            dungeon,
            difficulty: body[4],
            layout: layout(dungeon)?,
            current: 0,
            visited: BTreeSet::new(),
            killed: BTreeSet::new(),
            revisit: false,
            link_destroyed: false,
        })
    }
    pub(crate) fn dungeon(&self) -> u32 {
        self.dungeon
    }
    fn room(&self) -> &Room {
        &self.layout.rooms[self.current]
    }
    pub(crate) fn cell(&self) -> [u32; 3] {
        let r = self.room();
        [u32::from(r.x), u32::from(r.y), r.map]
    }
    pub(crate) fn room_index(&self) -> i32 {
        self.current as i32
    }

    fn info28(&self) -> Vec<u8> {
        let boss = &self.layout.rooms[self.layout.boss];
        let mut out = vec![0; 38];
        out[..4].copy_from_slice(&self.dungeon.to_le_bytes());
        out[4] = self.difficulty;
        // Birth uses the third native maze, with its own spawn, gate graph and boss.
        if self.dungeon == 5054 {
            out[7] = 2;
        }
        out[8] = boss.x;
        out[9] = boss.y;
        out[10..12].fill(255);
        out[16] = self.layout.coins;
        out[20..24].fill(255);
        out
    }

    fn room29(&self) -> Vec<u8> {
        let r = self.room();
        let mut out = vec![
            0;
            if self.revisit {
                16
            } else {
                23 + 22 * r.monsters.len()
            }
        ];
        out[0] = r.x;
        out[1] = r.y;
        out[3..7].copy_from_slice(&523124044u32.to_le_bytes());
        out[7] = 2; // [designate dungeon difficulty], also set in the full C16 selector.
        out[9] = 1;
        *out.last_mut().unwrap() = 255;
        if self.revisit {
            return out;
        }
        out[13] = 1;
        out[14..18].copy_from_slice(&r.map.to_le_bytes());
        out[18] = r.monsters.len() as u8;
        for (i, monster) in r.monsters.iter().enumerate() {
            let at = 19 + 22 * i;
            out[at + 2..at + 6].copy_from_slice(&(i as u32).to_le_bytes());
            out[at + 6..at + 8].copy_from_slice(&(r.first_actor + i as u16).to_le_bytes());
            out[at + 8..at + 12].copy_from_slice(&monster.to_le_bytes());
            out[at + 12] = if self.dungeon >= 5054 { 120 } else { 130 };
            if self.current == self.layout.boss
                && match r.map {
                    55838 => true,
                    55877 => i == 1,
                    _ => i == 0,
                }
            {
                out[at + 13] = 3;
            }
            out[at + 16] = 255;
        }
        out
    }

    pub(crate) fn entry_packets(
        &self,
        id: u16,
        roster: EntryPacket,
        fatigue: [u8; 10],
    ) -> Vec<EntryPacket> {
        let mut ack = vec![1, 3];
        ack.extend(id.to_le_bytes());
        vec![
            roster,
            packet(1, 16, ack),
            packet(0, 28, self.info28()),
            packet(0, 29, self.room29()),
            packet(0, 36, fatigue),
        ]
    }

    fn defeated(&self, index: usize) -> bool {
        let r = &self.layout.rooms[index];
        self.visited.contains(&index)
            && (0..r.monsters.len()).all(|i| self.killed.contains(&(r.first_actor + i as u16)))
    }

    fn move_to(&mut self, x: u8, y: u8) -> bool {
        if !self.defeated(self.current) || self.current == self.layout.boss {
            return false;
        }
        let from = self.room();
        let Some(next) = self.layout.rooms.iter().position(|r| (r.x, r.y) == (x, y)) else {
            return false;
        };
        let (out, back) = match (
            i16::from(x) - i16::from(from.x),
            i16::from(y) - i16::from(from.y),
        ) {
            (1, 0) => (1, 4),
            (-1, 0) => (4, 1),
            (0, 1) => (8, 2),
            (0, -1) => (2, 8),
            _ => return false,
        };
        if from.doors & out == 0 || self.layout.rooms[next].doors & back == 0 {
            return false;
        }
        // Both sides of the battlefield must be clear before entering the dummy room.
        if matches!(self.dungeon, 212 | 214 | 5065 | 5066)
            && next == self.layout.boss
            && !(self.defeated(1) && self.defeated(2))
        {
            return false;
        }
        self.current = next;
        self.revisit = self.visited.contains(&next);
        true
    }

    pub(crate) fn loaded(&self) -> bool {
        self.visited.contains(&self.current)
    }
    pub(crate) fn cleared(&self) -> bool {
        self.current == self.layout.boss
            && (!self.room().monsters.is_empty() || self.link_destroyed)
            && self.defeated(self.current)
    }

    pub(crate) fn can_settle(&self, body: &[u8]) -> bool {
        // Compact settlement and CN100 SET_PLAY_RESULT carry different
        // statistics. Neither the score nor the appended data grants a clear.
        matches!(body.len(), 16 | 53) && self.cleared()
    }

    // C39 reports a current-room actor, not a monster code. Repeated reports
    // get the empty drop result only. C46 credit belongs to the host after
    // it validates the active Anton visit and commits its outcome once.
    pub(crate) fn command(
        &mut self,
        op: u16,
        body: &[u8],
        fatigue: [u8; 10],
    ) -> Option<Vec<EntryPacket>> {
        match (op, body) {
            // The 100 CN client reports eight load bytes on the initial room.
            // Neither form carries a server room selection.
            (37, _) if matches!(body.len(), 0 | 8) && !self.cleared() => {
                self.visited.insert(self.current);
                Some(vec![
                    packet(1, 37, [1]),
                    packet(0, 30, [0; 5]),
                    packet(0, 36, fatigue),
                ])
            }
            // As in ordinary3_room, CN100 C45 has the target at 0/1
            // and layer flag at 10. Anton has no story-layer transitions.
            (45, [x, y, ..])
                if (body.len() == 2 || (matches!(body.len(), 64 | 100) && body[10] == 0))
                    && self.move_to(*x, *y) =>
            {
                Some(vec![
                    packet(1, 45, [1]),
                    packet(0, 29, self.room29()),
                    packet(0, 36, fatigue),
                ])
            }
            (45, _) => Some(vec![packet(1, 45, [0, 20, 0])]),
            // Luke's linked rooms end at a destructible object, not a mob.
            // Require the specific loaded objective and both side encounters.
            (39, _)
                if matches!(body.len(), 70 | 74 | 88)
                    && crate::ordinary3_object::is_object_report(body)
                    && matches!(self.dungeon, 5065 | 5066) =>
            {
                let target = match (self.dungeon, self.room().map) {
                    (5065, 74232) => 64062u32,
                    (5066, 74247) => 64060u32,
                    _ => return None,
                };
                if !self.loaded()
                    || !self.defeated(1)
                    || !self.defeated(2)
                    || self.link_destroyed
                    || body[..4] != target.to_le_bytes()
                {
                    return None;
                }
                self.link_destroyed = true;
                Some(vec![packet(0, 31, [0])])
            }
            (39, _)
                if self.visited.contains(&self.current)
                    && matches!(body.len(), 4 | 74 | 88)
                    && !crate::ordinary3_object::is_object_report(body) =>
            {
                // Read only the actor prefix. Passive-object reports use
                // the same field for a code, never a monster death.
                let actor = u16::try_from(u32::from_le_bytes(body[..4].try_into().ok()?)).ok()?;
                let room = self.room();
                if usize::from(actor.checked_sub(room.first_actor)?) >= room.monsters.len() {
                    return None;
                }
                let mut drop = [0; 9];
                drop[..2].copy_from_slice(&actor.to_le_bytes());
                drop[6] = 255;
                let mut out = vec![packet(0, 38, drop)];
                if self.killed.insert(actor) && self.cleared() {
                    out.push(packet(0, 31, [0]));
                }
                Some(out)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FATIGUE: [u8; 10] = [3, 0, 156, 0, 0, 0, 0, 0, 0, 0];

    fn begin(id: u32) -> AntonRun {
        let mut body = id.to_le_bytes().to_vec();
        body.push(0);
        let run = AntonRun::enter(&body).unwrap();
        assert_eq!(run.dungeon(), id);
        assert_eq!(run.room_index(), 0);
        run
    }
    #[test]
    fn cn_initial_room_loaded_is_eight_bytes() {
        let mut run = begin(210);
        for n in [1, 7, 9] {
            assert!(run.command(37, &vec![0; n], FATIGUE).is_none());
        }
        assert!(run.visited.is_empty());
        let frames = run.command(37, &[1; 8], FATIGUE).unwrap();
        assert_eq!(
            frames
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(1, 37), (0, 30), (0, 36)]
        );
        assert!(!run.cleared());
        assert!(!run.can_settle(&[0; 16]));
    }

    // Body lengths observed in local CN100 dungeon logs. The fields below
    // are constructed test data, not captured player requests.
    #[test]
    fn cn_black_smoke_native_lengths_through_settlement() {
        let mut select = [0; 25];
        select[0] = 210;
        select[4] = 2;
        select[9..11].fill(255);
        let mut run = AntonRun::enter(&select).unwrap();
        let result = [0x51; 53];
        for (x, actors) in [
            (0, 402u32..407),
            (1, 407..408),
            (2, 408..416),
            (3, 416..417),
        ] {
            if x != 0 {
                let mut step = [0; 100];
                step[0] = x;
                step[99] = 35;
                let answer = run.command(45, &step, FATIGUE).unwrap();
                assert_eq!(answer[0].body, [1]);
                assert_eq!(answer[1].body[..2], [x, 0]);
            }
            assert!(!run.can_settle(&result));
            run.command(37, &[1; 8], FATIGUE).unwrap();
            for actor in actors {
                let mut death = vec![0x21; if actor % 2 == 0 { 88 } else { 74 }];
                death[..4].copy_from_slice(&actor.to_le_bytes());
                let frames = run.command(39, &death, FATIGUE).unwrap();
                assert_eq!(frames[0].opcode, 38);
                assert_eq!(frames[0].body[..2], actor.to_le_bytes()[..2]);
                assert_eq!(frames.last().unwrap().opcode == 31, actor == 416);
                assert_eq!(run.command(39, &death, FATIGUE).unwrap().len(), 1);
                assert_eq!(run.can_settle(&result), actor == 416);
            }
        }
        for n in [15, 17, 52, 54] {
            assert!(!run.can_settle(&vec![0; n]));
        }
    }

    #[test]
    fn cn_rejects_truncated_wrong_actor_object_and_layer_reports() {
        let mut select = [0; 25];
        select[0] = 210;
        select[16] = 1;
        assert!(AntonRun::enter(&select).is_none());
        select[16] = 0;
        select[4] = 3;
        assert!(AntonRun::enter(&select).is_none());
        select[4] = 0;
        assert!(AntonRun::enter(&select[..24]).is_none());
        let mut run = AntonRun::enter(&select).unwrap();
        load(&mut run);
        for n in [3, 5, 73, 75, 87, 89] {
            let mut report = vec![0; n];
            report[..2].copy_from_slice(&402u16.to_le_bytes());
            assert!(run.command(39, &report, FATIGUE).is_none());
        }
        for n in [74, 88] {
            let mut object = vec![0; n];
            object[..4].copy_from_slice(&402u32.to_le_bytes());
            object[4..6].fill(255);
            object[37] = 1;
            assert!(run.command(39, &object, FATIGUE).is_none());
            object[37] = 0;
            for actor in [416u32, 65536 + 402] {
                object[..4].copy_from_slice(&actor.to_le_bytes());
                assert!(run.command(39, &object, FATIGUE).is_none());
            }
        }
        assert!(run.killed.is_empty());
        defeat(&mut run);
        for n in [3, 63, 65, 99, 101] {
            let mut step = vec![0; n];
            step[0] = 1;
            assert_eq!(run.command(45, &step, FATIGUE).unwrap()[0].body, [0, 20, 0]);
        }
        for n in [64, 100] {
            let mut step = vec![0; n];
            step[0] = 1;
            step[10] = 1;
            assert_eq!(run.command(45, &step, FATIGUE).unwrap()[0].body, [0, 20, 0]);
        }
        assert_eq!(run.cell(), [0, 0, 32200]);
        let mut step = [0; 64];
        step[0] = 1;
        assert_eq!(run.command(45, &step, FATIGUE).unwrap()[0].body, [1]);
        assert_eq!(run.cell(), [1, 0, 32202]);
        assert!(!run.can_settle(&[0; 53]));
    }
    fn load(run: &mut AntonRun) {
        let packets = run.command(37, &[], FATIGUE).unwrap();
        assert_eq!(packets[1].opcode, 30);
        assert_eq!(packets[2].body, FATIGUE);
    }
    fn defeat(run: &mut AntonRun) {
        let r = run.room();
        let ids = r.first_actor..r.first_actor + r.monsters.len() as u16;
        for id in ids {
            let body = u32::from(id).to_le_bytes();
            let out = run.command(39, &body, FATIGUE).unwrap();
            assert_eq!(out[0].opcode, 38);
            assert_eq!(out.last().unwrap().opcode == 31, run.cleared());
            assert_eq!(run.command(39, &body, FATIGUE).unwrap().len(), 1);
        }
    }

    #[test]
    fn staged_c16_preserves_designated_difficulty_without_opening_other_modes() {
        let mut request = [0; 25];
        request[0] = 210;
        request[4] = 2;
        request[9..11].fill(255);
        let run = AntonRun::enter(&request).unwrap();
        assert_eq!(run.info28()[4], 2);
        for index in [4, 5, 7, 8, 9, 11, 15, 16, 20, 24] {
            let mut invalid = request;
            invalid[index] = 1;
            assert!(AntonRun::enter(&invalid).is_none());
        }
    }
    #[test]
    fn only_normal_raid_c16() {
        for id in [209u32, 217, 225, 9595, 61086, u32::MAX] {
            let mut request = id.to_le_bytes().to_vec();
            request.push(0);
            assert!(AntonRun::enter(&request).is_none());
        }
        assert!(AntonRun::enter(&[]).is_none());
        assert!(AntonRun::enter(&[210, 0, 0, 0, 1]).is_none());
        let mut request = [0; 20];
        request[0] = 210;
        assert!(AntonRun::enter(&request).is_some());
        request[16] = 1;
        assert!(AntonRun::enter(&request).is_none());
    }

    #[test]
    fn staged_black_smoke_requires_real_current_actor_deaths() {
        let mut run = begin(210);
        let packets = run.entry_packets(1234, packet(0, 9, [1; 73]), FATIGUE);
        assert_eq!(
            packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(0, 9), (1, 16), (0, 28), (0, 29), (0, 36)]
        );
        assert!(packets.iter().all(|p| !p.compressed));
        assert_eq!(packets[1].body, [1, 3, 210, 4]);
        assert_eq!(packets[2].body[8..10], [3, 0]);
        assert_eq!(packets[3].body[18], 5);
        assert_eq!(&packets[3].body[27..31], &68016u32.to_le_bytes());
        assert_eq!(packets[4].body, FATIGUE);
        assert!(run.command(39, &402u32.to_le_bytes(), FATIGUE).is_none());
        load(&mut run);
        assert!(run.command(39, &416u32.to_le_bytes(), FATIGUE).is_none());
        assert!(run.command(39, &[0xff; 4], FATIGUE).is_none());
        assert_eq!(
            run.command(45, &[1, 0], FATIGUE).unwrap()[0].body,
            [0, 20, 0]
        );
        assert_eq!(run.cell(), [0, 0, 32200]);
        defeat(&mut run);
        assert!(!run.move_to(3, 0));
        for (x, map) in [(1, 32202), (2, 32201), (3, 32204)] {
            let out = run.command(45, &[x, 0], FATIGUE).unwrap();
            assert_eq!(out[0].body, [1]);
            assert_eq!(run.cell(), [u32::from(x), 0, map]);
            assert!(!run.can_settle(&[0; 16]));
            if x == 3 {
                assert_eq!(&out[1].body[27..31], &65664u32.to_le_bytes());
                assert_eq!(out[1].body[32], 3);
            }
            load(&mut run);
            defeat(&mut run);
        }
        assert!(run.can_settle(&[0; 16]));
        assert!(!run.can_settle(&[]));
        assert!(!run.move_to(2, 0));
    }

    #[test]
    fn battlefield_needs_both_sides_and_reuses_loaded_center() {
        let mut run = begin(212);
        load(&mut run);
        for x in [0, 2] {
            assert!(!run.move_to(1, 0));
            assert!(run.move_to(x, 1));
            load(&mut run);
            defeat(&mut run);
            assert!(run.move_to(1, 1));
            assert_eq!(run.room29().len(), 16);
            assert_eq!(run.room29()[13], 0);
        }
        assert!(run.move_to(1, 0));
        load(&mut run);
        assert!(!run.cleared());
    }

    #[test]
    fn luke_link_requires_side_guards_and_the_matching_object() {
        for (id, object) in [(5065, 64062u32), (5066, 64060u32)] {
            let mut r = begin(id);
            let mut report = [0; 74];
            report[..4].copy_from_slice(&object.to_le_bytes());
            report[4..6].fill(255);
            report[37] = 1;
            load(&mut r);
            for x in [0, 2] {
                assert!(r.command(39, &report, FATIGUE).is_none());
                assert!(!r.move_to(1, 1));
                assert!(r.move_to(x, 0));
                load(&mut r);
                defeat(&mut r);
                assert!(r.move_to(1, 0));
                load(&mut r);
            }
            assert!(r.move_to(1, 1));
            assert!(r.command(39, &report, FATIGUE).is_none());
            load(&mut r);
            report[0] ^= 2;
            assert!(r.command(39, &report, FATIGUE).is_none());
            report[0] ^= 2;
            assert!(!r.can_settle(&[0; 53]));
            assert_eq!(r.command(39, &report, FATIGUE).unwrap()[0].opcode, 31);
            assert!(r.can_settle(&[0; 53]));
            assert!(r.command(39, &report, FATIGUE).is_none());
        }
    }

    #[test]
    fn normal_paths_reach_the_declared_boss_cell_with_its_own_first_placement() {
        // Transport/placement tests only. The scripted effects of PvF
        // passives (fleet defense, energy generators) require a game client.
        let paths: &[(u32, &[[u8; 2]], u32)] = &[
            (210, &[[1, 0], [2, 0], [3, 0]], 65664),
            (211, &[[1, 0], [2, 0], [3, 0]], 65664),
            (212, &[[0, 1], [1, 1], [2, 1], [1, 1], [1, 0]], 70226),
            (213, &[[0, 3], [0, 2], [0, 1], [0, 0]], 64062),
            (214, &[[2, 1], [1, 1], [0, 1], [1, 1], [1, 0]], 70226),
            (215, &[[0, 3], [0, 2], [0, 1], [0, 0]], 64062),
            (216, &[[0, 0]], 65660),
            (
                218,
                &[
                    [3, 1],
                    [2, 1],
                    [1, 1],
                    [1, 0],
                    [0, 0],
                    [0, 1],
                    [1, 1],
                    [1, 2],
                    [2, 2],
                    [2, 3],
                    [2, 4],
                    [1, 4],
                    [1, 3],
                    [0, 3],
                    [0, 2],
                ],
                69311,
            ),
            (219, &[[1, 0], [2, 0], [3, 0], [3, 1], [4, 1]], 64061),
            (220, &[[1, 0]], 65671),
            (221, &[[2, 0], [1, 0], [0, 0]], 65650),
            (222, &[[0, 2], [0, 1], [0, 0]], 65674),
            (223, &[[1, 0], [2, 0], [3, 0]], 65675),
            (224, &[[0, 1], [0, 2], [0, 3]], 65676),
        ];
        for &(id, path, boss) in paths {
            let mut run = begin(id);
            let info = run.info28();
            assert_eq!(&info[8..10], path.last().unwrap());
            for target in path {
                load(&mut run);
                defeat(&mut run);
                assert!(!run.cleared());
                let packets = run.command(45, target, FATIGUE).unwrap();
                assert_eq!(packets[0].body, [1], "DGN {id}, target {target:?}");
                assert_eq!(&packets[1].body[..2], target);
            }
            let room = run.room29();
            assert_eq!(&room[27..31], &boss.to_le_bytes());
            assert_eq!(room[32], 3);
            assert!(!run.can_settle(&[0; 16]));
            load(&mut run);
            defeat(&mut run);
            assert!(run.can_settle(&[0; 16]));
        }
    }

    #[test]
    fn staged_cells_are_connected_and_have_unique_actors() {
        let mut cells = 0;
        let mut actors = 0;
        for d in (210..=216)
            .chain(218..=224)
            .chain(5054..=5066)
            .chain([5311, 5313])
        {
            let run = begin(d);
            let spec = &run.layout;
            let mut seen = BTreeSet::new();
            let mut frontier = vec![0];
            while let Some(index) = frontier.pop() {
                if !seen.insert(index) {
                    continue;
                }
                let a = &spec.rooms[index];
                for (j, b) in spec.rooms.iter().enumerate() {
                    let dir = match (
                        i16::from(b.x) - i16::from(a.x),
                        i16::from(b.y) - i16::from(a.y),
                    ) {
                        (1, 0) => 1,
                        (-1, 0) => 4,
                        (0, 1) => 8,
                        (0, -1) => 2,
                        _ => continue,
                    };
                    if a.doors & dir != 0 {
                        frontier.push(j);
                    }
                }
            }
            assert_eq!(seen.len(), spec.rooms.len(), "dungeon {d}");
            let mut ids = BTreeSet::new();
            for room in spec.rooms {
                cells += 1;
                for i in 0..room.monsters.len() {
                    assert!(ids.insert(room.first_actor + i as u16));
                    actors += 1;
                }
            }
            assert_eq!(
                spec.rooms[spec.boss].monsters.is_empty(),
                matches!(d, 5065 | 5066)
            );
        }
        assert_eq!((cells, actors), (148, 483));
    }

    // Disposable MySQL fixture only. Runs the host room handlers with the
    // actual fixed-actor roster and commits both card phases through SQL.
    #[test]
    #[ignore = "requires a fresh private 86 fixture with a ticket"]
    fn local_anton86_round_mysql() {
        use crate::store::{
            NativeMysqlConfig, NativeMysqlStore,
            anton86::{inspect, rewards},
        };
        use dof100_domain::anton86::{AntonRaid, AntonState};
        let env = |k| std::env::var(k).unwrap();
        let owner = env("ANTON86_FIXTURE");
        assert!(owner.starts_with("trial") && owner.len() <= 16);
        assert_eq!(env("DNF100_DB_ADDRESS"), "127.0.0.1:33897");
        let database = env("DNF100_DATABASE");
        assert_eq!(database, "local_eye");
        let connect = || {
            NativeMysqlStore::open(
                NativeMysqlConfig::local(
                    "127.0.0.1:33897".parse().unwrap(),
                    &database,
                    &env("DNF100_DB_USER"),
                    env("DNF100_DB_PASSWORD"),
                )
                .unwrap(),
            )
            .unwrap()
        };
        let store = connect();
        let read = || {
            connect()
                .account_snapshot(&owner)
                .unwrap()
                .characters
                .into_iter()
                .find(|r| r.id == 1)
                .unwrap()
        };
        let mut row = read();
        assert_eq!(row.level, 86);
        let mut now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let before = inspect(&row, now).unwrap();
        assert!(before.can_enter);
        let mut raid = AntonRaid::default();
        let stale = row.clone();
        row = store
            .commit_anton86_start(&row, &mut raid, now)
            .unwrap()
            .character;
        assert!(
            store
                .commit_anton86_start(&stale, &mut AntonRaid::default(), now)
                .is_err()
        );
        assert_eq!(read(), row);
        for (phase, route) in [
            &[210, 210, 210, 210, 213, 215, 213, 215][..],
            &[218, 219, 220, 220, 220, 220, 220][..],
        ]
        .into_iter()
        .enumerate()
        {
            if phase == 1 {
                raid.prepare(now).unwrap();
            }
            now += 3;
            raid.tick(now);
            for &id in route {
                let visit = raid.enter(id, now).unwrap();
                let mut map = begin(id.into());
                let cells: &[[u8; 2]] = match id {
                    210 => &[[1, 0], [2, 0], [3, 0]],
                    213 | 215 => &[[0, 3], [0, 2], [0, 1], [0, 0]],
                    218 => &[
                        [3, 1],
                        [2, 1],
                        [1, 1],
                        [1, 0],
                        [0, 0],
                        [0, 1],
                        [1, 1],
                        [1, 2],
                        [2, 2],
                        [2, 3],
                        [2, 4],
                        [1, 4],
                        [1, 3],
                        [0, 3],
                        [0, 2],
                    ],
                    219 => &[[1, 0], [2, 0], [3, 0], [3, 1], [4, 1]],
                    220 => &[[1, 0]],
                    _ => unreachable!(),
                };
                for cell in cells {
                    load(&mut map);
                    defeat(&mut map);
                    assert_eq!(map.command(45, cell, FATIGUE).unwrap()[0].body, [1]);
                }
                load(&mut map);
                defeat(&mut map);
                if id == 218 {
                    raid.change_barrier(10000, 2, now).unwrap();
                }
                assert!(map.can_settle(&[0; 16]));
                raid.clear(visit, now).unwrap();
                now += 1;
            }
            assert_eq!(raid.state(), AntonState::Reward);
            raid.movie_done().unwrap();
            for k in [1, 0] {
                let paid = store
                    .commit_anton86_card(&row, &mut raid, k, 1, now)
                    .unwrap();
                row = paid.character;
                assert!(
                    store
                        .commit_anton86_card(&row, &mut raid, k, 1, now)
                        .is_err()
                );
                assert_eq!(read(), row);
            }
            assert_eq!(rewards(&row).unwrap().len(), 3);
            let current = inspect(&read(), now).unwrap();
            assert_eq!(current.tickets + 1, before.tickets);
            assert_eq!(current.weekly, before.weekly + phase as u8);
        }
        assert_eq!(raid.state(), AntonState::Finished);
    }
}
