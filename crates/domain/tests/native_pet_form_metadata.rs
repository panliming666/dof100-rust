use dof100_domain::native_pet_form_metadata::*;

fn numeric(row: OriginalPetFormRawMetadata) -> [u32; 9] {
    [
        u32::from(row.source_ordinal),
        row.template,
        row.raw_species,
        if row.egg { 1 } else { 0 },
        u32::from(row.raw_start_level),
        u32::from(row.raw_maximum_level),
        row.raw_output,
        u32::from(row.raw_evolution_level),
        if row.raw_quest_flag { 1 } else { 0 },
    ]
}
fn fingerprint(values: impl IntoIterator<Item = u32>) -> u64 {
    let mut h = 0xcbf29ce484222325_u64;
    for value in values {
        for byte in value.to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

#[test]
fn complete_original_raw_1999_forms_and_source_ordinals_are_preserved() {
    let rows = original_pet_form_raw_catalog();
    assert_eq!(rows.len(), 1999);
    assert!(
        rows.windows(2)
            .all(|pair| pair[0].template < pair[1].template)
    );
    assert_eq!(rows.iter().filter(|row| row.egg).count(), 568);
    assert_eq!(
        rows.iter().filter(|row| row.raw_maximum_level == 0).count(),
        36
    );
    assert_eq!(rows.iter().filter(|row| row.raw_quest_flag).count(), 9);
    for row in rows {
        assert_eq!(original_pet_form_raw_metadata(row.template), Some(*row));
    }
    // Fingerprints calculated independently from the actual original
    // source tuple sequence, including source ordinal + raw eight values.
    assert_eq!(
        fingerprint(rows.iter().copied().flat_map(numeric)),
        0x6f9c34e446d159ee
    );
    let mut original_order = rows.to_vec();
    original_order.sort_by_key(|row| row.source_ordinal);
    assert!(
        original_order
            .iter()
            .enumerate()
            .all(|(i, row)| usize::from(row.source_ordinal) == i)
    );
    assert_eq!(
        fingerprint(original_order.into_iter().flat_map(numeric)),
        0x126b6ef3f58ac586
    );
}

#[test]
fn original_four_static_pair_corrections_preserve_raw_data_and_known_targets() {
    assert_eq!(
        ORIGINAL_PET_FORM_SOURCE_CORRECTIONS.map(|row| (
            row.egg_template,
            row.original_species,
            row.original_output,
            row.source_resolved_species,
            row.source_resolved_output
        )),
        [
            (2681358, 87, 0, 88, 2681359),
            (2747354, 218, 0, 219, 63291),
            (100330807, 20001, 0, 20000, 100330806),
            (100980071, 565, 0, 565, 100990088),
        ]
    );
    for correction in ORIGINAL_PET_FORM_SOURCE_CORRECTIONS {
        let raw = original_pet_form_raw_metadata(correction.egg_template).unwrap();
        let target = original_pet_form_raw_metadata(correction.source_resolved_output).unwrap();
        assert!(raw.egg);
        assert!(!target.egg);
        assert!(raw.raw_maximum_level > 0);
        assert!(target.raw_maximum_level > 0);
        assert_eq!(raw.raw_species, correction.original_species);
        assert_eq!(raw.raw_output, correction.original_output);
        assert_eq!(target.raw_species, correction.source_resolved_species);
        let resolved = original_pet_form_source_metadata(correction.egg_template).unwrap();
        assert_eq!(resolved.raw, raw);
        assert_eq!(resolved.source_correction, Some(correction));
        assert_eq!(
            resolved.source_resolved_species,
            correction.source_resolved_species
        );
        assert_eq!(
            resolved.source_resolved_output,
            correction.source_resolved_output
        );
    }
    let mut corrected = 0;
    for raw in original_pet_form_raw_catalog() {
        let observed = original_pet_form_source_metadata(raw.template).unwrap();
        assert_eq!(observed.raw, *raw);
        if observed.source_correction.is_some() {
            corrected += 1;
        } else {
            assert_eq!(observed.source_resolved_species, raw.raw_species);
            assert_eq!(observed.source_resolved_output, raw.raw_output);
        }
    }
    assert_eq!(corrected, 4);
}

#[test]
fn exact_ordinary_raw_forms_and_unknown_maximum_remain_distinct() {
    let pet = original_pet_form_raw_metadata(63000).unwrap();
    assert_eq!(numeric(pet), [0, 63000, 1, 0, 1, 50, 63001, 20, 0]);
    assert_eq!(pet.observed_maximum_level(), Some(50));
    let unknown = original_pet_form_raw_metadata(63119).unwrap();
    assert_eq!(numeric(unknown), [1064, 63119, 70, 1, 1, 0, 0, 0, 0]);
    assert_eq!(unknown.observed_maximum_level(), None);
    assert_eq!(
        original_pet_form_source_metadata(63119)
            .unwrap()
            .source_correction,
        None
    );
    for unsupported in [0, 24, 25, 26, 63500, 3300, u32::MAX] {
        assert!(original_pet_form_source_metadata(unsupported).is_none());
    }
}

#[test]
fn raw_55_experience_thresholds_are_preserved_without_opening_extra_levels() {
    assert_eq!(ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS.len(), 55);
    assert_eq!(ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS[0], 2);
    assert_eq!(ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS[48], 3294);
    assert_eq!(
        &ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS[49..],
        &[3564, 3879, 4229, 4629, 5079, 5579]
    );
    assert!(
        ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS
            .windows(2)
            .all(|pair| pair[0] < pair[1])
    );
    assert_eq!(
        fingerprint(ORIGINAL_PET_RAW_EXPERIENCE_THRESHOLDS),
        0xba808bc692416b4e
    );
    assert_eq!(
        original_pet_form_raw_catalog()
            .iter()
            .map(|row| row.raw_maximum_level)
            .max(),
        Some(50)
    );
}

#[test]
fn exact_original_pet_food_membership_does_not_infer_effects() {
    assert_eq!(ORIGINAL_PET_FOOD_TEMPLATES, [24, 25, 26]);
    for template in ORIGINAL_PET_FOOD_TEMPLATES {
        assert!(is_original_pet_food_template(template));
        assert!(original_pet_form_raw_metadata(template).is_none());
    }
    for template in [0, 23, 27, 63000, 63500, 3300, u32::MAX] {
        assert!(!is_original_pet_food_template(template));
    }
}
