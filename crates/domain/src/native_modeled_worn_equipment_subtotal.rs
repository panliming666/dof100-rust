//! Read-only subtotal of independently observed ordinary worn equipment
//! components. Source fd72 GrowthDungeons.Fame.cs / WornFame.cs.
//! This deliberately excludes enchantments, sockets, set effects, avatar,
//! pet, medal, rune, jade, collection and other special change abilities.
//! No character, inventory, lookup, total fame, permission or mutation.
use crate::{
    native_light_craft_fame_display::{
        ObservedLightCraftFame, ObservedMatchingCraftGrade, observe_light_craft_contribution,
    },
    native_remodel_craft_fame_display::{ObservedRemodelCraft, observe_remodel_craft_fame},
    native_secondary_weapon_fame_display::{
        ObservedSecondaryWeapon, observe_secondary_weapon_contribution,
    },
    native_worn_craft_display::observed_nonremodel_craft_fame,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedBasis {
    /// Original explicit negative Fame metadata excludes the entire row.
    SourceExcluded,
    /// Independently observed source inclusion, selected basis and extra.
    SourceIncluded {
        basis: Option<i32>,
        extra: Option<i32>,
    },
    UnknownInclusion,
}

/// Public source numeric observations, not item IDs or metadata lookups.
/// Some(0) means the complete source lookup returned zero; None means the
/// corresponding source lookup has not been established.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ObservedSourceFameFields {
    pub direct: Option<i32>,
    pub title: Option<i32>,
    pub fallback_power: Option<i32>,
    pub extra: Option<i32>,
}

/// Source GrowthFame precedence: negative explicit value excludes the
/// entire worn row. Positive direct wins, then positive title only at slot
/// 17, then the independent fallback. Unknown higher precedence never
/// permits a speculative lower-precedence result.
pub fn select_observed_source_basis(
    slot: u8,
    fields: ObservedSourceFameFields,
) -> Result<ObservedBasis, SubtotalError> {
    if !(11..=23).contains(&slot) {
        return Err(SubtotalError::UnsupportedSlot);
    }
    let Some(direct) = fields.direct else {
        return Ok(ObservedBasis::UnknownInclusion);
    };
    if direct < 0 {
        return Ok(ObservedBasis::SourceExcluded);
    }
    let basis = if direct > 0 {
        Some(direct)
    } else if slot == 17 {
        match fields.title {
            Some(title) if title > 0 => Some(title),
            Some(_) => fields.fallback_power,
            None => None,
        }
    } else {
        fields.fallback_power
    };
    Ok(ObservedBasis::SourceIncluded {
        basis,
        extra: fields.extra,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedCraftSubtotal {
    KnownAbsent,
    Ordinary {
        rarity: u8,
        upgrade_type: i32,
        rank: u8,
        forge: u8,
    },
    Remodel(ObservedRemodelCraft),
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedLightSubtotal {
    KnownNotApplicable,
    SourceLight(ObservedLightCraftFame),
    Unknown,
}

/// Each row only describes already separately observed source metadata.
/// These numbers are not a source item classifier or an authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWornSubtotalRow {
    pub slot: u8,
    pub basis: ObservedBasis,
    pub craft: ObservedCraftSubtotal,
    pub light: ObservedLightSubtotal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayedComponent {
    Known(u64),
    NotApplicable,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WornSubtotalRow {
    pub slot: u8,
    pub basis_and_extra: DisplayedComponent,
    pub craft_only: DisplayedComponent,
    pub light_only: DisplayedComponent,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ModeledWornEquipmentSubtotal {
    pub rows: Vec<WornSubtotalRow>,
    pub secondary_weapon_only: DisplayedComponent,
    /// Sum of the known selected components supplied to this comparison.
    /// This is never total fame, even when unknown_components is zero.
    pub known_modeled_subtotal: u64,
    pub unknown_components: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubtotalError {
    UnsupportedSlot,
    DuplicateSlot,
}

fn observed_basis(basis: Option<i32>, extra: Option<i32>) -> DisplayedComponent {
    match (basis, extra) {
        (Some(basis), Some(extra)) if basis >= 0 && (basis != 0 || extra != 0) => basis
            .checked_add(extra)
            .map_or(DisplayedComponent::Unknown, |value| {
                DisplayedComponent::Known(value.max(0) as u64)
            }),
        _ => DisplayedComponent::Unknown,
    }
}

fn observed_craft(slot: u8, craft: ObservedCraftSubtotal) -> DisplayedComponent {
    use DisplayedComponent::*;
    match craft {
        ObservedCraftSubtotal::KnownAbsent => NotApplicable,
        ObservedCraftSubtotal::Unknown => Unknown,
        ObservedCraftSubtotal::Ordinary {
            rarity,
            upgrade_type,
            rank,
            forge,
        } => observed_nonremodel_craft_fame(slot, rarity, upgrade_type, rank, forge)
            .map_or(Unknown, |value| Known(u64::from(value))),
        ObservedCraftSubtotal::Remodel(observed) if observed.internal_slot == slot => {
            observe_remodel_craft_fame(observed).map_or(Unknown, |value| {
                Known(u64::from(value.craft_contribution_only))
            })
        }
        ObservedCraftSubtotal::Remodel(_) => Unknown,
    }
}

fn observed_light(
    slot: u8,
    craft: ObservedCraftSubtotal,
    light: ObservedLightSubtotal,
) -> DisplayedComponent {
    use DisplayedComponent::*;
    match light {
        ObservedLightSubtotal::KnownNotApplicable => NotApplicable,
        ObservedLightSubtotal::Unknown => Unknown,
        ObservedLightSubtotal::SourceLight(observed) => {
            // Source light grade comes from that very same matching craft
            // record, never a second item's grade or a converted fame rank.
            let expected_grade = match craft {
                ObservedCraftSubtotal::KnownAbsent => ObservedMatchingCraftGrade::KnownAbsent,
                ObservedCraftSubtotal::Ordinary { rank, .. } => {
                    ObservedMatchingCraftGrade::Matching(i32::from(rank))
                }
                ObservedCraftSubtotal::Remodel(record)
                    if record.internal_slot == slot
                        && record.source_remodel_group_nonzero == Some(true) =>
                {
                    ObservedMatchingCraftGrade::Matching(i32::from(record.remodel_rank))
                }
                ObservedCraftSubtotal::Remodel(_) => return Unknown,
                ObservedCraftSubtotal::Unknown => return Unknown,
            };
            if observed.matching_craft_grade != Some(expected_grade) {
                return Unknown;
            }
            observe_light_craft_contribution(observed)
                .map_or(Unknown, |value| Known(u64::from(value.contribution_only)))
        }
    }
}

fn observed_secondary(secondary: ObservedSecondaryWeapon) -> DisplayedComponent {
    use DisplayedComponent::*;
    match observe_secondary_weapon_contribution(secondary) {
        Ok(None) => NotApplicable,
        Ok(Some(value)) => Known(value.contribution_only as u64),
        Err(_) => Unknown,
    }
}

/// Only observed rows are described. There is no inference of absent slots,
/// source metadata, omitted component classes or complete equipment state.
/// NotApplicable is independently established; Unknown never becomes Known(0).
pub fn observe_modeled_worn_equipment_subtotal(
    observed: &[ObservedWornSubtotalRow],
    secondary: ObservedSecondaryWeapon,
) -> Result<ModeledWornEquipmentSubtotal, SubtotalError> {
    use DisplayedComponent::*;
    let mut seen = [false; 13];
    let mut rows = Vec::with_capacity(observed.len().min(13));
    for row in observed {
        if !(11..=23).contains(&row.slot) {
            return Err(SubtotalError::UnsupportedSlot);
        }
        let index = usize::from(row.slot - 11);
        if seen[index] {
            return Err(SubtotalError::DuplicateSlot);
        }
        seen[index] = true;
        let (basis, craft, light) = match row.basis {
            ObservedBasis::SourceExcluded => (NotApplicable, NotApplicable, NotApplicable),
            ObservedBasis::UnknownInclusion => (Unknown, Unknown, Unknown),
            ObservedBasis::SourceIncluded { basis, extra } => (
                observed_basis(basis, extra),
                observed_craft(row.slot, row.craft),
                observed_light(row.slot, row.craft, row.light),
            ),
        };
        rows.push(WornSubtotalRow {
            slot: row.slot,
            basis_and_extra: basis,
            craft_only: craft,
            light_only: light,
        });
    }
    let secondary_weapon_only = observed_secondary(secondary);
    let mut known_modeled_subtotal = 0;
    let mut unknown_components = 0;
    for component in rows
        .iter()
        .flat_map(|row| [row.basis_and_extra, row.craft_only, row.light_only])
        .chain(std::iter::once(secondary_weapon_only))
    {
        match component {
            Known(value) => known_modeled_subtotal += value,
            Unknown => unknown_components += 1,
            NotApplicable => {}
        }
    }
    Ok(ModeledWornEquipmentSubtotal {
        rows,
        secondary_weapon_only,
        known_modeled_subtotal,
        unknown_components,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_light_craft_fame_display::ObservedLightOptions;

    fn row(slot: u8, basis: i32) -> ObservedWornSubtotalRow {
        ObservedWornSubtotalRow {
            slot,
            basis: ObservedBasis::SourceIncluded {
                basis: Some(basis),
                extra: Some(0),
            },
            craft: ObservedCraftSubtotal::KnownAbsent,
            light: ObservedLightSubtotal::KnownNotApplicable,
        }
    }

    #[test]
    fn known_starter_and_coat_basis_cases_are_unchanged() {
        // Numeric source examples only; no role, inventory, or entitlement.
        let mut rows = [
            row(11, 6),
            row(12, 2),
            row(13, 2),
            row(14, 2),
            row(15, 2),
            row(16, 2),
        ];
        let before =
            observe_modeled_worn_equipment_subtotal(&rows, ObservedSecondaryWeapon::KnownAbsent)
                .unwrap();
        assert_eq!(
            (before.known_modeled_subtotal, before.unknown_components),
            (16, 0)
        );
        rows[2] = row(13, 24);
        let after =
            observe_modeled_worn_equipment_subtotal(&rows, ObservedSecondaryWeapon::KnownAbsent)
                .unwrap();
        assert_eq!(
            (after.known_modeled_subtotal, after.unknown_components),
            (38, 0)
        );
    }

    #[test]
    fn ordinary_remodel_light_and_secondary_use_distinct_existing_calculators() {
        let weapon = ObservedWornSubtotalRow {
            craft: ObservedCraftSubtotal::Ordinary {
                rarity: 4,
                upgrade_type: 0,
                rank: 4,
                forge: 8,
            },
            ..row(11, 100)
        };
        let remodeled = ObservedWornSubtotalRow {
            craft: ObservedCraftSubtotal::Remodel(ObservedRemodelCraft {
                source_remodel_group_nonzero: Some(true),
                internal_slot: 12,
                rarity: 4,
                upgrade_type: 0,
                remodel_rank: 7,
                forge_rank: 0,
            }),
            light: ObservedLightSubtotal::SourceLight(ObservedLightCraftFame {
                source_default_light_nonzero: Some(true),
                matching_options: Some(ObservedLightOptions {
                    levels: [1, 2, 3],
                    source_reserved_field_zero: true,
                }),
                matching_craft_grade: Some(ObservedMatchingCraftGrade::Matching(7)),
            }),
            ..row(12, 200)
        };
        let out = observe_modeled_worn_equipment_subtotal(
            &[weapon, remodeled],
            ObservedSecondaryWeapon::SourceConfirmed {
                item_power: Some(95),
            },
        )
        .unwrap();
        assert_eq!(out.rows[0].craft_only, DisplayedComponent::Known(66));
        assert_eq!(out.rows[1].craft_only, DisplayedComponent::Known(30));
        assert_eq!(out.rows[1].light_only, DisplayedComponent::Known(76));
        assert_eq!(out.secondary_weapon_only, DisplayedComponent::Known(10));
        assert_eq!(
            (out.known_modeled_subtotal, out.unknown_components),
            (482, 0)
        );
        let inconsistent = ObservedWornSubtotalRow {
            light: ObservedLightSubtotal::SourceLight(ObservedLightCraftFame {
                source_default_light_nonzero: Some(true),
                matching_options: Some(ObservedLightOptions {
                    levels: [1, 2, 3],
                    source_reserved_field_zero: true,
                }),
                matching_craft_grade: Some(ObservedMatchingCraftGrade::Matching(6)),
            }),
            ..remodeled
        };
        let mismatch = observe_modeled_worn_equipment_subtotal(
            &[inconsistent],
            ObservedSecondaryWeapon::KnownAbsent,
        )
        .unwrap();
        assert_eq!(mismatch.rows[0].light_only, DisplayedComponent::Unknown);
        assert_eq!(
            (mismatch.known_modeled_subtotal, mismatch.unknown_components),
            (230, 1)
        );
    }

    #[test]
    fn missing_or_excluded_values_and_duplicate_slots_are_not_inferred() {
        let incomplete = ObservedWornSubtotalRow {
            basis: ObservedBasis::SourceIncluded {
                basis: None,
                extra: Some(0),
            },
            craft: ObservedCraftSubtotal::Unknown,
            light: ObservedLightSubtotal::Unknown,
            ..row(12, 100)
        };
        let excluded = ObservedWornSubtotalRow {
            basis: ObservedBasis::SourceExcluded,
            ..row(13, 200)
        };
        let out = observe_modeled_worn_equipment_subtotal(
            &[row(11, 100), incomplete, excluded],
            ObservedSecondaryWeapon::Unknown,
        )
        .unwrap();
        assert_eq!(
            (out.known_modeled_subtotal, out.unknown_components),
            (100, 4)
        );
        assert_eq!(out.rows[1].basis_and_extra, DisplayedComponent::Unknown);
        assert_eq!(
            out.rows[2].basis_and_extra,
            DisplayedComponent::NotApplicable
        );
        assert_eq!(
            observe_modeled_worn_equipment_subtotal(
                &[row(11, 100), row(11, 2)],
                ObservedSecondaryWeapon::KnownAbsent
            ),
            Err(SubtotalError::DuplicateSlot)
        );
        assert_eq!(
            observe_modeled_worn_equipment_subtotal(
                &[row(25, 100)],
                ObservedSecondaryWeapon::KnownAbsent
            ),
            Err(SubtotalError::UnsupportedSlot)
        );
    }
    #[test]
    fn source_direct_title_fallback_and_extra_precedence() {
        let fields = ObservedSourceFameFields {
            direct: Some(115),
            title: Some(93),
            fallback_power: Some(71),
            extra: Some(12),
        };
        assert_eq!(
            select_observed_source_basis(17, fields),
            Ok(ObservedBasis::SourceIncluded {
                basis: Some(115),
                extra: Some(12)
            })
        );
        let no_direct = ObservedSourceFameFields {
            direct: Some(0),
            ..fields
        };
        assert_eq!(
            select_observed_source_basis(17, no_direct),
            Ok(ObservedBasis::SourceIncluded {
                basis: Some(93),
                extra: Some(12)
            })
        );
        assert_eq!(
            select_observed_source_basis(11, no_direct),
            Ok(ObservedBasis::SourceIncluded {
                basis: Some(71),
                extra: Some(12)
            })
        );
        assert_eq!(
            select_observed_source_basis(
                17,
                ObservedSourceFameFields {
                    title: Some(0),
                    ..no_direct
                }
            ),
            Ok(ObservedBasis::SourceIncluded {
                basis: Some(71),
                extra: Some(12)
            })
        );
        assert_eq!(
            select_observed_source_basis(
                17,
                ObservedSourceFameFields {
                    direct: Some(-1),
                    ..Default::default()
                }
            ),
            Ok(ObservedBasis::SourceExcluded)
        );
    }

    #[test]
    fn unknown_higher_precedence_never_falls_back_and_known_zero_remains_distinct() {
        let unknown = ObservedSourceFameFields {
            direct: None,
            title: Some(93),
            fallback_power: Some(71),
            extra: Some(12),
        };
        assert_eq!(
            select_observed_source_basis(17, unknown),
            Ok(ObservedBasis::UnknownInclusion)
        );
        let unknown_title = ObservedSourceFameFields {
            direct: Some(0),
            title: None,
            ..unknown
        };
        assert_eq!(
            select_observed_source_basis(17, unknown_title),
            Ok(ObservedBasis::SourceIncluded {
                basis: None,
                extra: Some(12)
            })
        );
        let no_extra = ObservedSourceFameFields {
            extra: None,
            ..unknown_title
        };
        assert_eq!(
            select_observed_source_basis(11, no_extra),
            Ok(ObservedBasis::SourceIncluded {
                basis: Some(71),
                extra: None
            })
        );
        let base = select_observed_source_basis(
            11,
            ObservedSourceFameFields {
                direct: Some(0),
                title: None,
                fallback_power: Some(0),
                extra: Some(12),
            },
        )
        .unwrap();
        let out = observe_modeled_worn_equipment_subtotal(
            &[ObservedWornSubtotalRow {
                basis: base,
                ..row(11, 0)
            }],
            ObservedSecondaryWeapon::KnownAbsent,
        )
        .unwrap();
        assert_eq!(
            (out.known_modeled_subtotal, out.unknown_components),
            (12, 0)
        );
        let zero = select_observed_source_basis(
            11,
            ObservedSourceFameFields {
                direct: Some(0),
                title: None,
                fallback_power: Some(0),
                extra: Some(0),
            },
        )
        .unwrap();
        let out = observe_modeled_worn_equipment_subtotal(
            &[ObservedWornSubtotalRow {
                basis: zero,
                ..row(11, 0)
            }],
            ObservedSecondaryWeapon::KnownAbsent,
        )
        .unwrap();
        assert_eq!((out.known_modeled_subtotal, out.unknown_components), (0, 1));
        // Out-of-width synthetic metadata is unsupported, not an
        // assertion about the original implementation's overflow behavior.
        assert_eq!(
            observed_basis(Some(1), Some(-2)),
            DisplayedComponent::Known(0)
        );
        assert_eq!(
            observed_basis(Some(i32::MAX), Some(1)),
            DisplayedComponent::Unknown
        );
        assert_eq!(
            select_observed_source_basis(25, unknown),
            Err(SubtotalError::UnsupportedSlot)
        );
    }
}
