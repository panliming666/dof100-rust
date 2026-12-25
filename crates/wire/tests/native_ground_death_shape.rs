use dof100_wire::{GROUND_DEATH38_KEY, GroundDeath38Shape, WireError};

#[test]
fn actual_story_log_fields_match_ground_death_source_layout() {
    // Actual C# run51739917156/job159948199035, 158/158 PASS:
    // actor402 map76121 drops=202000:3156x1, N38 len170.
    // Source GroundDeath + RollStoryDrops makes scene2000, reported owner0.
    // The following candidate encodes those known fields with synthetic
    // zero attributes; no original full raw N38 bytes were captured.
    let mut candidate = [0; 170];
    candidate[..18].copy_from_slice(&[
        0x92, 1, 1, 0, 0x10, 0x15, 3, 0, 0xd0, 7, 0x54, 0x0c, 0, 0, 1, 0, 0, 0,
    ]);
    candidate[161..163].copy_from_slice(&[255, 255]);
    candidate[165..].copy_from_slice(&[0, 0, 255, 0, 0]);
    let result = GroundDeath38Shape::decode(&candidate).unwrap();
    assert_eq!(result.reported_actor(), 402);
    assert_eq!(result.raw(), &candidate);
    assert_eq!(result.rows().len(), 1);
    let row = result.rows()[0];
    assert_eq!(row.object_key_candidate(), 202000);
    assert_eq!(row.scene_candidate(), 2000);
    assert_eq!(row.reported_template(), 3156);
    assert_eq!(row.reported_quantity(), 1);
    assert_eq!(row.reported_owner(), 0);
    assert_eq!(row.raw_scene_row(), &candidate[8..161]);
    assert_eq!(row.opaque_attributes(), &[0; 143]);
    assert_eq!(GROUND_DEATH38_KEY.class, 0);
    assert_eq!(GROUND_DEATH38_KEY.opcode, 38);
}

#[test]
fn actual_zero_row_length_and_source_replay_shape_have_no_new_death_authority() {
    // Original actual actor403 no-loot and actor402 replay len9.
    // Exact source replay bytes are actor/count0 + fixed tail.
    for (actor, raw) in [
        (403, [0x93, 1, 0, 0, 0, 0, 255, 0, 0]),
        (402, [0x92, 1, 0, 0, 0, 0, 255, 0, 0]),
    ] {
        let shape = GroundDeath38Shape::decode(&raw).unwrap();
        assert_eq!(shape.reported_actor(), actor);
        assert!(shape.rows().is_empty());
        assert_eq!(shape.raw(), &raw);
    }
}

#[test]
fn source_shape_preserves_opaque_scene_attributes_and_rejects_bad_layout() {
    // Synthetic two-row layout, not a claimed actual drop roll. A gold
    // template0 and nonzero opaque attributes are preserved as reports.
    let mut raw = [0; 331];
    raw[..4].copy_from_slice(&[0x92, 1, 2, 0]);
    raw[4..8].copy_from_slice(&17u32.to_le_bytes());
    raw[8..10].copy_from_slice(&33u16.to_le_bytes());
    raw[14..18].copy_from_slice(&5u32.to_le_bytes());
    raw[19] = 0x7e;
    raw[160] = 0xa3;
    raw[161..165].copy_from_slice(&[255, 255, 1, 0]);
    raw[165..169].copy_from_slice(&18u32.to_le_bytes());
    raw[169..171].copy_from_slice(&34u16.to_le_bytes());
    raw[171..175].copy_from_slice(&3156u32.to_le_bytes());
    raw[175..179].copy_from_slice(&1u32.to_le_bytes());
    raw[179] = 0x42;
    raw[322..326].copy_from_slice(&[255, 255, 2, 0]);
    raw[326..].copy_from_slice(&[0, 0, 255, 0, 0]);
    let shape = GroundDeath38Shape::decode(&raw).unwrap();
    assert_eq!(shape.rows().len(), 2);
    assert_eq!(shape.rows()[0].object_key_candidate(), 17);
    assert_eq!(shape.rows()[0].reported_template(), 0);
    assert_eq!(shape.rows()[0].reported_quantity(), 5);
    assert_eq!(shape.rows()[0].opaque_attributes()[1], 0x7e);
    assert_eq!(shape.rows()[0].opaque_attributes()[142], 0xa3);
    assert_eq!(shape.rows()[0].reported_owner(), 1);
    assert_eq!(shape.rows()[1].object_key_candidate(), 18);
    assert_eq!(shape.rows()[1].scene_candidate(), 34);
    assert_eq!(shape.rows()[1].opaque_attributes()[0], 0x42);
    assert_eq!(shape.rows()[1].reported_owner(), 2);
    for end in [0, 8, 9, 169, 170, 330] {
        assert_eq!(
            GroundDeath38Shape::decode(&raw[..end]),
            Err(WireError::InvalidBodyLength)
        );
    }
    for offset in [161, 162, 322, 323, 326, 327, 328, 329, 330] {
        let mut malformed = raw;
        malformed[offset] ^= 1;
        assert_eq!(
            GroundDeath38Shape::decode(&malformed),
            Err(WireError::InvalidBodyValue)
        );
    }
}
