use dof100_domain::native_pet_quest_step_metadata::{
    pet_quest_source_step, pet_quest_source_steps,
};

#[test]
fn complete_original_13_raw_steps_preserve_all_fields() {
    // Original independent Step declarations, including default zero fields.
    let expected = [
        [2102, 2, 32, 3, 153, 0, 0],
        [2104, 5, 36, 6, 42, 0, 0],
        [2105, 7, 15, 8, 7, 0, 0],
        [2108, 10, 35, 11, 153, 0, 0],
        [2109, 13, 35, 0, 0, 0, 0],
        [2110, 13, 35, 0, 0, 0, 0],
        [2111, 13, 35, 14, 21, 0, 0],
        [2112, 23, 30, 24, 0, 1065, 5],
        [20624, 151, 10, 152, 0, 2749454, 100],
        [20625, 152, 15, 154, 0, 2749454, 70],
        [20626, 152, 15, 156, 0, 2749454, 70],
        [20627, 152, 15, 153, 0, 2749454, 40],
        [20628, 152, 15, 155, 0, 2749454, 40],
    ];
    let rows = pet_quest_source_steps();
    assert_eq!(rows.len(), expected.len());
    for (row, fields) in rows.iter().zip(expected) {
        assert_eq!(
            [
                row.quest,
                row.current_species,
                row.minimum_pet_level,
                row.next_species,
                row.dungeon,
                row.material,
                row.material_count,
            ],
            fields
        );
        assert_eq!(pet_quest_source_step(row.quest), Some(row));
    }
}

#[test]
fn repeated_species_has_independent_explicit_branches_and_zero_observations() {
    let first = pet_quest_source_step(2109).unwrap();
    let second = pet_quest_source_step(2110).unwrap();
    let third = pet_quest_source_step(2111).unwrap();
    assert_eq!(first.current_species, 13);
    assert_eq!(second.current_species, 13);
    assert_eq!(third.current_species, 13);
    assert_eq!(
        (first.next_species, second.next_species, third.next_species),
        (0, 0, 14)
    );
    assert_eq!(
        (third.dungeon, third.material, third.material_count),
        (21, 0, 0)
    );
    let a = pet_quest_source_step(20625).unwrap();
    let b = pet_quest_source_step(20626).unwrap();
    assert_eq!((a.current_species, b.current_species), (152, 152));
    assert_eq!((a.next_species, b.next_species), (154, 156));
    assert_eq!((a.material_count, b.material_count), (70, 70));
    assert_eq!(pet_quest_source_step(20627).unwrap().material_count, 40);
    assert_eq!(pet_quest_source_step(20628).unwrap().material_count, 40);
}

#[test]
fn unknown_quest_never_inherits_nearest_source_step() {
    for unknown in [0, 2101, 2103, 2106, 2107, 2113, 20623, 20629, u32::MAX] {
        assert!(pet_quest_source_step(unknown).is_none());
    }
}
