//! Read-only floor display from fixed C# GriefTowerCN.State.On, Floor and Left.
//! Source fd72e69992bcdf9cf46257469944832420df8a28,
//! GameServer.GriefTower.cs blob bb215d4312dc200ea085a297b8b776c6db9f6d40.
//! The dates and counters are existing observed facts, not a clock or entry proof.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GriefFloorDisplay {
    pub floor: u8,
    pub attempts_left: u8,
    pub cleared_today: bool,
}

/// Project existing source counters without updating the saved state or clock.
/// Source validation happens before the display-only day projection.
pub fn observed_floor_display(
    passed: i32,
    tries: i32,
    cleared: bool,
    saved_day: &str,
    observed_day: &str,
) -> Option<GriefFloorDisplay> {
    if !(0..=100).contains(&passed)
        || !(0..=2).contains(&tries)
        || saved_day
            .encode_utf16()
            .cmp(observed_day.encode_utf16())
            .is_gt()
        || (cleared && (passed == 0 || tries == 0))
    {
        return None;
    }
    let (tries, cleared_today) = if saved_day == observed_day {
        (tries, cleared)
    } else {
        (0, false)
    };
    Some(GriefFloorDisplay {
        floor: if cleared_today {
            passed as u8
        } else {
            (passed % 100 + 1) as u8
        },
        attempts_left: if cleared_today { 0 } else { (2 - tries) as u8 },
        cleared_today,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: &str = "2026-12-31";
    const PRIOR: &str = "2026-12-30";
    const NEXT: &str = "2027-01-01";

    fn view(floor: u8, attempts_left: u8, cleared_today: bool) -> Option<GriefFloorDisplay> {
        Some(GriefFloorDisplay {
            floor,
            attempts_left,
            cleared_today,
        })
    }

    #[test]
    fn same_day_floor_and_remaining_attempts_match_source() {
        for tries in 0..=2 {
            assert_eq!(
                observed_floor_display(0, tries, false, DAY, DAY),
                view(1, (2 - tries) as u8, false)
            );
        }
        assert_eq!(
            observed_floor_display(99, 1, false, DAY, DAY),
            view(100, 1, false)
        );
        assert_eq!(
            observed_floor_display(50, 1, true, DAY, DAY),
            view(50, 0, true)
        );
        assert_eq!(
            observed_floor_display(100, 2, true, DAY, DAY),
            view(100, 0, true)
        );
        assert_eq!(
            observed_floor_display(100, 2, false, DAY, DAY),
            view(1, 0, false)
        );
    }

    #[test]
    fn previous_observed_day_projects_floor_without_resetting_storage() {
        assert_eq!(
            observed_floor_display(0, 0, false, "", DAY),
            view(1, 2, false)
        );
        assert_eq!(
            observed_floor_display(49, 1, true, PRIOR, DAY),
            view(50, 2, false)
        );
        assert_eq!(
            observed_floor_display(99, 2, false, PRIOR, DAY),
            view(100, 2, false)
        );
        assert_eq!(
            observed_floor_display(100, 2, true, PRIOR, DAY),
            view(1, 2, false)
        );
    }

    #[test]
    fn invalid_source_observations_do_not_project() {
        for (passed, tries, cleared) in [
            (-1, 0, false),
            (101, 0, false),
            (1, -1, false),
            (1, 3, false),
            (0, 1, true),
            (1, 0, true),
        ] {
            assert_eq!(
                observed_floor_display(passed, tries, cleared, DAY, DAY),
                None
            );
            assert_eq!(
                observed_floor_display(passed, tries, cleared, PRIOR, DAY),
                None
            );
        }
        assert_eq!(observed_floor_display(1, 0, false, NEXT, DAY), None);
    }
}
