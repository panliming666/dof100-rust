//! Fixed fd72 BladeSongCatalog.NextLevelReward numerical label observation.
//! The existing server-owned member, actual current role, open activity,
//! and persisted mail/claim receipt are independent prerequisites.
//! This module contains no item IDs, assets, writer, route or eligibility.

const ORIGINAL_LEVEL_LABELS: [i32; 11] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 100];

/// Source #834 also uses the current=100 calculation for the next hint when
/// the same already verified member has not yet reached its next real tier.
/// These are numerical labels only; they are never a claim/grant permission.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedGrowthRewardLabels {
    pub reached_next: Option<i32>,
    pub remaining_next: Option<i32>,
}

fn source_next_label(initial: i32, claimed: i32, current: i32) -> Option<i32> {
    if !(1..=100).contains(&initial) || current < initial {
        return None;
    }
    let first = ORIGINAL_LEVEL_LABELS
        .iter()
        .copied()
        .rev()
        .find(|&level| level <= initial)
        .unwrap_or(ORIGINAL_LEVEL_LABELS[0]);
    ORIGINAL_LEVEL_LABELS
        .iter()
        .copied()
        .find(|&level| level >= first && level > claimed && level <= current)
}

/// Compare purely the two original catalog label calculations. In particular,
/// absent/invalid initial state does not imply eligibility or a recovery.
pub fn observe_growth_reward_labels(
    initial: i32,
    claimed: i32,
    current: i32,
) -> ObservedGrowthRewardLabels {
    ObservedGrowthRewardLabels {
        reached_next: source_next_label(initial, claimed, current),
        remaining_next: source_next_label(initial, claimed, 100),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_natural_initial_two_never_skips_unclaimed_tier() {
        // Exact #834 normal natural level20 sequence, only numerical labels.
        for (claimed, current, reached, remaining) in [
            (0, 9, None, Some(10)),
            (0, 10, Some(10), Some(10)),
            (0, 20, Some(10), Some(10)),
            (10, 20, Some(20), Some(20)),
            (20, 20, None, Some(30)),
            (20, 29, None, Some(30)),
            (20, 30, Some(30), Some(30)),
            (70, 86, Some(80), Some(80)),
            (80, 86, None, Some(90)),
            (80, 90, Some(90), Some(90)),
            (90, 90, None, Some(95)),
        ] {
            assert_eq!(
                observe_growth_reward_labels(2, claimed, current),
                ObservedGrowthRewardLabels {
                    reached_next: reached,
                    remaining_next: remaining,
                }
            );
        }
    }

    #[test]
    fn source_binding_level_uses_previous_threshold_and_never_lower_one() {
        // Source comment explicitly documents an existing level53 member
        // beginning with the level50 label. No old lower tier is invented.
        for (initial, claimed, current, expected) in [
            (1, 0, 9, None),
            (10, 0, 10, Some(10)),
            (53, 0, 53, Some(50)),
            (53, 50, 59, None),
            (53, 50, 60, Some(60)),
            (60, 0, 60, Some(60)),
            (86, 0, 86, Some(80)),
            (86, 80, 90, Some(90)),
            (90, 0, 90, Some(90)),
            (95, 0, 95, Some(95)),
            (100, 0, 100, Some(100)),
            (100, 100, 100, None),
        ] {
            assert_eq!(source_next_label(initial, claimed, current), expected);
        }
        for initial in [i32::MIN, -1, 0, 101, i32::MAX] {
            let observed = observe_growth_reward_labels(initial, 0, 100);
            assert_eq!(observed.reached_next, None);
            assert_eq!(observed.remaining_next, None);
        }
        assert_eq!(source_next_label(53, 0, 52), None);
        assert_eq!(source_next_label(90, 0, 89), None);
    }

    #[test]
    fn source_every_adjacent_label_remains_ordered_when_current_crosses_all() {
        // Independently written expected source tier order, no item payload.
        let expected = [10, 20, 30, 40, 50, 60, 70, 80, 90, 95, 100];
        let mut prior = 0;
        for level in expected {
            let observed = observe_growth_reward_labels(2, prior, 100);
            assert_eq!(observed.reached_next, Some(level));
            assert_eq!(observed.remaining_next, Some(level));
            prior = level;
        }
        assert_eq!(
            observe_growth_reward_labels(2, prior, 100),
            ObservedGrowthRewardLabels {
                reached_next: None,
                remaining_next: None
            }
        );
    }
}
