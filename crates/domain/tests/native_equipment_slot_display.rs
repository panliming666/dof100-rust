use dof100_domain::native_equipment_slot_display::{
    EquipmentSlotDisplay, EquipmentSlotDisplayError, observe_equipment_display_slot,
};

#[test]
fn original_full_internal_display_mapping() {
    let expected = [
        (11, 12),
        (12, 15),
        (13, 14),
        (14, 18),
        (15, 16),
        (16, 17),
        (17, 13),
        (18, 22),
        (19, 23),
        (20, 25),
        (21, 19),
        (22, 20),
        (23, 21),
        (24, 11),
        (25, 24),
    ];
    for (internal, display_index) in expected {
        assert_eq!(
            observe_equipment_display_slot(Some(i32::from(internal))),
            Ok(EquipmentSlotDisplay {
                observed_internal: internal,
                display_index
            })
        );
    }
}

#[test]
fn original_avatar_index_and_offhand_index_are_distinct_unknowns_rejected() {
    assert_eq!(
        observe_equipment_display_slot(Some(24))
            .unwrap()
            .display_index,
        11
    );
    assert_eq!(
        observe_equipment_display_slot(Some(25))
            .unwrap()
            .display_index,
        24
    );
    assert_eq!(
        observe_equipment_display_slot(None),
        Err(EquipmentSlotDisplayError::UnknownInternal)
    );
    for internal in [i32::MIN, -1, 0, 1, 9, 10, 26, 127, 255, 256, i32::MAX] {
        assert_eq!(
            observe_equipment_display_slot(Some(internal)),
            Err(EquipmentSlotDisplayError::UnsupportedInternal)
        );
    }
}
