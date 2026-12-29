//! Detached deadline display observation only, from fixed C# 68d38fbd5
//! Activities03/GameServer.JewelWorkshop03.cs, lines 51–57.
//! No activity visibility, ring effects, eligibility, or state changes.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct JewelDeadlineDisplay {
    pub observed_unix_seconds: i64,
    pub displayed_unix_seconds: i32,
}

/// Project an already observed absolute deadline, not an active-ring decision.
/// The original timed clock keeps the raw i64; its display field saturates.
pub fn observe_jewel_deadline_display(observed_unix_seconds: i64) -> JewelDeadlineDisplay {
    JewelDeadlineDisplay {
        observed_unix_seconds,
        displayed_unix_seconds: observed_unix_seconds.clamp(0, i64::from(i32::MAX)) as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_absolute_deadline_display_saturates_without_changing_observation() {
        for (raw, displayed) in [
            (i64::MIN, 0),
            (-1, 0),
            (0, 0),
            (1, 1),
            (i64::from(i32::MAX) - 1, i32::MAX - 1),
            (i64::from(i32::MAX), i32::MAX),
            (i64::from(i32::MAX) + 1, i32::MAX),
            (i64::MAX, i32::MAX),
        ] {
            assert_eq!(
                observe_jewel_deadline_display(raw),
                JewelDeadlineDisplay {
                    observed_unix_seconds: raw,
                    displayed_unix_seconds: displayed,
                }
            );
        }
    }
}
