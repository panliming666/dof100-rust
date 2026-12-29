use dof100_native_host::{
    jar_contract::{self, Read, Request},
    store::CharacterRecord,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
fn row(item: i64, slot: i32, count: i64, stage: i32) -> CharacterRecord {
    CharacterRecord {
        id: 1,
        account_id: "jar_test".into(),
        slot: 0,
        name: "Jar".into(),
        level: 1,
        job: 0,
        state_json: json!({"inventory":[[slot,item,count]],"inventory_expansion_stage":stage,
            "skill_switch_cn":{"old-unrelated":"retained"},"other":{"old":true}})
        .to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    }
}
fn request(item: i64, slot: i32) -> Request {
    Request {
        slot,
        instance: 0x12345678,
        item,
        compact: false,
        original: Vec::new(),
    }
}
fn body(item: u32, slot: u16, compact: bool) -> Vec<u8> {
    let mut out = slot.to_le_bytes().to_vec();
    if !compact {
        out.push(0);
    }
    out.extend(0x12345678u32.to_le_bytes());
    out.extend(item.to_le_bytes());
    if !compact {
        out.extend([0; 4]);
    }
    out
}
fn metadata() -> Value {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/jar-request-catalog.json"
    ))
    .unwrap()
}

#[test]
fn original_four_rules_positions_and_checked_extension_boundaries() {
    let metadata = metadata();
    assert_eq!(
        metadata["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let rules = metadata["Contracts"].as_array().unwrap();
    assert_eq!(rules.len(), 4);
    for source in rules {
        let item = source["Item"].as_i64().unwrap();
        let rule = jar_contract::rule(item).unwrap();
        assert_eq!(rule.kind as u64, source["Type"].as_u64().unwrap());
        assert_eq!(rule.seconds, source["Seconds"].as_i64().unwrap());
        assert_eq!(source["PetKnown"], false);
        assert!(source["Pet"].is_null());
        for stage in source["Positions"].as_array().unwrap() {
            let extra = stage["Stage"].as_i64().unwrap() as i32;
            for slot in -1..481 {
                let allowed = stage["Slots"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v.as_i64() == Some(i64::from(slot)));
                let row = row(item, slot, 2, extra);
                let next =
                    jar_contract::plan(&json!({}), &row, &request(item, slot), 1_800_000_000)
                        .unwrap();
                assert_eq!(
                    next.is_some(),
                    allowed,
                    "item={item} stage={extra} slot={slot}"
                );
                if let Some(next) = next {
                    let state = next.character.state().unwrap();
                    assert_eq!(state["inventory"], json!([[slot, item, 1]]));
                    assert_eq!(state["other"], json!({"old":true}));
                    assert_eq!(
                        state["skill_switch_cn"],
                        row.state().unwrap()["skill_switch_cn"]
                    );
                }
            }
        }
        for case in source["Extension"].as_array().unwrap() {
            let row = row(item, 65, 2, 0);
            let key = rule.kind.to_string();
            let globals = json!({"PremiumExpirations":{"jar_test":{&key:case["Previous"]},"foreign":{"9":999}}});
            let next = jar_contract::plan(
                &globals,
                &row,
                &request(item, 65),
                case["Now"].as_i64().unwrap(),
            )
            .unwrap();
            assert_eq!(next.is_none(), !case["Error"].is_null());
            if let Some(next) = next {
                assert_eq!(
                    next.globals["PremiumExpirations"]["jar_test"][&key],
                    case["Result"]
                );
                assert_eq!(
                    next.globals["PremiumExpirations"]["foreign"],
                    globals["PremiumExpirations"]["foreign"]
                );
            }
        }
    }
}
#[test]
fn generic_reader_keeps_compact_lock_and_long_request_rejections_separate() {
    let item = 31;
    let original = row(item, 65, 2, 0);
    let empty = row(item, 65, 0, 0);
    assert!(matches!(
        jar_contract::read(Some(&empty), &body(0, 65, true), true, 1_800_000_000).unwrap(),
        Some(Read::Rejected)
    ));
    for compact in [false, true] {
        let bytes = body(item as u32, 65, compact);
        assert!(matches!(
            jar_contract::read(Some(&original), &bytes, true, 1_800_000_000).unwrap(),
            Some(Read::Request(_))
        ));
        assert!(matches!(
            jar_contract::read(Some(&original), &bytes, false, 1_800_000_000).unwrap(),
            Some(Read::Rejected)
        ));
        let mut locked = original.clone();
        let mut state = locked.state().unwrap();
        state["sort_lock"] = json!({"65":false});
        locked.state_json = state.to_string();
        let result = jar_contract::read(Some(&locked), &bytes, true, 1_800_000_000).unwrap();
        if compact {
            assert!(matches!(result, Some(Read::Rejected)));
        } else {
            assert!(matches!(result, Some(Read::Request(_))));
        }
    }
    let mut list = body(31, 65, false);
    list[2] = 7;
    assert!(
        jar_contract::read(Some(&original), &list, true, 1_800_000_000)
            .unwrap()
            .is_none()
    );
    let zero = body(0, 65, true);
    assert!(matches!(
        jar_contract::read(Some(&original), &zero, true, 1_800_000_000).unwrap(),
        Some(Read::Rejected)
    ));
    let zero = body(0, 65, false);
    assert!(matches!(
        jar_contract::read(Some(&original), &zero, true, 1_800_000_000).unwrap(),
        Some(Read::Request(_))
    ));
    assert!(
        jar_contract::read(
            Some(&row(8474, 65, 1, 0)),
            &body(8474, 65, true),
            true,
            1_800_000_000
        )
        .unwrap()
        .is_none()
    );
}
#[test]
fn full_removal_clears_only_source_attributes_and_keeps_unrelated_legacy_duplicates() {
    let mut before = row(44, 65, 1, 0);
    let mut state = before.state().unwrap();
    state["inventory"]
        .as_array_mut()
        .unwrap()
        .extend([json!([66, 8474, 1]), json!([66, 8474, 2])]);
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        state[name] = json!({"65":{"old":true},"66":{"retained":true}});
    }
    before.state_json = state.to_string();
    let next = jar_contract::plan(&json!({}), &before, &request(44, 65), 1_800_000_000)
        .unwrap()
        .unwrap();
    let after = next.character.state().unwrap();
    assert_eq!(after["inventory"], json!([[66, 8474, 1], [66, 8474, 2]]));
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        assert!(after[name].get("65").is_none());
        assert_eq!(after[name]["66"], state[name]["66"]);
    }
    assert_eq!(after["skill_switch_cn"], state["skill_switch_cn"]);
}
#[test]
fn original_byte_dictionary_rejects_sign_space_and_nul_and_preserves_owner_order() {
    let data = metadata();
    for case in data["ByteKeys"].as_array().unwrap() {
        let original = row(31, 65, 2, 0);
        let globals = json!({"PremiumExpirations":{"jar_test":{case["Key"].as_str().unwrap():1}}});
        let result = jar_contract::plan(&globals, &original, &request(31, 65), 1_800_000_000);
        assert_eq!(result.is_ok(), case["Error"].is_null());
    }
    let globals: Value = serde_json::from_str(
        "{\"PremiumExpirations\":{\"jar_test\":{\"97\":3,\"022\":4,\"27\":5}}}",
    )
    .unwrap();
    let next = jar_contract::plan(
        &globals,
        &row(31, 65, 2, 0),
        &request(31, 65),
        1_800_000_000,
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        next.globals["PremiumExpirations"]["jar_test"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        ["97", "22", "27"]
    );
}
