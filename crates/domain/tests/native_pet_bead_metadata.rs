use dof100_domain::native_pet_bead_metadata::{
    PET_BEAD_SOURCE_COUNT, PetBeadSourceMaterial, pet_bead_source_metadata, pet_bead_source_rows,
};
use std::collections::BTreeSet;

fn fold(hash: &mut u64, field: u32) {
    for byte in field.to_le_bytes() {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
}

#[test]
fn exact_source_rows_and_all_ordered_target_and_material_values() {
    let rows = pet_bead_source_rows();
    assert_eq!(rows.len(), PET_BEAD_SOURCE_COUNT);
    assert_eq!(rows.len(), 312);
    let mut last = 0;
    let mut cards = BTreeSet::new();
    let mut hash = 0xcbf29ce484222325;
    let mut target_count = 0;
    let mut empty_count = 0;
    let mut material_count = 0;
    for row in rows {
        assert!(row.item > last);
        last = row.item;
        cards.insert(row.card);
        assert_eq!(row.minimum_owner_level, 1);
        assert_eq!(pet_bead_source_metadata(row.item), Some(row));
        target_count += row.targets.len();
        if row.targets.is_empty() {
            empty_count += 1;
        }
        if !row.extra_materials.is_empty() {
            material_count += 1;
        }
        fold(&mut hash, row.item);
        fold(&mut hash, row.card);
        fold(&mut hash, u32::from(row.minimum_owner_level));
        fold(&mut hash, row.targets.len() as u32);
        for &target in row.targets {
            fold(&mut hash, target);
        }
        fold(&mut hash, row.extra_materials.len() as u32);
        for material in row.extra_materials {
            fold(&mut hash, material.item);
            fold(&mut hash, material.count);
        }
    }
    assert_eq!(cards.len(), 113);
    assert_eq!(target_count, 1608);
    assert_eq!(empty_count, 148);
    assert_eq!(material_count, 5);
    // Calculated independently by parsing the pinned C# source JSON.
    assert_eq!(hash, 0x7f74c78ec103d02f);
}

#[test]
fn source_distinguishes_empty_targets_explicit_targets_and_cost_rows() {
    let empty = pet_bead_source_metadata(10006118).unwrap();
    assert_eq!(empty.card, 10006119);
    assert!(empty.targets.is_empty());
    assert!(empty.extra_materials.is_empty());
    let single = pet_bead_source_metadata(10315583).unwrap();
    assert_eq!(single.card, 10315584);
    assert_eq!(single.targets, [100990481]);
    assert_eq!(
        single.extra_materials,
        [PetBeadSourceMaterial {
            item: 10315557,
            count: 200,
        }]
    );
    let multiple = pet_bead_source_metadata(490017470).unwrap();
    assert_eq!(multiple.card, 490703547);
    assert_eq!(multiple.targets.len(), 45);
    assert_eq!(
        &multiple.targets[..4],
        [400990482, 400990483, 400990484, 400990103]
    );
    assert!(multiple.extra_materials.is_empty());
    let extra = pet_bead_source_metadata(490710214).unwrap();
    assert_eq!(extra.targets.len(), 14);
    assert_eq!(extra.targets[0], 400990633);
    assert_eq!(extra.targets[13], 400990646);
    assert_eq!(
        extra.extra_materials,
        [PetBeadSourceMaterial {
            item: 490710196,
            count: 10,
        }]
    );
}

#[test]
fn unknown_or_neighbour_item_is_not_a_source_row() {
    for item in [0, 10006117, 10006119, 10315582, 490710856, u32::MAX] {
        assert!(pet_bead_source_metadata(item).is_none());
    }
}
