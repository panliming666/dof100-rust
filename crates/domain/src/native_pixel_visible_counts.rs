//! Pixel town visible row counts from already observed complete display data.
//!
//! Fixed C# fd72, Activities03/GameServer.PixelView03.cs
//! (dfa0854365e2c78e86d8c7f703b321ddc0b8c78c), PublishPixel03Async.
//! Does not produce houses, hero unlocks, inventory, or any runtime state.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedPixelRows<'a> {
    pub complete_house_rows: usize,
    /// Number of the 16 source hero rows already observed after filtering.
    pub filtered_hero_rows: usize,
    /// One signed quantity per already observed bag entry, with no item IDs.
    pub complete_bag_quantities: &'a [i32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PixelVisibleCounts {
    pub houses: usize,
    pub heroes: usize,
    pub bag: usize,
}

/// Count the source's visible rows, not the underlying game capacity or
/// eligibility. The source sorts positive bag entries before taking 1000;
/// ordering cannot affect their number. Unknown is not an empty town.
pub fn observe_pixel_visible_counts(
    complete: Option<ObservedPixelRows<'_>>,
) -> Option<PixelVisibleCounts> {
    let complete = complete?;
    if complete.filtered_hero_rows > 16 {
        return None;
    }
    Some(PixelVisibleCounts {
        houses: complete.complete_house_rows.min(300),
        heroes: complete.filtered_hero_rows,
        bag: complete
            .complete_bag_quantities
            .iter()
            .filter(|&&count| count > 0)
            .take(1000)
            .count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_visible_house_and_hero_counts_preserve_exact_bounds() {
        for (houses, heroes, displayed) in
            [(0, 0, 0), (299, 15, 299), (300, 16, 300), (301, 16, 300)]
        {
            let rows = ObservedPixelRows {
                complete_house_rows: houses,
                filtered_hero_rows: heroes,
                complete_bag_quantities: &[],
            };
            assert_eq!(
                observe_pixel_visible_counts(Some(rows)),
                Some(PixelVisibleCounts {
                    houses: displayed,
                    heroes,
                    bag: 0
                })
            );
        }
    }

    #[test]
    fn source_visible_bag_counts_only_positive_entries_and_caps_rows() {
        for (positive, displayed) in [(0, 0), (999, 999), (1000, 1000), (1001, 1000)] {
            let mut quantities = vec![i32::MIN, -1, 0];
            quantities.extend(vec![1; positive]);
            let rows = ObservedPixelRows {
                complete_house_rows: 0,
                filtered_hero_rows: 0,
                complete_bag_quantities: &quantities,
            };
            assert_eq!(
                observe_pixel_visible_counts(Some(rows)).unwrap().bag,
                displayed
            );
        }
        let rows = ObservedPixelRows {
            complete_house_rows: 0,
            filtered_hero_rows: 0,
            complete_bag_quantities: &[i32::MAX, 0, -1, 1],
        };
        assert_eq!(observe_pixel_visible_counts(Some(rows)).unwrap().bag, 2);
    }

    #[test]
    fn unknown_or_impossible_hero_observation_is_not_an_empty_display() {
        assert_eq!(observe_pixel_visible_counts(None), None);
        let impossible = ObservedPixelRows {
            complete_house_rows: 0,
            filtered_hero_rows: 17,
            complete_bag_quantities: &[],
        };
        assert_eq!(observe_pixel_visible_counts(Some(impossible)), None);
    }
}
