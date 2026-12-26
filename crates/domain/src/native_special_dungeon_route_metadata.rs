//! Static CN100 special-dungeon room catalogue (only the base resource).
//! Source: C# 1025eb5, special-dungeon-layouts.json (354463f308a21bba67203d093ec306cf68fded5d).
//! The source's first and boss map labels need not be array endpoints.
//! No admission, movement, combat, or runtime rule is represented.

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

pub const LAYOUTS: [LayoutMetadata; 28] = [
    LayoutMetadata {
        dungeon: 5416,
        first_map: 500070,
        boss_map: 500073,
        rooms: &[
            room(500070, 0, 0),
            room(500071, 1, 0),
            room(500072, 2, 0),
            room(500073, 3, 0),
            room(500074, 3, 1),
            room(500075, 3, 2),
        ],
    },
    LayoutMetadata {
        dungeon: 5417,
        first_map: 500081,
        boss_map: 500084,
        rooms: &[
            room(500081, 0, 0),
            room(500082, 1, 0),
            room(500083, 2, 0),
            room(500084, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5418,
        first_map: 500091,
        boss_map: 500094,
        rooms: &[
            room(500091, 0, 1),
            room(500092, 1, 1),
            room(500093, 2, 1),
            room(500094, 2, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5419,
        first_map: 500101,
        boss_map: 500104,
        rooms: &[
            room(500101, 0, 0),
            room(500102, 1, 0),
            room(500103, 2, 0),
            room(500104, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5420,
        first_map: 500111,
        boss_map: 500114,
        rooms: &[
            room(500111, 0, 0),
            room(500112, 1, 0),
            room(500113, 2, 0),
            room(500114, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5421,
        first_map: 500121,
        boss_map: 500122,
        rooms: &[room(500121, 0, 0), room(500122, 1, 0)],
    },
    LayoutMetadata {
        dungeon: 5422,
        first_map: 500076,
        boss_map: 500079,
        rooms: &[
            room(500076, 0, 0),
            room(500077, 1, 0),
            room(500078, 2, 0),
            room(500079, 3, 0),
            room(500080, 3, 1),
            room(500090, 3, 2),
        ],
    },
    LayoutMetadata {
        dungeon: 5423,
        first_map: 500085,
        boss_map: 500088,
        rooms: &[
            room(500085, 0, 0),
            room(500086, 1, 0),
            room(500087, 2, 0),
            room(500088, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5424,
        first_map: 500095,
        boss_map: 500098,
        rooms: &[
            room(500095, 0, 1),
            room(500096, 1, 1),
            room(500097, 2, 1),
            room(500098, 2, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5425,
        first_map: 500105,
        boss_map: 500108,
        rooms: &[
            room(500105, 0, 0),
            room(500106, 1, 0),
            room(500107, 2, 0),
            room(500108, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5426,
        first_map: 500115,
        boss_map: 500118,
        rooms: &[
            room(500115, 0, 0),
            room(500116, 1, 0),
            room(500117, 2, 0),
            room(500118, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5427,
        first_map: 500123,
        boss_map: 500124,
        rooms: &[room(500123, 0, 0), room(500124, 1, 0)],
    },
    LayoutMetadata {
        dungeon: 5436,
        first_map: 500250,
        boss_map: 500253,
        rooms: &[
            room(500250, 0, 0),
            room(500251, 1, 0),
            room(500252, 2, 0),
            room(500253, 3, 0),
            room(500254, 3, 1),
            room(500255, 3, 2),
        ],
    },
    LayoutMetadata {
        dungeon: 5437,
        first_map: 500256,
        boss_map: 500259,
        rooms: &[
            room(500256, 0, 0),
            room(500257, 1, 0),
            room(500258, 2, 0),
            room(500259, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5438,
        first_map: 500260,
        boss_map: 500263,
        rooms: &[
            room(500260, 0, 1),
            room(500261, 1, 1),
            room(500262, 2, 1),
            room(500263, 2, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5439,
        first_map: 500264,
        boss_map: 500267,
        rooms: &[
            room(500264, 0, 0),
            room(500265, 1, 0),
            room(500266, 2, 0),
            room(500267, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5440,
        first_map: 500268,
        boss_map: 500271,
        rooms: &[
            room(500268, 0, 0),
            room(500269, 1, 0),
            room(500270, 2, 0),
            room(500271, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 5441,
        first_map: 500272,
        boss_map: 500273,
        rooms: &[room(500272, 0, 0), room(500273, 1, 0)],
    },
    LayoutMetadata {
        dungeon: 100002670,
        first_map: 100004100,
        boss_map: 100004103,
        rooms: &[
            room(100004100, 0, 0),
            room(100004101, 1, 0),
            room(100004102, 2, 0),
            room(100004103, 3, 0),
            room(100004104, 3, 1),
            room(100004105, 3, 2),
        ],
    },
    LayoutMetadata {
        dungeon: 100002671,
        first_map: 100004106,
        boss_map: 100004109,
        rooms: &[
            room(100004106, 0, 0),
            room(100004107, 1, 0),
            room(100004108, 2, 0),
            room(100004109, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 100002672,
        first_map: 100004110,
        boss_map: 100004113,
        rooms: &[
            room(100004110, 0, 1),
            room(100004111, 1, 1),
            room(100004112, 2, 1),
            room(100004113, 2, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 100002673,
        first_map: 100004114,
        boss_map: 100004117,
        rooms: &[
            room(100004114, 0, 0),
            room(100004115, 1, 0),
            room(100004116, 2, 0),
            room(100004117, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 100002674,
        first_map: 100004118,
        boss_map: 100004121,
        rooms: &[
            room(100004118, 0, 0),
            room(100004119, 1, 0),
            room(100004120, 2, 0),
            room(100004121, 3, 0),
        ],
    },
    LayoutMetadata {
        dungeon: 100002675,
        first_map: 100004122,
        boss_map: 100004123,
        rooms: &[room(100004122, 0, 0), room(100004123, 1, 0)],
    },
    LayoutMetadata {
        dungeon: 100000007,
        first_map: 100000162,
        boss_map: 100000194,
        rooms: &[
            room(100000158, 0, 0),
            room(100000159, 1, 0),
            room(100000160, 2, 0),
            room(100000161, 3, 0),
            room(100000162, 4, 0),
            room(100000163, 5, 0),
            room(100000164, 6, 0),
            room(100000165, 7, 0),
            room(100000166, 8, 0),
            room(100000167, 9, 0),
            room(100000168, 0, 1),
            room(100000169, 1, 1),
            room(100000170, 2, 1),
            room(100000171, 3, 1),
            room(100000172, 4, 1),
            room(100000173, 5, 1),
            room(100000174, 6, 1),
            room(100000175, 7, 1),
            room(100000176, 8, 1),
            room(100000177, 9, 1),
            room(100000178, 0, 2),
            room(100000179, 1, 2),
            room(100000180, 2, 2),
            room(100000181, 3, 2),
            room(100000182, 4, 2),
            room(100000183, 5, 2),
            room(100000184, 6, 2),
            room(100000185, 7, 2),
            room(100000186, 8, 2),
            room(100000187, 9, 2),
            room(100000188, 0, 3),
            room(100000189, 1, 3),
            room(100000190, 2, 3),
            room(100000191, 3, 3),
            room(100000192, 4, 3),
            room(100000193, 9, 4),
            room(100000194, 8, 4),
            room(100000195, 0, 4),
            room(100000196, 1, 4),
            room(100000197, 2, 4),
            room(100000198, 3, 4),
            room(100000199, 4, 4),
            room(100000200, 0, 5),
            room(100000201, 1, 5),
            room(100000202, 2, 5),
            room(100000203, 3, 5),
            room(100000204, 4, 5),
        ],
    },
    LayoutMetadata {
        dungeon: 400000389,
        first_map: 400001039,
        boss_map: 400001071,
        rooms: &[
            room(400001035, 0, 0),
            room(400001036, 1, 0),
            room(400001037, 2, 0),
            room(400001038, 3, 0),
            room(400001039, 4, 0),
            room(400001040, 5, 0),
            room(400001041, 6, 0),
            room(400001042, 7, 0),
            room(400001043, 8, 0),
            room(400001044, 9, 0),
            room(400001045, 0, 1),
            room(400001046, 1, 1),
            room(400001047, 2, 1),
            room(400001048, 3, 1),
            room(400001049, 4, 1),
            room(400001050, 5, 1),
            room(400001051, 6, 1),
            room(400001052, 7, 1),
            room(400001053, 8, 1),
            room(400001054, 9, 1),
            room(400001055, 0, 2),
            room(400001056, 1, 2),
            room(400001057, 2, 2),
            room(400001058, 3, 2),
            room(400001059, 4, 2),
            room(400001060, 5, 2),
            room(400001061, 6, 2),
            room(400001062, 7, 2),
            room(400001063, 8, 2),
            room(400001064, 9, 2),
            room(400001065, 0, 3),
            room(400001066, 1, 3),
            room(400001067, 2, 3),
            room(400001068, 3, 3),
            room(400001069, 4, 3),
            room(400001070, 9, 4),
            room(400001071, 8, 4),
            room(400001072, 0, 4),
            room(400001073, 1, 4),
            room(400001074, 2, 4),
            room(400001075, 3, 4),
            room(400001076, 4, 4),
            room(400001077, 0, 5),
            room(400001078, 1, 5),
            room(400001079, 2, 5),
            room(400001080, 3, 5),
            room(400001081, 4, 5),
        ],
    },
    LayoutMetadata {
        dungeon: 100000213,
        first_map: 100000667,
        boss_map: 100000668,
        rooms: &[
            room(100000658, 0, 0),
            room(100000659, 1, 0),
            room(100000660, 2, 0),
            room(100000661, 3, 0),
            room(100000662, 4, 0),
            room(100000663, 0, 1),
            room(100000664, 1, 1),
            room(100000665, 2, 1),
            room(100000666, 3, 1),
            room(100000667, 4, 1),
            room(100000668, 5, 1),
            room(100000669, 6, 1),
            room(100000670, 0, 2),
            room(100000671, 1, 2),
            room(100000674, 2, 2),
            room(100000673, 3, 2),
            room(100000672, 4, 2),
        ],
    },
    LayoutMetadata {
        dungeon: 100002669,
        first_map: 100004047,
        boss_map: 100004079,
        rooms: &[
            room(100004043, 0, 0),
            room(100004044, 1, 0),
            room(100004045, 2, 0),
            room(100004046, 3, 0),
            room(100004047, 4, 0),
            room(100004048, 5, 0),
            room(100004049, 6, 0),
            room(100004050, 7, 0),
            room(100004051, 8, 0),
            room(100004052, 9, 0),
            room(100004053, 0, 1),
            room(100004054, 1, 1),
            room(100004055, 2, 1),
            room(100004056, 3, 1),
            room(100004057, 4, 1),
            room(100004058, 5, 1),
            room(100004059, 6, 1),
            room(100004060, 7, 1),
            room(100004061, 8, 1),
            room(100004062, 9, 1),
            room(100004063, 0, 2),
            room(100004064, 1, 2),
            room(100004065, 2, 2),
            room(100004066, 3, 2),
            room(100004067, 4, 2),
            room(100004068, 5, 2),
            room(100004069, 6, 2),
            room(100004070, 7, 2),
            room(100004071, 8, 2),
            room(100004072, 9, 2),
            room(100004073, 0, 3),
            room(100004074, 1, 3),
            room(100004075, 2, 3),
            room(100004076, 3, 3),
            room(100004077, 4, 3),
            room(100004078, 9, 4),
            room(100004079, 8, 4),
            room(100004080, 0, 4),
            room(100004081, 1, 4),
            room(100004082, 2, 4),
            room(100004083, 3, 4),
            room(100004084, 4, 4),
            room(100004085, 0, 5),
            room(100004086, 1, 5),
            room(100004087, 2, 5),
            room(100004088, 3, 5),
            room(100004089, 4, 5),
        ],
    },
];

pub fn layout(dungeon: u32) -> Option<&'static LayoutMetadata> {
    LAYOUTS.iter().find(|row| row.dungeon == dungeon)
}

fn unique_boss_display_coordinate(row: &LayoutMetadata) -> Option<(u8, u8)> {
    let mut matches = row.rooms.iter().filter(|room| room.map == row.boss_map);
    let boss = matches.next()?;
    matches.next().is_none().then_some((boss.x, boss.y))
}

/// Exact static boss coordinates in the base 28-source catalogue only.
/// C# 246b876 SpecialDungeons.cs 2a61a0e5 selects the unique room whose
/// map ID equals Boss. This display query does not create a route or
/// choose a room based on list order, and does not search other resources.
pub fn source_boss_display_coordinate(dungeon: u32) -> Option<(u8, u8)> {
    unique_boss_display_coordinate(layout(dungeon)?)
}

#[cfg(test)]
mod display_tests {
    use super::*;

    static ABSENT_ROOMS: [RoomMetadata; 1] = [room(2, 0, 0)];
    static AMBIGUOUS_ROOMS: [RoomMetadata; 3] = [room(2, 0, 0), room(3, 1, 0), room(3, 2, 0)];

    #[test]
    fn absent_or_ambiguous_source_boss_has_no_display_coordinate() {
        let absent = LayoutMetadata {
            dungeon: 1,
            first_map: 2,
            boss_map: 3,
            rooms: &ABSENT_ROOMS,
        };
        assert_eq!(unique_boss_display_coordinate(&absent), None);
        let ambiguous = LayoutMetadata {
            rooms: &AMBIGUOUS_ROOMS,
            ..absent
        };
        assert_eq!(unique_boss_display_coordinate(&ambiguous), None);
    }
}
