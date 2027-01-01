//! Source-aligned display labels for an already observed Flower result only.
//! Fixed C# fd72e69992bcdf9cf46257469944832420df8a28:
//! Activities03/GameServer.FlowerAttendance.cs 9c573885c5165882f303108b8de3ccc3f887f8da
//! DanjinAndFlower.Pvf.cs 23d7191f1b821146b24847f06cd0cd3417464056
//! Does not infer dates, mutate progress, authorize claims, or generate rewards.

const DAILY_SLOTS: i32 = 32;
const BOUQUET_THRESHOLDS: [i32; 4] = [8, 16, 24, 32];

/// Numeric labels from the source's post-operation milestone text, only
/// for a separately observed successful single attendance result. The
/// values are observations, not a plan, authorization, or reward decision.
/// The paid mask must already have been observed after source normalization.
pub fn observed_bouquet_crossing_labels(
    before_count: Option<i32>,
    after_count: Option<i32>,
    observed_paid: Option<i32>,
) -> Option<Vec<i32>> {
    let (before, after, paid) = (before_count?, after_count?, observed_paid?);
    // A known normal single result in source is strictly forward, at most
    // two slots, and capped at 32. Do not derive a result from date or rules.
    if !(0..DAILY_SLOTS).contains(&before)
        || !(1..=DAILY_SLOTS).contains(&after)
        || after <= before
        || after - before > 2
        || paid < 0
    {
        return None;
    }
    Some(
        BOUQUET_THRESHOLDS
            .iter()
            .enumerate()
            .filter(|&(i, &threshold)| {
                before < threshold && threshold <= after && paid & (1 << i) == 0
            })
            .map(|(_, &threshold)| threshold)
            .collect(),
    )
}

#[cfg(test)]
mod crossing_label_tests {
    use super::*;

    #[test]
    fn original_only_new_crossed_unmarked_labels() {
        // Synthetic already-observed numeric pairs, not attendance facts.
        for (i, threshold) in [8, 16, 24, 32].into_iter().enumerate() {
            for before in [threshold - 2, threshold - 1] {
                assert_eq!(
                    observed_bouquet_crossing_labels(Some(before), Some(threshold), Some(0)),
                    Some(vec![threshold])
                );
                assert_eq!(
                    observed_bouquet_crossing_labels(Some(before), Some(threshold), Some(1 << i)),
                    Some(vec![])
                );
            }
        }
        assert_eq!(
            observed_bouquet_crossing_labels(Some(8), Some(9), Some(0)),
            Some(vec![])
        );
        assert_eq!(
            observed_bouquet_crossing_labels(Some(15), Some(17), Some(0)),
            Some(vec![16])
        );
        // Older milestones never appear in this post-operation label.
        assert_eq!(
            observed_bouquet_crossing_labels(Some(31), Some(32), Some(1 << 16)),
            Some(vec![32])
        );
    }

    #[test]
    fn unknown_or_inconsistent_observations_do_not_create_labels() {
        for (before, after, paid) in [
            (None, Some(8), Some(0)),
            (Some(7), None, Some(0)),
            (Some(7), Some(8), None),
            (Some(7), Some(8), Some(-1)),
            (Some(-1), Some(1), Some(0)),
            (Some(32), Some(33), Some(0)),
            (Some(8), Some(8), Some(0)),
            (Some(8), Some(7), Some(0)),
            (Some(7), Some(10), Some(0)),
            (Some(i32::MIN), Some(i32::MAX), Some(0)),
        ] {
            assert_eq!(observed_bouquet_crossing_labels(before, after, paid), None);
        }
    }
}
