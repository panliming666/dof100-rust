//! NeoDimension observed ability-point display arithmetic.
//! Fixed fd72 source NeoDimensionCN.cs d6c988c4c5c0fa9aaf641b80d5491588626fa102,
//! Price(n), and existing allocation's remaining-point notice.
//! No allocation, reset, skill level, book, reward or eligibility is created.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAbilityPointDisplay {
    pub total_points: i32,
    pub allocated_points: i32,
    pub remaining_points: i32,
}

/// Describe the arithmetic of an independently observed book level and its
/// five existing byte-valued ability entries. A remaining-point notice is
/// only defined in the source-success range. This is not an allocation save
/// validation or authorization, and no new allocation is returned.
pub fn describe_observed_ability_points(
    observed_level: u8,
    observed_abilities: [u8; 5],
) -> Option<ObservedAbilityPointDisplay> {
    if !(1..=60).contains(&observed_level) {
        return None;
    }
    let total_points = i32::from(observed_level) * 5;
    let allocated_points = observed_abilities
        .into_iter()
        .map(|level| {
            let n = i32::from(level);
            n * (n + 1) / 2
        })
        .sum::<i32>();
    if allocated_points > total_points {
        return None;
    }
    Some(ObservedAbilityPointDisplay {
        total_points,
        allocated_points,
        remaining_points: total_points - allocated_points,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_triangular_point_arithmetic_on_observed_entries() {
        assert_eq!(
            describe_observed_ability_points(1, [0; 5]),
            Some(ObservedAbilityPointDisplay {
                total_points: 5,
                allocated_points: 0,
                remaining_points: 5,
            })
        );
        assert_eq!(
            describe_observed_ability_points(10, [1, 2, 3, 4, 5]),
            Some(ObservedAbilityPointDisplay {
                total_points: 50,
                allocated_points: 35,
                remaining_points: 15,
            })
        );
        assert_eq!(
            describe_observed_ability_points(7, [1, 2, 3, 4, 5])
                .unwrap()
                .remaining_points,
            0
        );
        assert_eq!(
            describe_observed_ability_points(60, [0; 5])
                .unwrap()
                .remaining_points,
            300
        );
    }

    #[test]
    fn pure_arithmetic_does_not_turn_overallocation_into_validity() {
        assert_eq!(describe_observed_ability_points(6, [1, 2, 3, 4, 5]), None);
        assert_eq!(describe_observed_ability_points(60, [u8::MAX; 5]), None);
        for level in [0, 61, u8::MAX] {
            assert_eq!(describe_observed_ability_points(level, [0; 5]), None);
        }
    }
}
