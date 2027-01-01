//! Fixed fd72 GuildBenefits read-only bonus aggregation.
//! The original resolved active common and own groups use the maximum
//! within each group and add those two maxima. This module does not
//! decide guild membership, expiry, contracts, activity, or eligibility.
//! No effect application, crafting chance, RNG, inventory or write.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedBenefitCategory {
    Reinforce,
    Forge,
    Emblem,
    Amplification,
}

fn valid(category: ObservedBenefitCategory, value: u8) -> bool {
    use ObservedBenefitCategory::*;
    match category {
        Reinforce | Forge => (1..=5).contains(&value),
        Emblem => value == 5,
        Amplification => (2..=5).contains(&value),
    }
}

/// Detached numerical observation. The two lists must be independently
/// resolved existing active source records for the specified category:
/// guild-common and this role's own only. No other member's data is
/// accepted. Some(empty) is observed absence; None is unknown.
pub fn describe_observed_benefit_total(
    category: ObservedBenefitCategory,
    common: Option<&[u8]>,
    own: Option<&[u8]>,
) -> Option<u8> {
    let common = common?;
    let own = own?;
    if common
        .iter()
        .chain(own)
        .any(|&value| !valid(category, value))
    {
        return None;
    }
    Some(common.iter().copied().max().unwrap_or(0) + own.iter().copied().max().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ObservedBenefitCategory::*;

    #[test]
    fn source_group_maxima_are_combined_not_all_rows_summed() {
        assert_eq!(
            describe_observed_benefit_total(Reinforce, Some(&[1, 5, 2]), Some(&[3, 4])),
            Some(9)
        );
        assert_eq!(
            describe_observed_benefit_total(Forge, Some(&[5, 5]), Some(&[5, 5])),
            Some(10)
        );
        assert_eq!(
            describe_observed_benefit_total(Emblem, Some(&[5, 5]), Some(&[])),
            Some(5)
        );
        assert_eq!(
            describe_observed_benefit_total(Amplification, Some(&[2, 3]), Some(&[2, 5])),
            Some(8)
        );
        for category in [Reinforce, Forge, Emblem, Amplification] {
            assert_eq!(
                describe_observed_benefit_total(category, Some(&[]), Some(&[])),
                Some(0)
            );
        }
    }

    #[test]
    fn unknown_or_out_of_source_value_never_becomes_a_bonus() {
        assert!(describe_observed_benefit_total(Reinforce, None, Some(&[1])).is_none());
        assert!(describe_observed_benefit_total(Forge, Some(&[1]), None).is_none());
        for (category, value) in [
            (Reinforce, 0),
            (Reinforce, 6),
            (Forge, 255),
            (Emblem, 4),
            (Amplification, 1),
            (Amplification, 6),
        ] {
            assert!(describe_observed_benefit_total(category, Some(&[value]), Some(&[])).is_none());
            assert!(describe_observed_benefit_total(category, Some(&[]), Some(&[value])).is_none());
        }
    }
}
