//! Composition of independently observed ordinary source fame branches.
//! Source fd72 GrowthDungeons.Fame.cs and WornFame.cs. This is a read-only
//! known selected subtotal, never authoritative total fame, qualification,
//! a character/owner lookup, a wear operation, or an attribute write.
use crate::{
    native_modeled_worn_equipment_subtotal::{
        ModeledWornEquipmentSubtotal, ObservedBasis, ObservedWornSubtotalRow, SubtotalError,
        observe_modeled_worn_equipment_subtotal,
    },
    native_secondary_weapon_fame_display::ObservedSecondaryWeapon,
};

#[derive(Clone, Copy, Debug)]
pub struct ObservedCoreFame<'a> {
    pub rows: &'a [ObservedWornSubtotalRow],
    pub secondary: ObservedSecondaryWeapon,
    /// Independently observed completeness of the source core row list.
    /// Not evidence of ownership, equipment acceptance, or entry rights.
    pub source_rows_complete: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedFameComponent {
    /// The source branch is independently known not to apply.
    NotApplicable,
    Known {
        value: u64,
        source_missing: bool,
    },
    /// A partially observed branch may retain explicitly known contributions.
    /// None is unavailable, not a proven zero. Keep known missing metadata.
    Unobserved {
        known_subtotal: Option<u64>,
        source_missing: bool,
    },
}

impl Default for ObservedFameComponent {
    fn default() -> Self {
        Self::Unobserved {
            known_subtotal: None,
            source_missing: false,
        }
    }
}

/// One field per independent additive source branch. In particular, the
/// existing modeled core already includes secondary weapon, not a second
/// extra contribution here. A caller must independently observe source
/// metadata and apply its per-row selection before supplying each result.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AdditionalObservedFame {
    pub amalgamation: ObservedFameComponent,
    pub worn_enchants: ObservedFameComponent,
    pub worn_purgatory: ObservedFameComponent,
    pub pet_basis: ObservedFameComponent,
    pub pet_artifacts: ObservedFameComponent,
    pub pet_enchant: ObservedFameComponent,
    pub avatars: ObservedFameComponent,
    pub medal_and_gems: ObservedFameComponent,
    pub stones_and_runes: ObservedFameComponent,
    pub real_jade: ObservedFameComponent,
    pub set_links: ObservedFameComponent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FameBranch {
    WornCore,
    Amalgamation,
    WornEnchants,
    WornPurgatory,
    PetBasis,
    PetArtifacts,
    PetEnchant,
    Avatars,
    MedalAndGems,
    StonesAndRunes,
    RealJade,
    SetLinks,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NamedFameObservation {
    pub branch: FameBranch,
    pub observation: ObservedFameComponent,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservedNormalFameSubtotal {
    pub core: Option<ModeledWornEquipmentSubtotal>,
    pub branches: [NamedFameObservation; 12],
    pub known_selected_subtotal: u64,
    pub unobserved_branches: usize,
    pub source_missing_branches: usize,
    /// Exact existing core detail, if its observation was available.
    pub core_unknown_components: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FameSubtotalError {
    Core(SubtotalError),
    Overflow,
}

/// Cohesive composition of the existing modeled worn core and the other
/// source additive branches. Each is represented exactly once. Source
/// amalgamation and set links are observed independently of direct-fame
/// row exclusion, while per-row enchants and purgatory require the source
/// included row and the respective matching craft/change observations.
/// This function neither establishes these observations nor approximates
/// any missing component. Even all-known output is not authoritative fame.
pub fn observe_normal_fame_subtotal(
    core: Option<ObservedCoreFame<'_>>,
    additional: AdditionalObservedFame,
) -> Result<ObservedNormalFameSubtotal, FameSubtotalError> {
    use FameBranch::*;
    use ObservedFameComponent::*;
    let complete = core.as_ref().and_then(|input| input.source_rows_complete);
    // Known source-missing lower bound: the source explicitly marks a
    // matching included basis/extra pair of zero or a known secondary
    // weapon whose source item power is zero. Unknown observations are
    // not evidence of either case; other missing causes may still exist.
    let core_known_source_missing = core.as_ref().is_some_and(|input| {
        input.rows.iter().any(|row| {
            matches!(
                row.basis,
                ObservedBasis::SourceIncluded {
                    basis: Some(0),
                    extra: Some(0)
                }
            )
        }) || matches!(
            input.secondary,
            ObservedSecondaryWeapon::SourceConfirmed {
                item_power: Some(0)
            }
        )
    });
    let core = core
        .map(|input| observe_modeled_worn_equipment_subtotal(input.rows, input.secondary))
        .transpose()
        .map_err(FameSubtotalError::Core)?;
    let core_unknown_components = core.as_ref().map(|value| value.unknown_components);
    let core_observation = match core.as_ref() {
        Some(value) if complete == Some(true) && value.unknown_components == 0 => Known {
            value: value.known_modeled_subtotal,
            source_missing: core_known_source_missing,
        },
        Some(value) => Unobserved {
            known_subtotal: Some(value.known_modeled_subtotal),
            source_missing: core_known_source_missing,
        },
        None => ObservedFameComponent::default(),
    };
    let branches = [
        (WornCore, core_observation),
        (Amalgamation, additional.amalgamation),
        (WornEnchants, additional.worn_enchants),
        (WornPurgatory, additional.worn_purgatory),
        (PetBasis, additional.pet_basis),
        (PetArtifacts, additional.pet_artifacts),
        (PetEnchant, additional.pet_enchant),
        (Avatars, additional.avatars),
        (MedalAndGems, additional.medal_and_gems),
        (StonesAndRunes, additional.stones_and_runes),
        (RealJade, additional.real_jade),
        (SetLinks, additional.set_links),
    ]
    .map(|(branch, observation)| NamedFameObservation {
        branch,
        observation,
    });
    let mut known_selected_subtotal = 0u64;
    let mut unobserved_branches = 0;
    let mut source_missing_branches = 0;
    for branch in &branches {
        let (known, missing) = match branch.observation {
            NotApplicable => (None, false),
            Known {
                value,
                source_missing,
            } => (Some(value), source_missing),
            Unobserved {
                known_subtotal,
                source_missing,
            } => {
                unobserved_branches += 1;
                (known_subtotal, source_missing)
            }
        };
        source_missing_branches += usize::from(missing);
        if let Some(value) = known {
            known_selected_subtotal = known_selected_subtotal
                .checked_add(value)
                .ok_or(FameSubtotalError::Overflow)?;
        }
    }
    Ok(ObservedNormalFameSubtotal {
        core,
        branches,
        known_selected_subtotal,
        unobserved_branches,
        source_missing_branches,
        core_unknown_components,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native_modeled_worn_equipment_subtotal::{
        ObservedCraftSubtotal, ObservedLightSubtotal,
    };

    fn row(slot: u8, basis: Option<i32>) -> ObservedWornSubtotalRow {
        ObservedWornSubtotalRow {
            slot,
            basis: ObservedBasis::SourceIncluded {
                basis,
                extra: Some(0),
            },
            craft: ObservedCraftSubtotal::KnownAbsent,
            light: ObservedLightSubtotal::KnownNotApplicable,
        }
    }

    #[test]
    fn observed_core_and_named_additions_preserve_partial_fame_and_provenance() {
        use ObservedFameComponent::*;
        let rows = [row(11, Some(6)), row(12, None)];
        let core = ObservedCoreFame {
            rows: &rows,
            secondary: ObservedSecondaryWeapon::KnownAbsent,
            source_rows_complete: Some(true),
        };
        let additional = AdditionalObservedFame {
            amalgamation: Known {
                value: 58,
                source_missing: false,
            },
            pet_basis: NotApplicable,
            worn_enchants: Unobserved {
                known_subtotal: Some(3),
                source_missing: true,
            },
            stones_and_runes: Known {
                value: 40,
                source_missing: true,
            },
            ..AdditionalObservedFame::default()
        };
        let result = observe_normal_fame_subtotal(Some(core), additional).unwrap();
        assert_eq!(result.known_selected_subtotal, 107);
        assert_eq!(result.core_unknown_components, Some(1));
        assert_eq!(result.unobserved_branches, 9);
        assert_eq!(result.source_missing_branches, 2);
        assert_eq!(
            result.branches[0].observation,
            Unobserved {
                known_subtotal: Some(6),
                source_missing: false
            }
        );
        assert_eq!(result.branches[4].observation, NotApplicable);
    }

    #[test]
    fn absent_observations_and_core_completeness_do_not_become_all_known() {
        let rows = [row(11, Some(6))];
        let mut core = ObservedCoreFame {
            rows: &rows,
            secondary: ObservedSecondaryWeapon::SourceConfirmed {
                item_power: Some(20),
            },
            source_rows_complete: None,
        };
        let empty = AdditionalObservedFame::default();
        let partial = observe_normal_fame_subtotal(Some(core), empty).unwrap();
        assert_eq!(partial.known_selected_subtotal, 8);
        assert_eq!(partial.unobserved_branches, 12);
        core.source_rows_complete = Some(true);
        let known = observe_normal_fame_subtotal(Some(core), empty).unwrap();
        assert_eq!(known.known_selected_subtotal, 8);
        assert_eq!(known.unobserved_branches, 11);
        assert_eq!(
            observe_normal_fame_subtotal(None, empty)
                .unwrap()
                .core_unknown_components,
            None
        );
        let excessive = AdditionalObservedFame {
            set_links: ObservedFameComponent::Known {
                value: u64::MAX,
                source_missing: false,
            },
            ..empty
        };
        assert_eq!(
            observe_normal_fame_subtotal(Some(core), excessive),
            Err(FameSubtotalError::Overflow)
        );
        let duplicates = [row(11, Some(6)), row(11, Some(6))];
        core.rows = &duplicates;
        assert_eq!(
            observe_normal_fame_subtotal(Some(core), empty),
            Err(FameSubtotalError::Core(SubtotalError::DuplicateSlot))
        );
    }

    #[test]
    fn known_source_zero_missing_is_not_an_unobserved_lookup() {
        use ObservedFameComponent::*;
        let zero = [row(11, Some(0))];
        let unknown = [row(11, None)];
        for (rows, secondary, missing) in [
            (&zero[..], ObservedSecondaryWeapon::KnownAbsent, true),
            (
                &unknown[..],
                ObservedSecondaryWeapon::SourceConfirmed {
                    item_power: Some(0),
                },
                true,
            ),
            (
                &unknown[..],
                ObservedSecondaryWeapon::SourceConfirmed { item_power: None },
                false,
            ),
            (&unknown[..], ObservedSecondaryWeapon::Unknown, false),
        ] {
            let result = observe_normal_fame_subtotal(
                Some(ObservedCoreFame {
                    rows,
                    secondary,
                    source_rows_complete: Some(true),
                }),
                AdditionalObservedFame::default(),
            )
            .unwrap();
            assert_eq!(
                result.branches[0].observation,
                Unobserved {
                    known_subtotal: Some(0),
                    source_missing: missing
                }
            );
            assert_eq!(result.source_missing_branches, usize::from(missing));
            assert_eq!(result.known_selected_subtotal, 0);
        }
    }
}
