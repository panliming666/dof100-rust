//! Fixed fd72 Dark World board numeric display, not a progression event.
//! GameServer.DarkWorld.cs: the existing own contribution and public aggregate
//! are clamped independently. DarkDimensionCN.Pvf.cs: the aggregate target is
//! the sum of the existing twenty group weights (two each of 1 through 10).
//! No role lookup, other-account observations, clock, eligibility, next floor,
//! entry, reward, state mutation or packet.

const SOURCE_DISPLAY_TARGET: i32 = 110;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedCounter<T> {
    Absent,
    Value(T),
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DarkBoardDisplay {
    pub own_contribution: i32,
    pub public_progress: i32,
}

/// Detached source display math only. The inputs must already represent the
/// actually observed current-period own record and existing public aggregate.
/// Explicit absence displays zero; unknown data does not become zero.
pub fn observed_board_display(
    own: ObservedCounter<i64>,
    public: ObservedCounter<i32>,
) -> Option<DarkBoardDisplay> {
    let own = match own {
        ObservedCounter::Absent => 0,
        ObservedCounter::Value(value) => value,
        ObservedCounter::Unavailable => return None,
    };
    let public = match public {
        ObservedCounter::Absent => 0,
        ObservedCounter::Value(value) => value,
        ObservedCounter::Unavailable => return None,
    };
    Some(DarkBoardDisplay {
        own_contribution: own.clamp(0, i64::from(i32::MAX)) as i32,
        public_progress: public.clamp(0, SOURCE_DISPLAY_TARGET),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_original_twenty_group_display_target() {
        let original = [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10];
        assert_eq!(original.into_iter().sum::<i32>(), 110);
        assert_eq!(SOURCE_DISPLAY_TARGET, 110);
    }

    #[test]
    fn fixed_original_display_ranges_are_independent() {
        for (own, public, expected_own, expected_public) in [
            (i64::MIN, i32::MIN, 0, 0),
            (-1, -1, 0, 0),
            (0, 0, 0, 0),
            (7, 109, 7, 109),
            (i64::from(i32::MAX), 110, i32::MAX, 110),
            (i64::from(i32::MAX) + 1, 111, i32::MAX, 110),
            (i64::MAX, i32::MAX, i32::MAX, 110),
        ] {
            assert_eq!(
                observed_board_display(ObservedCounter::Value(own), ObservedCounter::Value(public)),
                Some(DarkBoardDisplay {
                    own_contribution: expected_own,
                    public_progress: expected_public
                })
            );
        }
    }

    #[test]
    fn absent_and_unknown_observations_are_distinct() {
        assert_eq!(
            observed_board_display(ObservedCounter::Absent, ObservedCounter::Absent),
            Some(DarkBoardDisplay {
                own_contribution: 0,
                public_progress: 0
            })
        );
        assert_eq!(
            observed_board_display(ObservedCounter::Absent, ObservedCounter::Value(9)),
            Some(DarkBoardDisplay {
                own_contribution: 0,
                public_progress: 9
            })
        );
        assert!(
            observed_board_display(ObservedCounter::Unavailable, ObservedCounter::Absent).is_none()
        );
        assert!(
            observed_board_display(ObservedCounter::Absent, ObservedCounter::Unavailable).is_none()
        );
    }
}
