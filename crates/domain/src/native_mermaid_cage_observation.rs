//! Read-only description of an independently observed ordinary Mermaid cage
//! event. No quest eligibility, object identity, action, or persistence is
//! established by this summary. A normal monster kill is not a cage event.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedCageEvent {
    StoreReturnedNoRow,
    StoreReturnedRow { changed: Option<bool> },
    DestroyedMarkerObserved { count: u32 },
    ChangedRowApplied,
    ActiveQuestViewObserved,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CageObservation {
    NotObserved,
    Incomplete,
    NoRowObserved,
    UnchangedRowViewObserved,
    ChangedRowViewObserved,
    Contradictory,
}

/// Describe the observed successful business ordering in the already scoped
/// original cage handler. `same_visit` is an observation label, not an owner,
/// eligibility or current-room proof. Use this only for an independently
/// identified cage event: ordinary enemy deaths and retries without a new
/// store result are outside this description. A changed row is not evidence of
/// a particular quest count, reward, or durable commit unless separately read.
pub fn describe_cage_observation(
    same_visit: Option<bool>,
    events: &[ObservedCageEvent],
) -> CageObservation {
    use CageObservation::*;
    use ObservedCageEvent::*;
    if same_visit == Some(false) {
        return Contradictory;
    }
    if same_visit.is_none() {
        return Incomplete;
    }
    match events {
        [] => NotObserved,
        [StoreReturnedNoRow] => NoRowObserved,
        [StoreReturnedNoRow, ..] => Contradictory,
        [StoreReturnedRow { .. }] => Incomplete,
        [
            StoreReturnedRow { .. },
            DestroyedMarkerObserved { count: 1 },
        ] => Incomplete,
        [
            StoreReturnedRow {
                changed: Some(true),
            },
            DestroyedMarkerObserved { count: 1 },
            ChangedRowApplied,
        ] => Incomplete,
        [
            StoreReturnedRow {
                changed: Some(true),
            },
            DestroyedMarkerObserved { count: 1 },
            ChangedRowApplied,
            ActiveQuestViewObserved,
        ] => ChangedRowViewObserved,
        [
            StoreReturnedRow {
                changed: Some(false),
            },
            DestroyedMarkerObserved { count: 1 },
            ActiveQuestViewObserved,
        ] => UnchangedRowViewObserved,
        [
            StoreReturnedRow { changed: None },
            DestroyedMarkerObserved { count: 1 },
            ActiveQuestViewObserved,
        ]
        | [
            StoreReturnedRow { changed: None },
            DestroyedMarkerObserved { count: 1 },
            ChangedRowApplied,
        ]
        | [
            StoreReturnedRow { changed: None },
            DestroyedMarkerObserved { count: 1 },
            ChangedRowApplied,
            ActiveQuestViewObserved,
        ] => Incomplete,
        _ => Contradictory,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_outcomes_describe_only_observed_marker_and_view() {
        use CageObservation::*;
        use ObservedCageEvent::*;
        let marker = DestroyedMarkerObserved { count: 1 };
        let changed = StoreReturnedRow {
            changed: Some(true),
        };
        let unchanged = StoreReturnedRow {
            changed: Some(false),
        };
        assert_eq!(describe_cage_observation(Some(true), &[]), NotObserved);
        assert_eq!(
            describe_cage_observation(Some(true), &[StoreReturnedNoRow]),
            NoRowObserved
        );
        assert_eq!(
            describe_cage_observation(Some(true), &[changed]),
            Incomplete
        );
        assert_eq!(
            describe_cage_observation(Some(true), &[changed, marker, ChangedRowApplied]),
            Incomplete
        );
        assert_eq!(
            describe_cage_observation(
                Some(true),
                &[changed, marker, ChangedRowApplied, ActiveQuestViewObserved]
            ),
            ChangedRowViewObserved
        );
        assert_eq!(
            describe_cage_observation(Some(true), &[unchanged, marker, ActiveQuestViewObserved]),
            UnchangedRowViewObserved
        );
        assert_eq!(
            describe_cage_observation(None, &[unchanged, marker, ActiveQuestViewObserved]),
            Incomplete
        );
        assert_eq!(
            describe_cage_observation(
                Some(true),
                &[
                    StoreReturnedRow { changed: None },
                    marker,
                    ActiveQuestViewObserved
                ]
            ),
            Incomplete
        );
    }

    #[test]
    fn wrong_count_order_repeat_or_visit_is_not_a_consistent_description() {
        use CageObservation::*;
        use ObservedCageEvent::*;
        let marker = DestroyedMarkerObserved { count: 1 };
        let changed = StoreReturnedRow {
            changed: Some(true),
        };
        let unchanged = StoreReturnedRow {
            changed: Some(false),
        };
        for events in [
            vec![StoreReturnedNoRow, marker],
            vec![marker, changed],
            vec![
                changed,
                DestroyedMarkerObserved { count: 2 },
                ChangedRowApplied,
                ActiveQuestViewObserved,
            ],
            vec![changed, marker, ActiveQuestViewObserved],
            vec![
                unchanged,
                marker,
                ChangedRowApplied,
                ActiveQuestViewObserved,
            ],
            vec![
                unchanged,
                marker,
                ActiveQuestViewObserved,
                ActiveQuestViewObserved,
            ],
            vec![changed, marker, marker],
        ] {
            assert_eq!(
                describe_cage_observation(Some(true), &events),
                Contradictory
            );
        }
        assert_eq!(
            describe_cage_observation(Some(false), &[unchanged, marker, ActiveQuestViewObserved]),
            Contradictory
        );
    }
}
