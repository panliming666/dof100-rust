//! Fixed-source ordinary story location observation, not admission or completion.
//! Reference: 68d38fbd5e2a26e6cbef6a500325a27299ddac1f
//! EpicQuests range metadata, LevelStory.Pvf.cs, LevelStory.AtDestination,
//! and SirocoQuestChain.RangeReached. A live caller must independently
//! validate current owner, authoritative location, accepted task, character
//! eligibility, requirements, ready/completed status and the original
//! retry lifecycle. This module neither tracks a retry nor writes readiness.

/// Only observes the geometry of the two known ordinary walk steps.
/// Unknown quests return `None`; a matching point is not permission to
/// enter a town, accept a task, or mark a task ready.
pub fn observe_location(quest: u32, town: u32, area: u32, x: i32, y: i32) -> Option<bool> {
    let (x, y) = (i64::from(x), i64::from(y));
    match quest {
        // Original floor rectangle: left/top inclusive, right/bottom exclusive.
        3160 => {
            Some(town == 40 && area == 3 && (1034..1134).contains(&x) && (180..280).contains(&y))
        }
        // Original NPC destination: centered ranges plus 40 units on each axis,
        // inclusive. Neither destination may be confused with the floor rule.
        3162 => {
            let (center_x, center_y) = match (town, area) {
                (40, 1) => (1330, 163),
                (40, 3) => (599, 124),
                _ => return Some(false),
            };
            Some((x - center_x).abs() <= 390 && (y - center_y).abs() <= 290)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::observe_location;

    #[test]
    fn original_floor_rectangle_only_contains_left_and_top_edges() {
        for (x, y) in [(1034, 180), (1133, 279), (1084, 230)] {
            assert_eq!(observe_location(3160, 40, 3, x, y), Some(true));
        }
        for (x, y) in [(1033, 180), (1134, 180), (1034, 179), (1034, 280)] {
            assert_eq!(observe_location(3160, 40, 3, x, y), Some(false));
        }
        assert_eq!(observe_location(3160, 40, 1, 1084, 230), Some(false));
        assert_eq!(observe_location(3160, 39, 3, 1084, 230), Some(false));
    }

    #[test]
    fn both_original_npc_destinations_use_inclusive_padded_axes() {
        for (area, x, y) in [(1, 1330, 163), (3, 599, 124)] {
            for (dx, dy) in [(0, 0), (-390, -290), (390, 290)] {
                assert_eq!(observe_location(3162, 40, area, x + dx, y + dy), Some(true));
            }
            for (dx, dy) in [(-391, 0), (391, 0), (0, -291), (0, 291)] {
                assert_eq!(
                    observe_location(3162, 40, area, x + dx, y + dy),
                    Some(false)
                );
            }
        }
        assert_eq!(observe_location(3162, 40, 2, 599, 124), Some(false));
        assert_eq!(observe_location(3162, 39, 3, 599, 124), Some(false));
    }

    #[test]
    fn unknown_steps_and_extreme_points_are_not_observed_as_matching() {
        assert_eq!(observe_location(3161, 40, 3, 599, 124), None);
        assert_eq!(
            observe_location(3162, 40, 1, i32::MIN, i32::MAX),
            Some(false)
        );
        assert_eq!(
            observe_location(3160, 40, 3, i32::MAX, i32::MIN),
            Some(false)
        );
    }
}
