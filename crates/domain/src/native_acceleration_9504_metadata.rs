//! Fixed fd72 ordinary route 9504 data, observed by source-only #886.
//! Offline content and geometry only. Not live admission, a paid entry,
//! a combat receipt, a reward calculation caller, or character storage.
use crate::native_acceleration_9501_metadata::{SourceAccelerationRoom, SourceAccelerationRoute};

pub const SOURCE_9504_ROUTE: SourceAccelerationRoute = SourceAccelerationRoute {
    dungeon: 9504,
    levels: &[20, 21, 22, 23],
    basis: 20,
    difficulty: 2,
    fatigue: 3,
    clear_exp: 1501184,
    entrance: 310328,
    boss: 310334,
    rooms: &[
        SourceAccelerationRoom {
            map: 310328,
            x: 0,
            y: 4,
            exits: 1,
            monsters: &[705, 704, 705],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310329,
            x: 1,
            y: 4,
            exits: 5,
            monsters: &[50063, 704, 704, 704, 704, 704, 704],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310330,
            x: 2,
            y: 4,
            exits: 6,
            monsters: &[752, 751, 705, 705, 705, 704],
            boss_slots: &[0, 1],
        },
        SourceAccelerationRoom {
            map: 310331,
            x: 2,
            y: 3,
            exits: 10,
            monsters: &[51, 51, 50, 50, 72, 70, 72],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310332,
            x: 2,
            y: 2,
            exits: 10,
            monsters: &[70, 72, 50007, 72, 70, 72, 51, 72, 72],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310333,
            x: 2,
            y: 1,
            exits: 10,
            monsters: &[37, 39, 84, 83, 82, 81, 84, 80],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310334,
            x: 2,
            y: 0,
            exits: 8,
            monsters: &[700, 701, 3000, 701, 700, 700, 700],
            boss_slots: &[2],
        },
    ],
};

/// Static original bidirectional map geometry; never authorizes entry or movement.
pub fn source_9504_door_link(from_map: u32, to_map: u32) -> bool {
    let Some(from) = SOURCE_9504_ROUTE.rooms.iter().find(|r| r.map == from_map) else {
        return false;
    };
    let Some(to) = SOURCE_9504_ROUTE.rooms.iter().find(|r| r.map == to_map) else {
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
    use crate::native_level_progression::{OriginalLevelXp, experience_for_level};

    #[test]
    fn fixed_9504_source_content_only() {
        let r = SOURCE_9504_ROUTE;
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
            (9504, 20, 2, 3, 1501184, 310328, 310334)
        );
        assert_eq!(r.levels, &[20, 21, 22, 23]);
        assert_eq!(
            r.rooms
                .iter()
                .map(|x| (x.map, x.x, x.y, x.exits, x.monsters.len()))
                .collect::<Vec<_>>(),
            [
                (310328, 0, 4, 1, 3),
                (310329, 1, 4, 5, 7),
                (310330, 2, 4, 6, 6),
                (310331, 2, 3, 10, 7),
                (310332, 2, 2, 10, 9),
                (310333, 2, 1, 10, 8),
                (310334, 2, 0, 8, 7),
            ]
        );
        assert_eq!(r.rooms.iter().map(|x| x.monsters.len()).sum::<usize>(), 47);
        let original_monsters: [&[u32]; 7] = [
            &[705, 704, 705],
            &[50063, 704, 704, 704, 704, 704, 704],
            &[752, 751, 705, 705, 705, 704],
            &[51, 51, 50, 50, 72, 70, 72],
            &[70, 72, 50007, 72, 70, 72, 51, 72, 72],
            &[37, 39, 84, 83, 82, 81, 84, 80],
            &[700, 701, 3000, 701, 700, 700, 700],
        ];
        let original_boss_slots: [&[u8]; 7] = [&[], &[], &[0, 1], &[], &[], &[], &[2]];
        for (i, room) in r.rooms.iter().enumerate() {
            assert_eq!(room.monsters, original_monsters[i]);
            assert_eq!(room.boss_slots, original_boss_slots[i]);
            assert!(
                room.boss_slots
                    .iter()
                    .all(|slot| usize::from(*slot) < room.monsters.len())
            );
        }
    }

    #[test]
    fn fixed_9504_source_door_graph_only() {
        let maps = [310328, 310329, 310330, 310331, 310332, 310333, 310334];
        for (i, from) in maps.iter().enumerate() {
            for (j, to) in maps.iter().enumerate() {
                assert_eq!(source_9504_door_link(*from, *to), i.abs_diff(j) == 1);
            }
            for foreign in [0, 310327, 310335] {
                assert!(!source_9504_door_link(*from, foreign));
                assert!(!source_9504_door_link(foreign, *from));
            }
        }
    }

    #[test]
    fn fixed_9504_source_observed_clear_arithmetic_only() {
        // #886 isolated natural source observation, not a constructed role
        // or authorized settlement: compare only already-observed scalars.
        let before = OriginalLevelXp::restore(20, 1219958).unwrap();
        let after = before.plan_verified_amount(SOURCE_9504_ROUTE.clear_exp);
        assert_eq!(after.before, before);
        assert_eq!(
            (
                after.after.level(),
                after.after.total_exp(),
                after.applied_character_exp
            ),
            (24, 2721142, 1501184)
        );
        assert_eq!((after.unhandled_at_cap, after.unapplied_saturation), (0, 0));
        assert_eq!(
            (
                before.natural_points().sp,
                after.after.natural_points().sp,
                after.natural_points_increase.sp
            ),
            (870, 1230, 360)
        );
        assert_eq!(after.natural_points_increase.tp, 0);
        assert!(experience_for_level(24).unwrap() <= after.after.total_exp());
        assert!(after.after.total_exp() < experience_for_level(25).unwrap());
        assert_eq!(144u8.checked_sub(SOURCE_9504_ROUTE.fatigue), Some(141));
        assert!(OriginalLevelXp::restore(24, 1219958).is_err());
    }
}

// Source CharStore.LevelAcceleration.cs computes route.ClearExp directly,
// without the ordinary result multiplier or ordinary premium/Adventure
// modifiers. This is a pre-cap numeric observation, not a settlement.
pub fn source_9504_clear_amount_before_cap(observed_assault: bool) -> u64 {
    let amount = SOURCE_9504_ROUTE.clear_exp;
    if observed_assault {
        amount * 3 / 2
    } else {
        amount
    }
}

#[cfg(test)]
mod fixed_clear_amount_tests {
    use super::*;
    use crate::native_joann_potion_range_metadata::{
        SourceRangePosition, source_joann_potion_range,
    };

    #[test]
    fn source_9504_fixed_amount_does_not_use_ordinary_clear_multiplier_or_joann_basis() {
        // Source route basis is 20, below every original Joann potion
        // display range. This checks static range metadata only, not an
        // actual potion, count, active effect or source qualification.
        for id in 10092885..=10092896 {
            let metadata = source_joann_potion_range(id).unwrap();
            assert_eq!(
                metadata.compare_observed_basis(i32::from(SOURCE_9504_ROUTE.basis)),
                SourceRangePosition::Below
            );
        }
        assert_eq!(source_9504_clear_amount_before_cap(false), 1_501_184);
        assert_eq!(source_9504_clear_amount_before_cap(true), 2_251_776);
    }
}
