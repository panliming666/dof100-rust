use PetArtifactRawColor as C;
use dof100_domain::native_pet_artifact_metadata::*;

fn raw(row: OriginalPetArtifactMetadata) -> [u32; 6] {
    [
        row.raw_owner_level,
        row.raw_pet_level,
        row.raw_fame,
        row.raw_experience_rate,
        row.raw_first_species,
        row.raw_second_species,
    ]
}

#[test]
fn exact_source_catalog_has_236_ordered_unique_numeric_rows() {
    let rows = original_pet_artifact_catalog();
    assert_eq!(rows.len(), 236);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].template < pair[1].template)
    );
    assert_eq!(rows.iter().filter(|r| r.raw_color == C::Red).count(), 98);
    assert_eq!(rows.iter().filter(|r| r.raw_color == C::Blue).count(), 78);
    assert_eq!(rows.iter().filter(|r| r.raw_color == C::Green).count(), 60);
    // Fingerprint independently calculated from the complete original
    // parsed dictionary: little-endian u32 template, color ordinal
    // (Red/Blue/Green = 0/1/2), then six exact numeric fields.
    let mut fingerprint = 0xcbf29ce484222325_u64;
    for row in rows {
        assert_eq!(original_pet_artifact_metadata(row.template), Some(*row));
        let ordinal = match row.raw_color {
            C::Red => 0_u32,
            C::Blue => 1,
            C::Green => 2,
        };
        for value in [row.template, ordinal].into_iter().chain(raw(*row)) {
            for byte in value.to_le_bytes() {
                fingerprint ^= u64::from(byte);
                fingerprint = fingerprint.wrapping_mul(0x100000001b3);
            }
        }
    }
    assert_eq!(fingerprint, 0x20342a1cc70df86e);
}

#[test]
fn exact_representative_levels_fame_experience_and_species_values_are_preserved() {
    for (template, color, fields) in [
        (63500, C::Red, [0, 10, 21, 10, 0, 0]),
        (64000, C::Blue, [0, 10, 21, 10, 0, 0]),
        (64500, C::Green, [0, 10, 21, 10, 0, 0]),
        (64506, C::Green, [70, 1, 21, 0, 0, 0]),
        (10006750, C::Red, [0, 0, 69, 0, 10027, 10028]),
        (10006789, C::Blue, [0, 0, 21, 0, 10192, 0]),
        (400990615, C::Green, [1, 0, 69, 0, 0, 0]),
    ] {
        let row = original_pet_artifact_metadata(template).unwrap();
        assert_eq!(row.raw_color, color);
        assert_eq!(raw(row), fields);
    }
    let species_only: Vec<_> = original_pet_artifact_catalog()
        .iter()
        .filter(|row| row.raw_first_species != 0 || row.raw_second_species != 0)
        .map(|row| (row.template, row.raw_first_species, row.raw_second_species))
        .collect();
    let expected: Vec<_> = (10006750..=10006761)
        .map(|id| (id, 10027, 10028))
        .chain([(10006789, 10192, 0)])
        .collect();
    assert_eq!(species_only, expected);
    for unknown in [0, 24, 3300, 63000, 63006, u32::MAX] {
        assert!(original_pet_artifact_metadata(unknown).is_none());
    }
}

#[test]
fn storage_and_wire_slot_spaces_are_distinct_original_bounds() {
    assert_eq!(ORIGINAL_PET_ARTIFACT_BAG_BOUNDS, (160, 215));
    assert_eq!(ORIGINAL_PET_ARTIFACT_WIRE_BOUNDS, (27, 29));
    for slot in 160..=215 {
        assert_eq!(
            observe_pet_artifact_storage_slot(slot),
            Some(OriginalPetArtifactStorageSlot::Bag {
                internal_slot: slot
            })
        );
        assert!(observe_pet_artifact_wire_slot(slot).is_none());
    }
    for wire in 27..=29 {
        let worn = OriginalPetArtifactWornSlot {
            wire_slot: wire,
            internal_slot: 1000 + wire,
        };
        assert_eq!(observe_pet_artifact_wire_slot(wire), Some(worn));
        assert_eq!(
            observe_pet_artifact_storage_slot(worn.internal_slot),
            Some(OriginalPetArtifactStorageSlot::Worn(worn))
        );
        assert!(observe_pet_artifact_storage_slot(wire).is_none());
        assert!(observe_pet_artifact_wire_slot(worn.internal_slot).is_none());
    }
    for slot in [0, 26, 30, 159, 216, 271, 1000, 1001, 1026, 1030, u16::MAX] {
        assert!(observe_pet_artifact_storage_slot(slot).is_none());
        assert!(observe_pet_artifact_wire_slot(slot).is_none());
    }
}

#[test]
fn raw_color_and_observed_position_are_separate_descriptors() {
    let colors = [63500, 64000, 64500]
        .map(|template| original_pet_artifact_metadata(template).unwrap().raw_color);
    assert_eq!(colors, [C::Red, C::Blue, C::Green]);
    let slots = [27, 28, 29].map(|wire| observe_pet_artifact_wire_slot(wire).unwrap());
    assert_eq!(slots.map(|slot| slot.wire_slot), [27, 28, 29]);
    assert_eq!(slots.map(|slot| slot.internal_slot), [1027, 1028, 1029]);
    // Neither static catalog rows nor static observed positions establish
    // a slot-per-color mapping, target selection or accepted equip action.
}
