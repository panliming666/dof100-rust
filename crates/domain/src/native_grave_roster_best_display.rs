//! Read-only original Grave Tower roster best-floor display.
//! Observations come from the existing account book; no roster identity,
//! floor, saved score, entry, reward, qualification or protocol is created.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedPreviousBest {
    Unknown,
    Absent,
    Present(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviousBestDisplay {
    Unknown,
    HiddenCurrentMember,
    Displayed(u8),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GraveRosterBestDisplay {
    /// At most six existing members in their observed source order.
    pub member_bests: Vec<u8>,
    pub previous_best: PreviousBestDisplay,
}

fn displayed_best(value: i32) -> u8 {
    value.clamp(0, 100) as u8
}

/// Describe the fixed original roster best-floor display. Membership is an
/// independently observed presentation fact, not an eligibility predicate.
/// A prior best is hidden for current members; for a known nonmember an
/// observed absent previous entry displays zero. Unknown stays unknown.
pub fn describe_grave_roster_bests(
    observed_member_bests: &[i32],
    selected_is_current_member: Option<bool>,
    observed_previous: ObservedPreviousBest,
) -> GraveRosterBestDisplay {
    let previous_best = match (selected_is_current_member, observed_previous) {
        (Some(true), _) => PreviousBestDisplay::HiddenCurrentMember,
        (Some(false), ObservedPreviousBest::Absent) => PreviousBestDisplay::Displayed(0),
        (Some(false), ObservedPreviousBest::Present(value)) => {
            PreviousBestDisplay::Displayed(displayed_best(value))
        }
        _ => PreviousBestDisplay::Unknown,
    };
    GraveRosterBestDisplay {
        member_bests: observed_member_bests
            .iter()
            .take(6)
            .map(|&value| displayed_best(value))
            .collect(),
        previous_best,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_floor_display_clamps_and_keeps_source_first_six_order() {
        let display = describe_grave_roster_bests(
            &[9, -1, 102, 20, 5, 100, 99],
            Some(true),
            ObservedPreviousBest::Present(75),
        );
        assert_eq!(display.member_bests, [9, 0, 100, 20, 5, 100]);
        assert_eq!(
            display.previous_best,
            PreviousBestDisplay::HiddenCurrentMember
        );
    }

    #[test]
    fn prior_best_requires_known_nonmembership_and_observed_record() {
        use ObservedPreviousBest::*;
        for (membership, previous, expected) in [
            (
                Some(false),
                Present(130),
                PreviousBestDisplay::Displayed(100),
            ),
            (Some(false), Present(-2), PreviousBestDisplay::Displayed(0)),
            (Some(false), Absent, PreviousBestDisplay::Displayed(0)),
            (Some(false), Unknown, PreviousBestDisplay::Unknown),
            (None, Present(30), PreviousBestDisplay::Unknown),
            (
                Some(true),
                Unknown,
                PreviousBestDisplay::HiddenCurrentMember,
            ),
        ] {
            let display = describe_grave_roster_bests(&[], membership, previous);
            assert!(display.member_bests.is_empty());
            assert_eq!(display.previous_best, expected);
        }
    }
}
