use dof100_domain::native_epic_production_material_metadata::{
    OriginalEpicProductionMaterialMetadata, original_epic_production_material_catalog,
    original_epic_production_material_metadata,
};

#[test]
fn exact_original_material_table_complete_and_unique() {
    let rows: Vec<_> = original_epic_production_material_catalog().collect();
    assert_eq!(rows.len(), 337);
    assert!(rows.windows(2).all(|p| p[0].item < p[1].item));
    let hash = rows
        .iter()
        .flat_map(|r| [r.item, r.value_raw])
        .flat_map(u32::to_le_bytes)
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    assert_eq!(hash, 0xea92e40a8c9bbc50);
    let mut counts = std::collections::BTreeMap::new();
    for row in rows {
        assert_eq!(
            original_epic_production_material_metadata(row.item),
            Some(row)
        );
        *counts.entry(row.value_raw).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        std::collections::BTreeMap::from([(100, 161), (120, 149), (150, 24), (300, 1), (500, 2)])
    );
}

#[test]
fn original_material_values_are_preserved_not_inferred_from_neighbours() {
    for (item, value_raw) in [
        (3033, 100),
        (3038, 120),
        (3300, 120),
        (10099775, 300),
        (10158124, 500),
        (10088692, 500),
        (10099774, 150),
    ] {
        assert_eq!(
            original_epic_production_material_metadata(item),
            Some(OriginalEpicProductionMaterialMetadata { item, value_raw })
        );
    }
}

#[test]
fn unknown_and_unrelated_materials_never_receive_default_value() {
    for item in [0, 1, 3227, 10300000, 490019298, u32::MAX] {
        assert_eq!(original_epic_production_material_metadata(item), None);
    }
}
