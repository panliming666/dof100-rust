use dof100_content_reference::{
    REFERENCE_SOURCE_VERSION,
    lost_land_chest_description::{
        ChestDescriptionError, describe_lost_land_chest_items, lost_land_chest_source_name,
        lost_land_chest_source_names,
    },
};
use std::collections::BTreeSet;

fn fold(hash: &mut u64, bytes: impl IntoIterator<Item = u8>) {
    for byte in bytes {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

#[test]
fn all_37_names_match_the_exact_source_dictionary() {
    assert_eq!(REFERENCE_SOURCE_VERSION, "100CN 1.2");
    let names = lost_land_chest_source_names();
    assert_eq!(names.len(), 37);
    let mut ids = BTreeSet::new();
    let mut strings = BTreeSet::new();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &(id, name) in names {
        assert!(ids.insert(id));
        assert!(strings.insert(name));
        assert_eq!(lost_land_chest_source_name(id), Some(name));
        fold(&mut hash, id.to_le_bytes());
        fold(&mut hash, name.bytes());
        fold(&mut hash, [0]);
    }
    assert_eq!(hash, 0xaeca_dabd_e4d4_53c6);
    assert!(names.windows(2).all(|pair| pair[0].0 < pair[1].0));
    assert_eq!(lost_land_chest_source_name(10092844), Some("蓝色转移晶石"));
    assert_eq!(
        lost_land_chest_source_name(100321909),
        Some("[遗]远古之艾尔文指环")
    );
    assert_eq!(
        lost_land_chest_source_name(100321908),
        Some("[遗]黑珍珠 - 米斯特")
    );
}

#[test]
fn repeated_ids_are_grouped_in_first_appearance_order_with_exact_text() {
    assert_eq!(
        describe_lost_land_chest_items(&[
            10093343, 10092845, 10093343, 10092904, 10092845, 100321908,
        ])
        .unwrap(),
        "瞬移胶囊 (纷争之森)×2、红色转移晶石×2、梦幻水晶项链 组装图×1、[遗]黑珍珠 - 米斯特×1"
    );
    assert_eq!(
        describe_lost_land_chest_items(&[10092849, 10092844, 10092849]).unwrap(),
        "七彩转移晶石×2、蓝色转移晶石×1"
    );
}

#[test]
fn empty_and_single_supplied_lists_have_exact_descriptions() {
    assert_eq!(describe_lost_land_chest_items(&[]).unwrap(), "");
    assert_eq!(
        describe_lost_land_chest_items(&[10093456]).unwrap(),
        "遗忘之地修理券×1"
    );
}

#[test]
fn unknown_templates_reject_the_whole_description() {
    for id in [i32::MIN, -1, 0, 10092843, 100321910, i32::MAX] {
        assert_eq!(lost_land_chest_source_name(id), None);
        assert_eq!(
            describe_lost_land_chest_items(&[id]),
            Err(ChestDescriptionError::UnknownTemplate(id))
        );
        assert_eq!(
            describe_lost_land_chest_items(&[10092844, id, 10092844]),
            Err(ChestDescriptionError::UnknownTemplate(id))
        );
    }
}
