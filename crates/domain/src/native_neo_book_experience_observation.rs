//! NeoDimension book experience comparison of independently observed values.
//! Fixed fd72 NeoDimensionCN.cs d6c988c4c5c0fa9aaf641b80d5491588626fa102,
//! Book.Experience and NeoDimensionCatalog.Pvf.cs
//! 0afc2698d572506682036e51ab0827779d1562d0, NextExperience.
//! This compares an existing result; it never generates a new book or level.

const NEXT_EXPERIENCE: [i32; 60] = [
    100000, 106000, 112360, 119102, 126248, 133823, 141852, 150363, 159385, 168948, 179085, 189830,
    201220, 213293, 226090, 239656, 254035, 269277, 285434, 302560, 320714, 339956, 360354, 381975,
    404893, 429187, 454938, 482235, 511169, 541839, 574349, 608810, 645339, 684059, 725103, 768609,
    814725, 863609, 915425, 970351, 1028572, 1090286, 1155703, 1225045, 1298548, 1376461, 1459049,
    1546592, 1639387, 1737750, 1842015, 1952536, 2069689, 2193870, 2325502, 2465032, 2612934,
    2769710, 2935893, 3112046,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedBookExperience {
    pub level: u8,
    pub experience: i32,
}

fn canonical_observation(observed: ObservedBookExperience) -> bool {
    match observed.level {
        1..=59 => {
            (0..NEXT_EXPERIENCE[usize::from(observed.level - 1)]).contains(&observed.experience)
        }
        60 => observed.experience == 0,
        _ => false,
    }
}

/// Compare independently observed book values and source increment. No
/// increment, prospective level, eligibility, award or persistence plan is returned.
pub fn matches_observed_book_experience(
    before: ObservedBookExperience,
    after: ObservedBookExperience,
    observed_increment: i32,
) -> bool {
    if observed_increment < 0
        || !canonical_observation(before)
        || !canonical_observation(after)
        || after.level < before.level
    {
        return false;
    }
    let Some(total) = before.experience.checked_add(observed_increment) else {
        return false;
    };
    let mut remainder = total;
    for old_level in before.level..after.level {
        remainder -= NEXT_EXPERIENCE[usize::from(old_level - 1)];
        if remainder < 0 {
            return false;
        }
    }
    if after.level == 60 {
        // Source discards local book EXP after reaching level 60.
        after.experience == 0
    } else {
        remainder == after.experience
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed(level: u8, experience: i32) -> ObservedBookExperience {
        ObservedBookExperience { level, experience }
    }

    #[test]
    fn observed_threshold_and_multi_level_remainders_match_source() {
        assert!(matches_observed_book_experience(
            observed(1, 99_999),
            observed(1, 99_999),
            0
        ));
        assert!(matches_observed_book_experience(
            observed(1, 99_999),
            observed(2, 0),
            1
        ));
        assert!(matches_observed_book_experience(
            observed(1, 0),
            observed(3, 1),
            206_001
        ));
        assert!(!matches_observed_book_experience(
            observed(1, 0),
            observed(2, 0),
            206_001
        ));
        assert!(!matches_observed_book_experience(
            observed(1, 99_999),
            observed(2, 0),
            0
        ));
        for level in 1..60 {
            let threshold = NEXT_EXPERIENCE[usize::from(level - 1)];
            assert!(matches_observed_book_experience(
                observed(level, threshold - 1),
                observed(level + 1, 0),
                1
            ));
            assert!(!matches_observed_book_experience(
                observed(level, threshold - 1),
                observed(level + 1, 0),
                0
            ));
        }
    }

    #[test]
    fn observed_cap_discard_and_bad_values_are_distinct() {
        assert!(matches_observed_book_experience(
            observed(59, 2_935_892),
            observed(60, 0),
            1
        ));
        assert!(matches_observed_book_experience(
            observed(59, 2_935_892),
            observed(60, 0),
            50
        ));
        assert!(matches_observed_book_experience(
            observed(60, 0),
            observed(60, 0),
            123
        ));
        assert!(!matches_observed_book_experience(
            observed(60, 0),
            observed(60, 1),
            1
        ));
        assert!(!matches_observed_book_experience(
            observed(2, 0),
            observed(1, 0),
            0
        ));
        assert!(!matches_observed_book_experience(
            observed(1, 1),
            observed(60, 0),
            i32::MAX
        ));
        assert!(!matches_observed_book_experience(
            observed(1, 0),
            observed(1, 0),
            -1
        ));
    }
}
