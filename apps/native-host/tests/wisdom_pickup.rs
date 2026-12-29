use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_combat::{DrawKind, LootRandom},
    store::{CharacterRecord, StoreError},
    wisdom_pillar::pickup,
};
use serde_json::Value;

#[test]
#[ignore = "fixed original fd72 WriteReceivedItems across the complete Wisdom pool"]
fn actual_fd72_wisdom_received_copy_and_retained_metadata() {
    let path = std::env::var("CSHARP_WISDOM_RECEIPTS_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 773);
    let mut new_myth = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let items: Vec<(i32, i64, i64)> = serde_json::from_value(case["Items"].clone()).unwrap();
        let mut calls = 0;
        let written = pickup::write_received(
            &row,
            row.state().unwrap(),
            &items,
            case["Now"].as_i64().unwrap(),
            |item| {
                assert_eq!(item, case["Item"].as_i64().unwrap());
                let original_entropy = case["ObservedMyth"]
                    .as_str()
                    .expect("only an actual new mythology copy may draw");
                assert!(pickup::valid_options(item, original_entropy).unwrap());
                calls += 1;
                Ok(original_entropy.to_owned())
            },
        )
        .unwrap();
        assert_eq!(
            written.as_ref().map(|r| r.state_json.as_str()),
            case["After"].as_str(),
            "full original StateJson item={} kind={}",
            case["Item"],
            case["Kind"]
        );
        assert_eq!(calls, usize::from(!case["ObservedMyth"].is_null()));
        if case["Kind"] == "new" {
            let rule = pickup::metadata().unwrap()["Items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Item"] == case["Item"])
                .unwrap();
            let (slot, item, count) = items[0];
            let mut attributes = [0; 143];
            attributes[1..3]
                .copy_from_slice(&(rule["Durability"].as_u64().unwrap() as u16).to_le_bytes());
            let mut body = vec![0, 1, 0];
            body.extend(
                dof100_wire::InventoryRow153 {
                    slot: slot as u16,
                    template: item as u32,
                    quantity: count as u32,
                    attributes,
                }
                .encode(),
            );
            dof100_native_host::craft::NativeCraftView::read(
                &written.as_ref().unwrap().state().unwrap(),
            )
            .unwrap()
            .project_packet(0, 14, &mut body)
            .unwrap();
            assert_eq!(
                body,
                STANDARD.decode(case["Body14"].as_str().unwrap()).unwrap(),
                "all original new-copy N14 bytes item={item}"
            );
        }
        new_myth += calls;
    }
    assert_eq!(new_myth, 35);
    println!(
        "NATIVE_FD72_WISDOM_RECEIPT_PASS cases=773 myth=35 full-state=true retained-no-roll=true host=false"
    );
}
struct Edge(bool);
impl LootRandom for Edge {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert_eq!((kind, min), (DrawKind::NextMax, 0));
        assert!(max > 0);
        Ok(if self.0 { max - 1 } else { 0 })
    }
}
#[test]
fn original_myth_option_pools_cover_all_35_wisdom_items_and_both_edges() {
    let rules = pickup::metadata().unwrap()["Myth"].as_array().unwrap();
    assert_eq!(rules.len(), 35);
    for rule in rules {
        let item = rule["Item"].as_i64().unwrap();
        for last in [false, true] {
            let actual = pickup::myth_options(item, &mut Edge(last)).unwrap();
            assert!(pickup::valid_options(item, &actual).unwrap());
            let mut bytes = [0u8; 5];
            for (i, pool) in rule["Pools"].as_array().unwrap().iter().enumerate() {
                let values = pool.as_array().unwrap();
                bytes[i] = if last {
                    values.last().unwrap()
                } else {
                    &values[0]
                }
                .as_u64()
                .unwrap() as u8;
            }
            assert_eq!(
                actual,
                bytes.iter().map(|b| format!("{b:02X}")).collect::<String>()
            );
        }
        assert!(!pickup::valid_options(item, "old-opaque").unwrap());
    }
}
