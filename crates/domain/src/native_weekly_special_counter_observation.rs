//! Source-aligned read-only normalization of already observed ordinary
//! weekly special-counter fields. Fixed C#
//! fd72e69992bcdf9cf46257469944832420df8a28,
//! GameServer.FestivalWeek.cs 4126c2d00bff033e5ade5faf8e3e3d20d84d6b98,
//! WeeklyReceipts (85-99), FestivalWeek.Pvf.cs
//! bc77934456067545712faaae736f0a9f210906d8.
//! No receipt, event, state, entitlement, or actual delivery is produced.

/// Shape of an independently observed source field. Unknown observation
/// is different from an observed absent or malformed field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservedSpecialCounterField {
    Unknown,
    Absent,
    Malformed,
    Present { week: i32, daily: i32, weekly: i32 },
}

/// Return only the two source-normalized numeric observations, not a
/// receipt or a claim decision. The service week must already be known
/// independently. This function never derives it from a date or clock.
pub fn observed_special_counter_pair(
    observed_current_week: Option<i32>,
    field: ObservedSpecialCounterField,
) -> Option<(i32, i32)> {
    let week = observed_current_week.filter(|&week| week > 0)?;
    match field {
        ObservedSpecialCounterField::Unknown => None,
        ObservedSpecialCounterField::Absent | ObservedSpecialCounterField::Malformed => {
            Some((0, 0))
        }
        ObservedSpecialCounterField::Present {
            week: stamp,
            daily,
            weekly,
        } if stamp == week && daily >= 0 && weekly >= 0 => Some((daily.min(12), weekly.min(2))),
        ObservedSpecialCounterField::Present { .. } => Some((0, 0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ObservedSpecialCounterField::*;

    #[test]
    fn source_same_observed_week_nonnegative_pair_and_independent_caps() {
        for (daily, weekly, expected) in [
            (0, 0, (0, 0)),
            (11, 1, (11, 1)),
            (12, 2, (12, 2)),
            (13, 1, (12, 1)),
            (1, 3, (1, 2)),
            (i32::MAX, i32::MAX, (12, 2)),
        ] {
            assert_eq!(
                observed_special_counter_pair(
                    Some(1000),
                    Present {
                        week: 1000,
                        daily,
                        weekly
                    }
                ),
                Some(expected)
            );
        }
    }

    #[test]
    fn source_present_invalid_and_observed_missing_differ_from_unknown() {
        for field in [
            Absent,
            Malformed,
            Present {
                week: 999,
                daily: 12,
                weekly: 2,
            },
            Present {
                week: 1001,
                daily: 12,
                weekly: 2,
            },
            Present {
                week: 1000,
                daily: -1,
                weekly: 2,
            },
            Present {
                week: 1000,
                daily: 12,
                weekly: i32::MIN,
            },
        ] {
            assert_eq!(
                observed_special_counter_pair(Some(1000), field),
                Some((0, 0))
            );
        }
        assert_eq!(observed_special_counter_pair(Some(1000), Unknown), None);
        assert_eq!(observed_special_counter_pair(None, Absent), None);
        assert_eq!(observed_special_counter_pair(Some(0), Malformed), None);
    }
}
