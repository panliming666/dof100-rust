//! A029 first-pass ordinary progress observation, fixed FD72
//! GameServer.BladeSong.cs fea931d8da70e586f8f776618250db3d06f8b32d
//! RefreshBladeSongProgress (250-278), BladeSongCatalog.cs
//! c16cea7d1c37d7fe3bffb76bb91e519281b8614f.
//! The observed post-reset row and independently observed derived number
//! are compared only. No objective, member, level, eligibility or action
//! is inferred; no row, reward, or game state is produced.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservedOrdinaryMissionProgress {
    pub progress: i32,
    pub claimed: bool,
}

/// The original first-pass comparison differs from the later aggregate
/// pass: progress may rise even on an already marked row, but the flag
/// itself is unchanged here. The known ordinary static/login rows below
/// are deliberately separate from dungeon, raid, and aggregate rows.
/// A derived number is an actual independent observation, not computed
/// from a role or a task condition by this helper.
pub fn matches_observed_ordinary_mission_progress(
    id: i32,
    before: Option<ObservedOrdinaryMissionProgress>,
    derived: Option<i32>,
    after: Option<ObservedOrdinaryMissionProgress>,
) -> Option<bool> {
    let (before, derived, after) = (before?, derived?, after?);
    if before.progress < 0 || derived < 0 {
        return None;
    }
    match id {
        // First daily row can remain at the stored value if the source
        // did not observe a town entry.
        1 if derived == 1 || derived == before.progress => {}
        // Ordinary static source conditions have a numeric 0/1 result.
        7 | 8 | 9 | 10 | 12 | 14 | 19 if (0..=1).contains(&derived) => {}
        // For the normal level-100 source refresh, the existing row's
        // separately observed level-derived value is 100.
        17 if derived == 100 => {}
        _ => return None,
    }
    Some(after.progress == before.progress.max(derived) && after.claimed == before.claimed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(progress: i32, claimed: bool) -> Option<ObservedOrdinaryMissionProgress> {
        Some(ObservedOrdinaryMissionProgress { progress, claimed })
    }

    #[test]
    fn original_ordinary_first_pass_max_and_observed_mark_preservation() {
        for id in [7, 8, 9, 10, 12, 14, 19] {
            for marked in [false, true] {
                for (before, derived, after) in [(0, 0, 0), (0, 1, 1), (1, 0, 1), (2, 1, 2)] {
                    assert_eq!(
                        matches_observed_ordinary_mission_progress(
                            id,
                            row(before, marked),
                            Some(derived),
                            row(after, marked)
                        ),
                        Some(true)
                    );
                    assert_eq!(
                        matches_observed_ordinary_mission_progress(
                            id,
                            row(before, marked),
                            Some(derived),
                            row(after, !marked)
                        ),
                        Some(false)
                    );
                }
            }
        }
        assert_eq!(
            matches_observed_ordinary_mission_progress(1, row(0, false), Some(0), row(0, false)),
            Some(true)
        );
        assert_eq!(
            matches_observed_ordinary_mission_progress(1, row(0, true), Some(1), row(1, true)),
            Some(true)
        );
        assert_eq!(
            matches_observed_ordinary_mission_progress(
                17,
                row(99, false),
                Some(100),
                row(100, false)
            ),
            Some(true)
        );
        assert_eq!(
            matches_observed_ordinary_mission_progress(
                17,
                row(i32::MAX, true),
                Some(100),
                row(i32::MAX, true)
            ),
            Some(true)
        );
        assert_eq!(
            matches_observed_ordinary_mission_progress(
                17,
                row(99, false),
                Some(100),
                row(99, false)
            ),
            Some(false)
        );
    }

    #[test]
    fn unknown_or_separate_row_observations_are_not_inferred() {
        for (id, derived) in [
            (0, 0),
            (2, 1),
            (6, 4),
            (11, 4),
            (16, 1),
            (49, 1),
            (7, 2),
            (8, -1),
            (17, 99),
        ] {
            assert_eq!(
                matches_observed_ordinary_mission_progress(
                    id,
                    row(0, false),
                    Some(derived),
                    row(0, false)
                ),
                None
            );
        }
        assert_eq!(
            matches_observed_ordinary_mission_progress(7, None, Some(1), row(1, false)),
            None
        );
        assert_eq!(
            matches_observed_ordinary_mission_progress(7, row(0, false), None, row(1, false)),
            None
        );
        assert_eq!(
            matches_observed_ordinary_mission_progress(7, row(0, false), Some(1), None),
            None
        );
        assert_eq!(
            matches_observed_ordinary_mission_progress(7, row(-1, false), Some(1), row(1, false)),
            None
        );
    }
}
