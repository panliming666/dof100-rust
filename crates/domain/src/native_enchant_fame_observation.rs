//! Fixed fd72 GrowthDungeons.Fame.cs GrowthCardValue contribution.
//! Independently observed source lookup fields only; no equipment, pet,
//! enchant operation, role, permission, complete fame or state write.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedCardFameRule<'a> {
    Unknown,
    Missing,
    Source { slot: i32, values: &'a [i32] },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedModCardFame {
    Unknown,
    Missing,
    Source {
        fame: i32,
        /// Observed matching source bead card and its exact title/ordinary
        /// part classification, not a wear or item-use permission.
        matching_bead: Option<bool>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedEnchantLocation {
    OrdinaryEquipment,
    Title,
    Pet,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedEnchantFame<'a> {
    pub location: ObservedEnchantLocation,
    pub card: u32,
    pub stage: u8,
    pub original_rule: ObservedCardFameRule<'a>,
    /// Source fallback table/associated bead observation at this location.
    pub mod_fallback: ObservedModCardFame,
    /// Original equipment ShowCard observation. Not used for pet enchant.
    pub shown_equipment_card: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EnchantFameComponent {
    Unobserved,
    Known {
        fame: i32,
        /// Unknown when an actual zero source value has an unknown ShowCard
        /// observation. Source pet missing flag instead uses nonzero card ID.
        missing_source: Option<bool>,
    },
}

/// Preserve original lookup priority: a matching native rule/stage is used
/// even if its value is zero. Only otherwise may exact stage-zero Mod card
/// fallback contribute. The original fallback has ordinary/title parts only.
pub fn observe_enchant_fame(observed: ObservedEnchantFame<'_>) -> EnchantFameComponent {
    use EnchantFameComponent::*;
    let slot = match observed.location {
        ObservedEnchantLocation::OrdinaryEquipment => 0,
        ObservedEnchantLocation::Title => 17,
        ObservedEnchantLocation::Pet => 26,
    };
    let native = match observed.original_rule {
        ObservedCardFameRule::Unknown => return Unobserved,
        ObservedCardFameRule::Missing => None,
        ObservedCardFameRule::Source {
            slot: source_slot,
            values,
        } => {
            if source_slot == slot {
                values.get(usize::from(observed.stage)).copied()
            } else {
                None
            }
        }
    };
    let fame = if let Some(value) = native {
        value
    } else if observed.stage != 0 || slot == 26 {
        0
    } else {
        match observed.mod_fallback {
            ObservedModCardFame::Unknown => return Unobserved,
            ObservedModCardFame::Missing => 0,
            ObservedModCardFame::Source {
                fame,
                matching_bead: Some(true),
            } => fame,
            ObservedModCardFame::Source {
                matching_bead: Some(false),
                ..
            } => 0,
            ObservedModCardFame::Source {
                matching_bead: None,
                ..
            } => return Unobserved,
        }
    };
    let missing_source = if fame != 0 {
        Some(false)
    } else if slot == 26 {
        Some(observed.card != 0)
    } else {
        observed.shown_equipment_card
    };
    Known {
        fame,
        missing_source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(fame: i32, missing: bool) -> EnchantFameComponent {
        EnchantFameComponent::Known {
            fame,
            missing_source: Some(missing),
        }
    }

    #[test]
    fn source_native_precedence_slot_stage_and_zero_value() {
        let mut seen = ObservedEnchantFame {
            location: ObservedEnchantLocation::Title,
            card: 1,
            stage: 0,
            original_rule: ObservedCardFameRule::Source {
                slot: 17,
                values: &[0, 7],
            },
            mod_fallback: ObservedModCardFame::Source {
                fame: 9,
                matching_bead: Some(true),
            },
            shown_equipment_card: Some(true),
        };
        assert_eq!(observe_enchant_fame(seen), known(0, true));
        seen.stage = 1;
        assert_eq!(observe_enchant_fame(seen), known(7, false));
        seen.stage = 2;
        assert_eq!(observe_enchant_fame(seen), known(0, true));
        seen.stage = 0;
        seen.location = ObservedEnchantLocation::OrdinaryEquipment;
        assert_eq!(observe_enchant_fame(seen), known(9, false));
        seen.mod_fallback = ObservedModCardFame::Source {
            fame: 9,
            matching_bead: Some(false),
        };
        assert_eq!(observe_enchant_fame(seen), known(0, true));
        seen.original_rule = ObservedCardFameRule::Unknown;
        assert_eq!(observe_enchant_fame(seen), EnchantFameComponent::Unobserved);
    }

    #[test]
    fn pet_zero_missing_is_not_equipment_showcard_or_mod_fallback() {
        let mut seen = ObservedEnchantFame {
            location: ObservedEnchantLocation::Pet,
            card: 1,
            stage: 0,
            original_rule: ObservedCardFameRule::Missing,
            mod_fallback: ObservedModCardFame::Unknown,
            shown_equipment_card: None,
        };
        assert_eq!(observe_enchant_fame(seen), known(0, true));
        seen.card = 0;
        assert_eq!(observe_enchant_fame(seen), known(0, false));
        seen.original_rule = ObservedCardFameRule::Source {
            slot: 26,
            values: &[7],
        };
        assert_eq!(observe_enchant_fame(seen), known(7, false));
        seen.location = ObservedEnchantLocation::OrdinaryEquipment;
        seen.mod_fallback = ObservedModCardFame::Missing;
        assert_eq!(
            observe_enchant_fame(seen),
            EnchantFameComponent::Known {
                fame: 0,
                missing_source: None
            }
        );
    }
}
