//! Fixed fd72 Aeterna disguise observation timing.
//! AeternaCN.Disguise.cs Waiting and Active use the original use timestamp;
//! re-announcing an observed appearance does not restart either interval.
//! No clock, effect creation, selection, actor, eligibility, inventory or write.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedDisguiseKind {
    PendingSelection,
    ExistingSelectedAppearance,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisguiseWindowDisplay {
    UnknownObservation,
    OutsideOriginalInterval,
    WithinOriginalInterval,
}

/// Compare already observed elapsed monotonic milliseconds from the original
/// real use, not a caller-created use timestamp. This is only a detached
/// timing description, never evidence an effect exists or may be selected.
pub fn observed_disguise_interval(
    kind: Option<ObservedDisguiseKind>,
    elapsed_from_original_use_ms: Option<i64>,
) -> DisguiseWindowDisplay {
    let (Some(kind), Some(elapsed)) = (kind, elapsed_from_original_use_ms) else {
        return DisguiseWindowDisplay::UnknownObservation;
    };
    let limit = match kind {
        ObservedDisguiseKind::PendingSelection => 10_000,
        ObservedDisguiseKind::ExistingSelectedAppearance => 300_000,
    };
    if (0..limit).contains(&elapsed) {
        DisguiseWindowDisplay::WithinOriginalInterval
    } else {
        DisguiseWindowDisplay::OutsideOriginalInterval
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DisguiseWindowDisplay::*;
    use ObservedDisguiseKind::*;

    #[test]
    fn fixed_original_pending_selection_interval_boundaries() {
        for (elapsed, expected) in [
            (-1, OutsideOriginalInterval),
            (0, WithinOriginalInterval),
            (9_999, WithinOriginalInterval),
            (10_000, OutsideOriginalInterval),
            (10_001, OutsideOriginalInterval),
        ] {
            assert_eq!(
                observed_disguise_interval(Some(PendingSelection), Some(elapsed)),
                expected
            );
        }
    }

    #[test]
    fn fixed_original_existing_appearance_interval_boundaries() {
        for (elapsed, expected) in [
            (i64::MIN, OutsideOriginalInterval),
            (-1, OutsideOriginalInterval),
            (0, WithinOriginalInterval),
            (9_999, WithinOriginalInterval),
            (10_000, WithinOriginalInterval),
            (299_999, WithinOriginalInterval),
            (300_000, OutsideOriginalInterval),
            (i64::MAX, OutsideOriginalInterval),
        ] {
            assert_eq!(
                observed_disguise_interval(Some(ExistingSelectedAppearance), Some(elapsed)),
                expected
            );
        }
        // A read-only re-observation cannot reset the original use interval.
        let expired = observed_disguise_interval(Some(ExistingSelectedAppearance), Some(300_000));
        assert_eq!(expired, OutsideOriginalInterval);
        assert_eq!(
            observed_disguise_interval(Some(ExistingSelectedAppearance), Some(300_001)),
            expired
        );
    }

    #[test]
    fn missing_observation_is_not_an_active_or_pending_effect() {
        assert_eq!(
            observed_disguise_interval(None, Some(0)),
            UnknownObservation
        );
        assert_eq!(
            observed_disguise_interval(Some(PendingSelection), None),
            UnknownObservation
        );
        assert_eq!(observed_disguise_interval(None, None), UnknownObservation);
    }
}
