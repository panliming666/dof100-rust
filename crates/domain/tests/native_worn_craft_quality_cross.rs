//! Cross-check the two existing descriptive projections using one
//! synthetic tuple. No equipment state, attribute effect or item operation.
//! Original CraftState fields: CharStore.EquipmentCraft.cs ed29689c L9.
//! Display conversion evidence: NATIVE_WORN_{CRAFT,QUALITY}_DISPLAY.md.

use dof100_domain::{
    native_worn_craft_display::{
        ObservedWornCraftDisplay, ObservedWornCraftFields, WornCraftDisplayError,
        WornCraftDisplayFields, WornCraftDisplaySource, observe_worn_craft_display,
    },
    native_worn_quality_display::{
        ObservedCraftQuality, ObservedWornQuality, QualityDisplaySource, WornQualityDisplayError,
        observe_worn_quality_display,
    },
};

const ITEM: u32 = 101010912;
const BASE_CRAFT: WornCraftDisplayFields = WornCraftDisplayFields {
    upgrade: 3,
    type_marker: 2,
    value: 7,
};
const BASE_QUALITY: u32 = 71;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SyntheticCraftFields {
    item: i64,
    upgrade: i32,
    raw_type: i32,
    raw_value: i32,
    quality: u32,
}

fn observations(
    record: Option<Option<SyntheticCraftFields>>,
) -> (ObservedWornCraftDisplay, ObservedWornQuality) {
    (
        ObservedWornCraftDisplay {
            item_template: Some(ITEM),
            template_fields: Some(BASE_CRAFT),
            craft: record.map(|r| match r {
                None => ObservedWornCraftFields::KnownAbsent,
                Some(r) => ObservedWornCraftFields::Recorded {
                    item_template: r.item,
                    upgrade: r.upgrade,
                    raw_type: r.raw_type,
                    raw_value: r.raw_value,
                },
            }),
        },
        ObservedWornQuality {
            item_template: Some(ITEM),
            template_quality: Some(BASE_QUALITY),
            craft: record.map(|r| match r {
                None => ObservedCraftQuality::KnownAbsent,
                Some(r) => ObservedCraftQuality::Recorded {
                    item_template: r.item,
                    quality: r.quality,
                },
            }),
        },
    )
}

#[test]
fn same_observed_fields_keep_hidden_value_and_quality_independent() {
    for raw_type in [127, 128, 129, i32::MAX] {
        for quality in [0, 82, u32::MAX] {
            let record = SyntheticCraftFields {
                item: i64::from(ITEM),
                upgrade: 9,
                raw_type,
                raw_value: 42,
                quality,
            };
            let original = record;
            let (craft, quality_observation) = observations(Some(Some(record)));
            let craft_result = observe_worn_craft_display(craft).unwrap();
            let quality_result = observe_worn_quality_display(quality_observation).unwrap();
            assert_eq!(craft_result.source, WornCraftDisplaySource::MatchingRecord);
            assert_eq!(
                craft_result.display_fields,
                WornCraftDisplayFields {
                    upgrade: 9,
                    type_marker: if raw_type < 128 { 127 } else { 128 },
                    value: if raw_type < 128 { 42 } else { 0 },
                }
            );
            assert_eq!(
                quality_result.displayed_quality,
                if quality == 0 { BASE_QUALITY } else { quality }
            );
            assert_eq!(
                quality_result.source,
                if quality == 0 {
                    QualityDisplaySource::Template
                } else {
                    QualityDisplaySource::MatchingNonzeroRecord
                }
            );
            assert_eq!(record, original);
            assert_eq!(record.raw_value, 42);
        }
    }
}

#[test]
fn same_foreign_absent_or_unknown_observation_never_invents_an_override() {
    let foreign = SyntheticCraftFields {
        item: i64::from(ITEM) + 1,
        upgrade: 9,
        raw_type: 128,
        raw_value: 42,
        quality: 82,
    };
    for record in [Some(foreign), None] {
        let (craft, quality) = observations(Some(record));
        let craft = observe_worn_craft_display(craft).unwrap();
        let quality = observe_worn_quality_display(quality).unwrap();
        assert_eq!(craft.display_fields, BASE_CRAFT);
        assert_eq!(craft.source, WornCraftDisplaySource::Template);
        assert_eq!(quality.displayed_quality, BASE_QUALITY);
        assert_eq!(quality.source, QualityDisplaySource::Template);
    }
    let (craft, quality) = observations(None);
    assert_eq!(
        observe_worn_craft_display(craft),
        Err(WornCraftDisplayError::UnknownCraftObservation)
    );
    assert_eq!(
        observe_worn_quality_display(quality),
        Err(WornQualityDisplayError::UnknownCraftObservation)
    );
}
