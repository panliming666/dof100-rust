use dof100_domain::native_instant_emote_metadata::{
    INSTANT_EMOTE_VOUCHERS, SELECTION_POSITION_COUNT, SKIN_CARGO_TYPE,
    instant_emote_voucher_metadata,
};

#[test]
fn exact_seven_original_voucher_mappings() {
    let expected = [
        (490020245, 410000054),
        (490020246, 410000055),
        (490020247, 410000056),
        (490020248, 410000057),
        (490020249, 410000058),
        (490020250, 410000059),
        (490020251, 410000060),
    ];
    assert_eq!(
        INSTANT_EMOTE_VOUCHERS.map(|row| (row.voucher_item, row.face_skin)),
        expected
    );
    for (item, face_skin) in expected {
        let row = instant_emote_voucher_metadata(item).unwrap();
        assert_eq!((row.voucher_item, row.face_skin), (item, face_skin));
    }
}

#[test]
fn unknown_items_are_not_vouchers() {
    for item in [0, 410000054, 490020244, 490020252, u32::MAX] {
        assert_eq!(instant_emote_voucher_metadata(item), None);
    }
}

#[test]
fn original_cargo_type_and_position_count_are_static() {
    assert_eq!(SKIN_CARGO_TYPE, 3);
    assert_eq!(SELECTION_POSITION_COUNT, 4);
}
