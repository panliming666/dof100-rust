//! Read-only Elf Forest chance display, not an entry or reward allowance.
//! Fixed fd72 GameServer.ElfProgress.cs 63ed21d77027ca092b34a26bc76bee5dce8d02ff
//! ForestProgress.Available; ElfForest.Pvf.cs ab5e0489f548c79b322edb951590086f2e6cb07c
//! Daily=1, Capacity=3; GameServer.ElfForest.cs 424672d9cb61f83b5f5981a79747579f79bf9f82
//! display validation. No day is sampled, no chance or state is created.

const SOURCE_DATEONLY_MAX_DAY: i32 = 3_652_058;

/// Project an independently observed source record's displayed count.
/// A negative saved-day sentinel is a fresh-history display, not a grant.
/// Future dates and invalid observed counts have no source display.
/// The output never establishes entry or reward qualification.
pub fn observed_forest_chance_display(
    saved_day: i32,
    saved_chances: i32,
    observed_day: i32,
) -> Option<u8> {
    if !(0..=SOURCE_DATEONLY_MAX_DAY).contains(&observed_day)
        || saved_day > observed_day
        || !(0..=3).contains(&saved_chances)
    {
        return None;
    }
    if saved_day < 0 {
        return Some(1);
    }
    Some((saved_chances + observed_day - saved_day).min(3) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_same_day_and_past_day_display_are_capped_source_values() {
        for count in 0..=3 {
            assert_eq!(
                observed_forest_chance_display(100, count, 100),
                Some(count as u8)
            );
            for elapsed in 1..=5 {
                assert_eq!(
                    observed_forest_chance_display(100, count, 100 + elapsed),
                    Some((count + elapsed).min(3) as u8)
                );
            }
        }
        assert_eq!(
            observed_forest_chance_display(0, 0, SOURCE_DATEONLY_MAX_DAY),
            Some(3)
        );
    }

    #[test]
    fn initial_observation_has_no_retroactive_count_and_invalid_records_do_not_project() {
        assert_eq!(
            observed_forest_chance_display(-1, 0, SOURCE_DATEONLY_MAX_DAY),
            Some(1)
        );
        assert_eq!(observed_forest_chance_display(i32::MIN, 3, 100), Some(1));
        assert_eq!(observed_forest_chance_display(101, 0, 100), None);
        assert_eq!(observed_forest_chance_display(100, -1, 100), None);
        assert_eq!(observed_forest_chance_display(-1, 4, 100), None);
        assert_eq!(observed_forest_chance_display(-1, 0, -1), None);
        assert_eq!(
            observed_forest_chance_display(-1, 0, SOURCE_DATEONLY_MAX_DAY + 1),
            None
        );
    }
}
