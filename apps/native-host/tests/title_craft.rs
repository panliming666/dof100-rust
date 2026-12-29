use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::craft::{CraftState, NativeCraftView};
use serde_json::{Value, json};

fn core(list: u8, slot: u16, item: u32) -> Vec<u8> {
    let mut body = vec![0; 156];
    body[0] = list;
    body[1..3].copy_from_slice(&1_u16.to_le_bytes());
    body[3..5].copy_from_slice(&slot.to_le_bytes());
    body[5..9].copy_from_slice(&item.to_le_bytes());
    body[9..13].copy_from_slice(&1_u32.to_le_bytes());
    body
}

#[test]
fn old_craft_records_keep_zero_title_fields_omitted() {
    let old: CraftState = serde_json::from_value(json!({"Item":400330435})).unwrap();
    assert_eq!((old.title_table, old.title_option), (0, 0));
    let encoded = serde_json::to_value(old).unwrap();
    assert!(encoded.get("TitleTable").is_none());
    assert!(encoded.get("TitleOption").is_none());
    for raw in [
        json!({"Item":400330435,"TitleTable":65536}),
        json!({"Item":400330435,"TitleOption":-1}),
    ] {
        assert!(serde_json::from_value::<CraftState>(raw).is_err());
    }
}

#[test]
fn title_fields_require_matching_item_zero_card_and_two_nonzero_values() {
    for (item, card, table, option, visible) in [
        (400330435, 0, 10001, 1, true),
        (400330436, 0, 10001, 1, false),
        (400330435, 1, 10001, 1, false),
        (400330435, 0, 0, 1, false),
        (400330435, 0, 10001, 0, false),
    ] {
        let state = json!({"equipment_craft":{"9":{
            "Item":item,"EnchantCard":card,"TitleTable":table,"TitleOption":option
        }}});
        let view = NativeCraftView::read(&state).unwrap();
        let mut body = core(0, 9, 400330435);
        view.project_packet(0, 14, &mut body).unwrap();
        assert_eq!(
            &body[100..104],
            if visible {
                &[0x11, 0x27, 1, 0][..]
            } else {
                &[0; 4][..]
            }
        );
    }
}

#[test]
#[ignore = "actual c1 original title core projections; GitHub Actions only"]
fn actual_csharp_title_craft_core_projections() {
    let path = std::env::var("CSHARP_TITLE_BEAD_METADATA_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let projections = source["Projections"].as_array().unwrap();
    assert_eq!(projections.len(), 16);
    for case in projections {
        let list = u8::try_from(case["List"].as_u64().unwrap()).unwrap();
        let slot = u16::try_from(case["Slot"].as_u64().unwrap()).unwrap();
        let item = u32::try_from(case["State"]["Item"].as_u64().unwrap()).unwrap();
        let mut records = serde_json::Map::new();
        records.insert(
            case["Key"].as_i64().unwrap().to_string(),
            case["State"].clone(),
        );
        let state = json!({"equipment_craft":records});
        let mut body = core(list, slot, item);
        NativeCraftView::read(&state)
            .unwrap()
            .project_packet(0, 14, &mut body)
            .unwrap();
        assert_eq!(
            body,
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap()
        );
    }
    let changes = source["CraftChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 8);
    for case in changes {
        let before = NativeCraftView::read(&case["Before"]).unwrap();
        let after = NativeCraftView::read(&case["After"]).unwrap();
        assert_eq!(
            after.changed_from(&before, 9),
            case["Changed"].as_bool().unwrap(),
            "{}",
            case["Name"]
        );
    }
    println!("NATIVE_TITLE_CRAFT_CORE_PASS cases=16 legacy-fields=true source=c1a8d2");
    println!(
        "NATIVE_TITLE_CRAFT_CHANGES_PASS cases=8 same-title-and-reparsed-records=true source=c1a8d2"
    );
}
