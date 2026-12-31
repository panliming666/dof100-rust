//! Read-only composition for exact public source nonweapon stage templates.
//! Existing domain level85/90 metadata and existing Arad GearPower lookup
//! have been checked against fixed public fd72 source tables. Nothing here
//! reads an inventory, role, database, account, worn state, eligibility or
//! actual stage; it is not a complete fame calculation.
use crate::{arad_catalog::AradCatalog, store::StoreError};
use dof100_domain::{
    native_modeled_worn_equipment_subtotal::{
        ObservedBasis, ObservedSourceFameFields, select_observed_source_basis,
    },
    native_stage_nonweapon_metadata::{StageEquipmentMetadata, metadata},
    native_worn_fame_source_lookup::{
        PublicEquipmentMetadataObservation, observe_fixed_worn_source_fields,
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PublicStageTemplateFameBasis {
    pub metadata: StageEquipmentMetadata,
    pub source_fields: ObservedSourceFameFields,
    pub selected_basis: ObservedBasis,
}

/// Exact level85 or 90 template metadata only, no inferred neighboring
/// level, generalized gear lookup or stage permission. None denotes outside
/// this independently verified static source scope. The source's complete
/// fallback lookup can produce known zero; it is not unknown metadata.
pub fn observe_public_stage_nonweapon_fame_basis(
    source_level: u8,
    template: u32,
) -> Result<Option<PublicStageTemplateFameBasis>, StoreError> {
    if !matches!(source_level, 85 | 90) {
        return Ok(None);
    }
    let Some(metadata) = metadata(source_level, template) else {
        return Ok(None);
    };
    if !(12..=23).contains(&metadata.source_slot) {
        return Ok(None);
    }
    let fallback = AradCatalog::pinned()?.item_power(metadata.item_template);
    let Some(source_fields) = observe_fixed_worn_source_fields(
        PublicEquipmentMetadataObservation::KnownFd72Ordinary {
            item: metadata.item_template,
            internal_slot: metadata.source_slot,
            required_level: metadata.source_level,
        },
        Some(fallback),
    ) else {
        return Ok(None);
    };
    let selected_basis = select_observed_source_basis(metadata.source_slot, source_fields)
        .map_err(|_| StoreError::InvalidRecord)?;
    Ok(Some(PublicStageTemplateFameBasis {
        metadata,
        source_fields,
        selected_basis,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use dof100_domain::native_stage_nonweapon_metadata::entries;

    #[test]
    fn representative_exact_public_stage_templates() {
        // Fixed source metadata observations only; neither item is a
        // physical inventory item or a claim about its wear eligibility.
        for (level, item, rarity, power) in [(85, 100050074, 6, 276), (90, 100050696, 4, 310)] {
            let out = observe_public_stage_nonweapon_fame_basis(level, item)
                .unwrap()
                .unwrap();
            assert_eq!(
                (
                    out.metadata.source_level,
                    out.metadata.source_slot,
                    out.metadata.raw_rarity
                ),
                (level, 13, rarity)
            );
            assert_eq!(
                out.source_fields,
                ObservedSourceFameFields {
                    direct: Some(0),
                    title: Some(0),
                    fallback_power: Some(power),
                    extra: Some(0),
                }
            );
            assert_eq!(
                out.selected_basis,
                ObservedBasis::SourceIncluded {
                    basis: Some(power),
                    extra: Some(0),
                }
            );
        }
    }

    #[test]
    fn all_preexisting_public_85_and_90_nonweapon_catalog_rows_have_observed_source_basis() {
        for (level, expected) in [(85, 3190), (90, 1004)] {
            let mut count = 0;
            for source in entries(level).unwrap() {
                let observed =
                    observe_public_stage_nonweapon_fame_basis(level, source.item_template)
                        .unwrap()
                        .unwrap();
                assert_eq!(observed.metadata, source);
                assert_eq!(observed.source_fields.direct, Some(0));
                assert_eq!(observed.source_fields.title, Some(0));
                assert_eq!(observed.source_fields.extra, Some(0));
                assert!(
                    matches!(observed.selected_basis,ObservedBasis::SourceIncluded {
                    basis:Some(power),extra:Some(0),
                } if power>0)
                );
                count += 1;
            }
            assert_eq!(count, expected);
        }
    }

    #[test]
    fn unknown_template_or_level_does_not_use_unrelated_fallback() {
        // No cross-level fallback, and level86 is the independently verified
        // empty exact-level catalog, not a copy of level85.
        for (level, template) in [
            (86, 100050074),
            (90, 100050074),
            (85, 100050696),
            (95, 100050074),
            (85, 0),
        ] {
            assert_eq!(
                observe_public_stage_nonweapon_fame_basis(level, template).unwrap(),
                None
            );
        }
    }
}
