//! Fixed fd72 first acceleration route metadata; not live admission or a result.
//! The map, door bits and encounter catalog are pure original data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceAccelerationRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub exits: u8,
    pub monsters: &'static [u32],
    pub boss_slots: &'static [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceAccelerationRoute {
    pub dungeon: u32,
    pub levels: &'static [u8],
    pub basis: u8,
    pub difficulty: u8,
    pub fatigue: u8,
    pub clear_exp: u64,
    pub entrance: u32,
    pub boss: u32,
    pub rooms: &'static [SourceAccelerationRoom],
}

/// Fixed source level-acceleration.json, route9501. No status is created.
pub const FIRST_SOURCE_ROUTE: SourceAccelerationRoute = SourceAccelerationRoute {
    dungeon: 9501,
    levels: &[1, 2, 3, 4],
    basis: 1,
    difficulty: 2,
    fatigue: 3,
    clear_exp: 5260,
    entrance: 310307,
    boss: 310309,
    rooms: &[
        SourceAccelerationRoom {
            map: 310307,
            x: 0,
            y: 0,
            exits: 1,
            monsters: &[1, 1],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310308,
            x: 1,
            y: 0,
            exits: 5,
            monsters: &[1, 2, 1, 1, 2],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310309,
            x: 2,
            y: 0,
            exits: 4,
            monsters: &[2, 107000903, 14, 14],
            boss_slots: &[1],
        },
    ],
};

/// Static source bidirectional geometry only; cannot authorize movement.
pub fn source_door_link(from_map: u32, to_map: u32) -> bool {
    let Some(from) = FIRST_SOURCE_ROUTE.rooms.iter().find(|r| r.map == from_map) else {
        return false;
    };
    let Some(to) = FIRST_SOURCE_ROUTE.rooms.iter().find(|r| r.map == to_map) else {
        return false;
    };
    let (forward, reverse) = match (
        i16::from(to.x) - i16::from(from.x),
        i16::from(to.y) - i16::from(from.y),
    ) {
        (1, 0) => (1, 4),
        (-1, 0) => (4, 1),
        (0, -1) => (2, 8),
        (0, 1) => (8, 2),
        _ => return false,
    };
    from.exits & forward != 0 && to.exits & reverse != 0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_source_first_route_metadata_only() {
        let r = FIRST_SOURCE_ROUTE;
        assert_eq!(
            (
                r.dungeon,
                r.basis,
                r.difficulty,
                r.fatigue,
                r.clear_exp,
                r.entrance,
                r.boss
            ),
            (9501, 1, 2, 3, 5260, 310307, 310309)
        );
        assert_eq!(r.levels, &[1, 2, 3, 4]);
        assert_eq!(
            r.rooms
                .iter()
                .map(|x| (x.map, x.x, x.y, x.exits, x.monsters.len()))
                .collect::<Vec<_>>(),
            [
                (310307, 0, 0, 1, 2),
                (310308, 1, 0, 5, 5),
                (310309, 2, 0, 4, 4)
            ]
        );
        assert_eq!(r.rooms.iter().map(|x| x.monsters.len()).sum::<usize>(), 11);
        assert_eq!(r.rooms[0].monsters, &[1, 1]);
        assert_eq!(r.rooms[1].monsters, &[1, 2, 1, 1, 2]);
        assert_eq!(r.rooms[2].monsters, &[2, 107000903, 14, 14]);
        assert!(r.rooms[..2].iter().all(|x| x.boss_slots.is_empty()));
        assert_eq!(r.rooms[2].boss_slots, &[1]);
    }
    #[test]
    fn fixed_source_first_route_door_graph() {
        let maps = [310307, 310308, 310309];
        let exact = [
            [false, true, false],
            [true, false, true],
            [false, true, false],
        ];
        for (i, from) in maps.iter().enumerate() {
            for (j, to) in maps.iter().enumerate() {
                assert_eq!(source_door_link(*from, *to), exact[i][j]);
            }
            assert!(!source_door_link(*from, 0));
            assert!(!source_door_link(0, *from));
        }
    }
}
