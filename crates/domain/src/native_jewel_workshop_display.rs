//! Read-only component for the original jewel workshop display.
//!
//! Reference: C# fd72e699, `Activities03/GameServer.JewelWorkshop03.cs`,
//! `GameServer.ElfActivities.cs`, and `ElfActivities.Pvf.cs`.
//! The inputs must already be observed from the selected owner's account.
//! This module cannot establish ownership or activity visibility, activate a
//! ring, grant effects or materials, update a session clock, or write storage.

use crate::native_jewel_deadline_observation::observe_jewel_deadline_display;

const ALBUM_MASK: u64 = (1 << 35) - 1;

/// Original single-gem definition, not an assertion of current inventory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JewelMaterial {
    pub id: u8,
    pub item_id: u32,
}

pub const JEWEL_MATERIALS: [JewelMaterial; 7] = [
    JewelMaterial {
        id: 1,
        item_id: 490025758,
    },
    JewelMaterial {
        id: 2,
        item_id: 490025741,
    },
    JewelMaterial {
        id: 3,
        item_id: 490025742,
    },
    JewelMaterial {
        id: 4,
        item_id: 490025743,
    },
    JewelMaterial {
        id: 5,
        item_id: 490025744,
    },
    JewelMaterial {
        id: 6,
        item_id: 490025745,
    },
    JewelMaterial {
        id: 7,
        item_id: 490025746,
    },
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JewelDurationKind {
    Time,
    DungeonEnd,
    RaidClear,
}

/// Original static list; the grade is not an equipment tier or an entitlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JewelRecipe {
    pub set: i32,
    pub gems: [u8; 3],
    pub grade: u8,
    pub duration: JewelDurationKind,
    pub limit: i32,
}

macro_rules! recipe {
    ($set:literal, [$a:literal, $b:literal, $c:literal], $grade:literal, $kind:ident, $limit:literal) => {
        JewelRecipe {
            set: $set,
            gems: [$a, $b, $c],
            grade: $grade,
            duration: JewelDurationKind::$kind,
            limit: $limit,
        }
    };
}

pub const JEWEL_RECIPES: [JewelRecipe; 35] = [
    recipe!(11, [1, 2, 3], 3, Time, 3600),
    recipe!(12, [1, 2, 4], 2, Time, 3600),
    recipe!(13, [1, 2, 5], 3, Time, 3600),
    recipe!(14, [1, 2, 6], 1, DungeonEnd, 10),
    recipe!(15, [1, 2, 7], 2, Time, 3600),
    recipe!(16, [1, 3, 4], 1, DungeonEnd, 2),
    recipe!(17, [1, 3, 5], 1, DungeonEnd, 8),
    recipe!(18, [1, 3, 6], 1, DungeonEnd, 10),
    recipe!(19, [1, 3, 7], 2, Time, 3600),
    recipe!(20, [1, 4, 5], 3, Time, 3600),
    recipe!(21, [1, 4, 6], 1, DungeonEnd, 10),
    recipe!(22, [1, 4, 7], 1, DungeonEnd, 2),
    recipe!(23, [1, 5, 6], 1, DungeonEnd, 8),
    recipe!(24, [1, 5, 7], 1, DungeonEnd, 8),
    recipe!(25, [1, 6, 7], 1, RaidClear, 2),
    recipe!(26, [2, 3, 4], 3, Time, 3600),
    recipe!(27, [2, 3, 5], 1, DungeonEnd, 2),
    recipe!(28, [2, 3, 6], 1, RaidClear, 2),
    recipe!(29, [2, 3, 7], 2, Time, 3600),
    recipe!(30, [2, 4, 5], 1, DungeonEnd, 2),
    recipe!(31, [2, 4, 6], 1, DungeonEnd, 5),
    recipe!(32, [2, 4, 7], 1, DungeonEnd, 2),
    recipe!(33, [2, 5, 6], 2, Time, 3600),
    recipe!(34, [2, 5, 7], 3, Time, 3600),
    recipe!(35, [2, 6, 7], 2, Time, 3600),
    recipe!(36, [3, 4, 5], 2, Time, 3600),
    recipe!(37, [3, 4, 6], 1, RaidClear, 2),
    recipe!(38, [3, 4, 7], 3, Time, 3600),
    recipe!(39, [3, 5, 6], 1, RaidClear, 2),
    recipe!(40, [3, 5, 7], 1, DungeonEnd, 2),
    recipe!(41, [3, 6, 7], 2, Time, 3600),
    recipe!(42, [4, 5, 6], 2, Time, 3600),
    recipe!(43, [4, 5, 7], 1, Time, 3600),
    recipe!(44, [4, 6, 7], 1, RaidClear, 2),
    recipe!(45, [5, 6, 7], 2, Time, 3600),
];

/// The immutable scalar values of an already observed account ring.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedJewelRing<'a> {
    pub set: i32,
    pub gems: &'a [i32],
    pub remaining: i32,
    pub until: i64,
}

/// Source display values only, not an applied character bonus.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JewelWorkshopDisplay {
    pub gem_mask: u32,
    pub found_sets: u64,
    pub remaining: i32,
    pub displayed_until: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JewelWorkshopDisplayError {
    /// Original Effect lookup would fail for a valid mask and an unknown set.
    UnknownEffect,
}

fn jewel_bits(gems: &[i32]) -> u32 {
    if gems.len() != 3 || gems.iter().any(|id| !(1..=7).contains(id)) {
        return 0;
    }
    let mask = gems.iter().fold(0u32, |mask, id| mask | (1 << (id - 1)));
    if mask.count_ones() == 3 { mask } else { 0 }
}

/// Limit the observed album to the 35 original recipe bits.
/// This does not discover, unlock, or apply any recipe.
pub fn observe_jewel_album(found_sets: u64) -> u64 {
    found_sets & ALBUM_MASK
}

/// The original workshop does not reevaluate the equipment, recipe resource
/// availability or maker character here. Those are separate gameplay rules.
/// A valid mask can be shown only while the observed effect is still active.
/// Unknown effect IDs fail rather than fabricate an active display.
pub fn observe_jewel_workshop_display(
    found_sets: u64,
    ring: Option<ObservedJewelRing<'_>>,
    now_unix_seconds: i64,
) -> Result<JewelWorkshopDisplay, JewelWorkshopDisplayError> {
    let mut display = JewelWorkshopDisplay {
        gem_mask: 0,
        found_sets: observe_jewel_album(found_sets),
        remaining: 0,
        displayed_until: 0,
    };
    let Some(ring) = ring else { return Ok(display) };
    let mask = jewel_bits(ring.gems);
    if mask == 0 {
        return Ok(display);
    }
    let timed = match ring.set {
        // Effect entries 1–7 exist in the source table; their Kind is empty.
        // Ring.Active treats every non-time kind as remaining > 0.
        1..=7 => false,
        set => JEWEL_RECIPES
            .iter()
            .find(|recipe| recipe.set == set)
            .map(|recipe| recipe.duration == JewelDurationKind::Time)
            .ok_or(JewelWorkshopDisplayError::UnknownEffect)?,
    };
    let active = if timed {
        now_unix_seconds < ring.until
    } else {
        ring.remaining > 0
    };
    if active {
        display.gem_mask = mask;
        display.remaining = ring.remaining;
        display.displayed_until = observe_jewel_deadline_display(ring.until).displayed_unix_seconds;
    }
    Ok(display)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn original_seven_materials_and_thirty_five_combinations() {
        assert_eq!(
            JEWEL_MATERIALS.map(|row| row.item_id),
            [
                490025758, 490025741, 490025742, 490025743, 490025744, 490025745, 490025746
            ]
        );
        let all_masks = JEWEL_RECIPES
            .iter()
            .map(|row| {
                assert!(row.gems[0] < row.gems[1] && row.gems[1] < row.gems[2]);
                assert!((1..=3).contains(&row.grade));
                jewel_bits(&row.gems.map(i32::from))
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(
            all_masks,
            (1u32..128).filter(|m| m.count_ones() == 3).collect()
        );
        assert_eq!(
            JEWEL_RECIPES.map(|row| row.set),
            std::array::from_fn(|i| 11 + i as i32)
        );
        assert_eq!(
            JEWEL_RECIPES
                .iter()
                .filter(|row| row.duration == JewelDurationKind::Time)
                .map(|row| row.set)
                .collect::<Vec<_>>(),
            [
                11, 12, 13, 15, 19, 20, 26, 29, 33, 34, 35, 36, 38, 41, 42, 43, 45
            ]
        );
    }

    #[test]
    fn album_retains_highest_three_original_bits_and_masks_unknown_bits() {
        assert_eq!(observe_jewel_album(0), 0);
        assert_eq!(observe_jewel_album(0xf_0000_0000), 0x7_0000_0000);
        assert_eq!(observe_jewel_album(u64::MAX), (1 << 35) - 1);
    }

    #[test]
    fn empty_or_bad_mask_does_not_look_up_an_effect() {
        let expected = JewelWorkshopDisplay {
            gem_mask: 0,
            found_sets: 5,
            remaining: 0,
            displayed_until: 0,
        };
        assert_eq!(observe_jewel_workshop_display(5, None, 0), Ok(expected));
        for gems in [
            &[][..],
            &[1, 2],
            &[1, 1, 7],
            &[1, 2, 8],
            &[0, 2, 3],
            &[-1, 2, 3],
            &[1, 2, 3, 4],
        ] {
            let ring = ObservedJewelRing {
                set: 99,
                gems,
                remaining: 22,
                until: 4,
            };
            assert_eq!(
                observe_jewel_workshop_display(5, Some(ring), 0),
                Ok(expected)
            );
        }
    }

    #[test]
    fn count_and_time_activity_predicates_match_original() {
        for row in JEWEL_RECIPES {
            let gems = row.gems.map(i32::from);
            let mut ring = ObservedJewelRing {
                set: row.set,
                gems: &gems,
                remaining: 1,
                until: 100,
            };
            for (remaining, until, now) in [
                (0, 100, 99),
                (-1, 100, 100),
                (1, 100, 100),
                (1, 100, 101),
                (0, 100, 101),
                (1, -1, 0),
            ] {
                ring.remaining = remaining;
                ring.until = until;
                let observed = observe_jewel_workshop_display(7, Some(ring), now).unwrap();
                let active = if row.duration == JewelDurationKind::Time {
                    now < until
                } else {
                    remaining > 0
                };
                assert_eq!(
                    observed.gem_mask,
                    if active { jewel_bits(&gems) } else { 0 }
                );
                assert_eq!(observed.found_sets, 7);
                assert_eq!(observed.remaining, if active { remaining } else { 0 });
                assert_eq!(
                    observed.displayed_until,
                    if active { until.max(0) as i32 } else { 0 }
                );
            }
        }
    }

    #[test]
    fn preserves_unordered_gems_and_saturates_deadline_without_mutating_observation() {
        let ring = ObservedJewelRing {
            set: 11,
            gems: &[3, 1, 2],
            remaining: -9,
            until: i64::MAX,
        };
        let before = ring;
        let panel = observe_jewel_workshop_display(u64::MAX, Some(ring), i64::MAX - 1).unwrap();
        assert_eq!(
            panel,
            JewelWorkshopDisplay {
                gem_mask: 7,
                found_sets: ALBUM_MASK,
                remaining: -9,
                displayed_until: i32::MAX
            }
        );
        assert_eq!(ring, before);
    }

    #[test]
    fn valid_mask_unknown_effect_errors_instead_of_fabricating_active_state() {
        let mut ring = ObservedJewelRing {
            set: 8,
            gems: &[1, 2, 3],
            remaining: 1,
            until: 999,
        };
        for set in [i32::MIN, 0, 8, 9, 10, 46, i32::MAX] {
            ring.set = set;
            assert_eq!(
                observe_jewel_workshop_display(0, Some(ring), 0),
                Err(JewelWorkshopDisplayError::UnknownEffect)
            );
        }
        for set in 1..=7 {
            ring.set = set;
            assert_eq!(
                observe_jewel_workshop_display(0, Some(ring), 1000)
                    .unwrap()
                    .gem_mask,
                7
            );
        }
    }
}
