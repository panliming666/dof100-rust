//! Pure original Dazzlement tower display arithmetic from fd72.
//! DazzlementCN.Pvf.cs: Limit and Keys; GameServer.DazzlementBox.cs:
//! DazzlementWindow projects the current week's depth and the selected
//! displayed box's three milestones separately. No prize, key, eligibility,
//! runtime floor, entry, task fact, clock or persistence is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DazzlementDepthDisplay {
    pub current_week_depth: u8,
    pub displayed_box_milestones: [bool; 3],
}

/// Current-week absence must be explicitly observed; unavailable data is
/// never mapped to an empty box. Both depths come from already-known facts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CurrentWeekDepthObservation {
    Absent,
    Observed(u8),
    Unavailable,
}

/// Detached display values only, not a claimable count or a tower run.
pub fn observed_depth_display(
    current_week: CurrentWeekDepthObservation,
    displayed_box_depth: Option<u8>,
) -> Option<DazzlementDepthDisplay> {
    let current_week_depth = match current_week {
        CurrentWeekDepthObservation::Absent => 0,
        CurrentWeekDepthObservation::Observed(depth) => depth,
        CurrentWeekDepthObservation::Unavailable => return None,
    };
    let depth = displayed_box_depth?;
    if current_week_depth > 7 || depth > 7 {
        return None;
    }
    Some(DazzlementDepthDisplay {
        current_week_depth,
        displayed_box_milestones: [depth >= 3, depth >= 5, depth >= 7],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_original_depth_display_all_eight_boundaries() {
        let original = [
            [false, false, false],
            [false, false, false],
            [false, false, false],
            [true, false, false],
            [true, false, false],
            [true, true, false],
            [true, true, false],
            [true, true, true],
        ];
        for (depth, milestones) in original.into_iter().enumerate() {
            let depth = depth as u8;
            assert_eq!(
                observed_depth_display(CurrentWeekDepthObservation::Observed(depth), Some(depth)),
                Some(DazzlementDepthDisplay {
                    current_week_depth: depth,
                    displayed_box_milestones: milestones,
                })
            );
        }
    }

    #[test]
    fn retained_displayed_box_is_not_current_week_depth() {
        assert_eq!(
            observed_depth_display(CurrentWeekDepthObservation::Absent, Some(7)),
            Some(DazzlementDepthDisplay {
                current_week_depth: 0,
                displayed_box_milestones: [true, true, true],
            })
        );
        assert_eq!(
            observed_depth_display(CurrentWeekDepthObservation::Observed(2), Some(5)),
            Some(DazzlementDepthDisplay {
                current_week_depth: 2,
                displayed_box_milestones: [true, true, false],
            })
        );
        assert_eq!(
            observed_depth_display(CurrentWeekDepthObservation::Observed(7), Some(1)),
            Some(DazzlementDepthDisplay {
                current_week_depth: 7,
                displayed_box_milestones: [false, false, false],
            })
        );
    }

    #[test]
    fn missing_or_out_of_catalog_depth_never_projects() {
        assert!(
            observed_depth_display(CurrentWeekDepthObservation::Unavailable, Some(0)).is_none()
        );
        assert!(observed_depth_display(CurrentWeekDepthObservation::Absent, None).is_none());
        assert!(
            observed_depth_display(CurrentWeekDepthObservation::Observed(8), Some(0)).is_none()
        );
        assert!(
            observed_depth_display(CurrentWeekDepthObservation::Observed(0), Some(8)).is_none()
        );
    }
}
