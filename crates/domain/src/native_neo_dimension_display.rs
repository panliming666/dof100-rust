//! Read-only source presentation arithmetic for an independently observed
//! NeoDimension book. Does not choose a relic, unlock a slot, change a book,
//! grant qualification, encode a response or mutate any game state.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedNeoDimensionDisplay {
    pub level: u8,
    /// Independently observed/catalog-resolved contributions for all eight
    /// physical slots. Zero means a known source zero contribution; None
    /// means the corresponding contribution has not been observed.
    pub slot_power: [Option<u16>; 8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NeoDimensionDisplay {
    pub rating: u8,
    pub displayed_slot_count: u8,
    pub displayed_power: Option<u16>,
}

/// Source book levels are 1..=60. Rating is capped at three, with two
/// displayed slots per tier. Original power includes all eight stored
/// slots, not merely the currently displayed tier's count. Unsupported
/// arithmetic/unknown inputs never manufacture a power value.
pub fn describe_neo_dimension_display(
    observed: &ObservedNeoDimensionDisplay,
) -> Option<NeoDimensionDisplay> {
    if !(1..=60).contains(&observed.level) {
        return None;
    }
    let rating = ((observed.level - 1) / 10).min(3);
    let displayed_slot_count = (rating + 1) * 2;
    let displayed_power = observed
        .slot_power
        .iter()
        .try_fold(u16::from(observed.level) * 5, |total, value| {
            total.checked_add((*value)?)
        });
    Some(NeoDimensionDisplay {
        rating,
        displayed_slot_count,
        displayed_power,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rating_and_slot_count_match_all_source_thresholds() {
        for (level, rating, slots) in [
            (1, 0, 2),
            (10, 0, 2),
            (11, 1, 4),
            (20, 1, 4),
            (21, 2, 6),
            (30, 2, 6),
            (31, 3, 8),
            (40, 3, 8),
            (60, 3, 8),
        ] {
            let observed = ObservedNeoDimensionDisplay {
                level,
                slot_power: [None; 8],
            };
            let result = describe_neo_dimension_display(&observed).unwrap();
            assert_eq!(
                (result.rating, result.displayed_slot_count),
                (rating, slots)
            );
            assert_eq!(result.displayed_power, None);
        }
        for level in [0, 61, u8::MAX] {
            assert!(
                describe_neo_dimension_display(&ObservedNeoDimensionDisplay {
                    level,
                    slot_power: [None; 8],
                })
                .is_none()
            );
        }
    }

    #[test]
    fn power_describes_known_all_slot_contributions_without_inventing_unknowns() {
        let mut observed = ObservedNeoDimensionDisplay {
            level: 10,
            slot_power: [Some(0); 8],
        };
        assert_eq!(
            describe_neo_dimension_display(&observed)
                .unwrap()
                .displayed_power,
            Some(50)
        );
        observed.slot_power[0] = Some(3);
        observed.slot_power[7] = Some(7);
        assert_eq!(
            describe_neo_dimension_display(&observed)
                .unwrap()
                .displayed_power,
            Some(60)
        );
        observed.slot_power[5] = None;
        assert_eq!(
            describe_neo_dimension_display(&observed)
                .unwrap()
                .displayed_power,
            None
        );
        observed.slot_power[5] = Some(u16::MAX);
        assert_eq!(
            describe_neo_dimension_display(&observed)
                .unwrap()
                .displayed_power,
            None
        );
    }
}
