//! Source fd72 GrowthDungeons.Fame.cs and PurgatoryOptions.Pvf.cs:
//! observed ordinary change-ability fame tier only. This module does not
//! resolve a current owner, wear, change, roll, apply attributes, compute
//! complete fame, grant qualification, or change any state.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedPurgatoryFamily {
    Unobserved,
    NoSourceRule,
    Weapon,
    Armor,
    Eternal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedPurgatoryChange {
    Unobserved,
    AbsentOrUnmatched,
    Packed(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedPurgatoryFame {
    pub slot: u8,
    pub required_item_level: Option<u8>,
    pub item_rarity: Option<u8>,
    /// Source remodel-light branch is handled separately and never adds this tier.
    pub remodel_light_branch: Option<bool>,
    pub change: ObservedPurgatoryChange,
    /// Independently resolved fixed source rule, not inferred from the slot.
    pub family: ObservedPurgatoryFamily,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PurgatoryFameComponent {
    Known(u16),
    MissingSourceValue,
    Unobserved,
}

/// Only the independently observed source tier contribution. The fixed
/// source has 48 weapon choices, 24 armor choices and 25 eternal choices
/// (25 includes the master option). Invalid nonzero values mark a missing
/// source component; a known absent/unmatched change contributes zero.
pub fn observe_purgatory_tier_fame(observed: ObservedPurgatoryFame) -> PurgatoryFameComponent {
    use ObservedPurgatoryChange as Change;
    use ObservedPurgatoryFamily as Family;
    use PurgatoryFameComponent::*;
    if !matches!(observed.slot, 11 | 15 | 18 | 23)
        || observed.remodel_light_branch == Some(true)
        || observed
            .required_item_level
            .is_some_and(|level| level != 100)
        || observed.item_rarity.is_some_and(|rarity| rarity != 4)
        || observed.change == Change::AbsentOrUnmatched
    {
        return Known(0);
    }
    if observed.remodel_light_branch.is_none()
        || observed.required_item_level.is_none()
        || observed.item_rarity.is_none()
    {
        return Unobserved;
    }
    let Change::Packed(packed) = observed.change else {
        return Unobserved;
    };
    if packed == 0 {
        return Known(0);
    }
    match observed.family {
        Family::Unobserved => Unobserved,
        Family::NoSourceRule => MissingSourceValue,
        Family::Eternal if packed <= 25 => Known(match packed {
            1..=6 => 69,
            7..=12 => 83,
            13..=18 => 98,
            _ => 116,
        }),
        Family::Weapon if packed <= 48 && observed.slot == 11 => {
            Known([69, 83, 98, 116][((packed - 1) % 4) as usize])
        }
        Family::Armor if packed <= 24 && observed.slot != 11 => {
            Known([69, 83, 98, 116][((packed - 1) % 4) as usize])
        }
        _ => MissingSourceValue,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(slot: u8, family: ObservedPurgatoryFamily, packed: u32) -> ObservedPurgatoryFame {
        ObservedPurgatoryFame {
            slot,
            required_item_level: Some(100),
            item_rarity: Some(4),
            remodel_light_branch: Some(false),
            change: ObservedPurgatoryChange::Packed(packed),
            family,
        }
    }

    #[test]
    fn exact_source_ordinary_tier_and_eternal_master_boundaries() {
        use ObservedPurgatoryFamily::*;
        use PurgatoryFameComponent::*;
        let levels = [69, 83, 98, 116];
        for (slot, family, count) in [(11, Weapon, 48u32), (15, Armor, 24)] {
            assert_eq!(observe_purgatory_tier_fame(row(slot, family, 0)), Known(0));
            for option in 1..=count {
                assert_eq!(
                    observe_purgatory_tier_fame(row(slot, family, option)),
                    Known(levels[((option - 1) % 4) as usize]),
                );
            }
            assert_eq!(
                observe_purgatory_tier_fame(row(slot, family, count + 1)),
                MissingSourceValue
            );
        }
        for (option, expected) in [
            (1, 69),
            (6, 69),
            (7, 83),
            (12, 83),
            (13, 98),
            (18, 98),
            (19, 116),
            (24, 116),
            (25, 116),
        ] {
            assert_eq!(
                observe_purgatory_tier_fame(row(18, Eternal, option)),
                Known(expected)
            );
        }
        assert_eq!(
            observe_purgatory_tier_fame(row(18, Eternal, 26)),
            MissingSourceValue
        );
    }

    #[test]
    fn source_nonapplicable_missing_and_unknown_are_distinct() {
        use PurgatoryFameComponent::*;
        let mut observed = row(11, ObservedPurgatoryFamily::Armor, 1);
        assert_eq!(observe_purgatory_tier_fame(observed), MissingSourceValue);
        observed.slot = 15;
        observed.family = ObservedPurgatoryFamily::Weapon;
        assert_eq!(observe_purgatory_tier_fame(observed), MissingSourceValue);
        observed.family = ObservedPurgatoryFamily::NoSourceRule;
        assert_eq!(observe_purgatory_tier_fame(observed), MissingSourceValue);
        observed.change = ObservedPurgatoryChange::Packed(0);
        assert_eq!(observe_purgatory_tier_fame(observed), Known(0));
        observed.change = ObservedPurgatoryChange::Packed(1);
        observed.family = ObservedPurgatoryFamily::Unobserved;
        assert_eq!(observe_purgatory_tier_fame(observed), Unobserved);
        observed.remodel_light_branch = Some(true);
        assert_eq!(observe_purgatory_tier_fame(observed), Known(0));
        observed.remodel_light_branch = Some(false);
        observed.required_item_level = Some(90);
        assert_eq!(observe_purgatory_tier_fame(observed), Known(0));
        observed.required_item_level = Some(100);
        observed.item_rarity = None;
        assert_eq!(observe_purgatory_tier_fame(observed), Unobserved);
        observed.item_rarity = Some(4);
        observed.change = ObservedPurgatoryChange::AbsentOrUnmatched;
        assert_eq!(observe_purgatory_tier_fame(observed), Known(0));
    }
}
