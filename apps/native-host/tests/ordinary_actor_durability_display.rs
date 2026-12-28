//! Pure existing ordinary worn durability projection. No repair or equip.
use dof100_native_host::{
    entry_actor::{ActorContext, detailed_actor, dungeon_detailed_actor},
    store::CharacterRecord,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[test]
#[ignore = "requires actual fixed source pure worn actor digest"]
fn actual_source_existing_actor_durability_display() {
    let expected = std::env::var("CSHARP_ACTOR_DURABILITY_DISPLAY_SHA256").unwrap();
    assert!(expected.len() == 64 && expected.bytes().all(|b| b.is_ascii_hexdigit()));
    let context = ActorContext {
        region: 0,
        channel: 0,
        adventure_name: "",
        adventure_level: 1,
        has_room: false,
        black_diamond: false,
        skill_contract: false,
        speech_standing: 0,
        guild_id: 0,
        guild_group: 0,
    };
    const ITEM: u32 = 100160672;
    let row = CharacterRecord {
        id: 1,
        account_id: "durability-display-fixture".into(),
        slot: 0,
        name: "Local".into(),
        level: 1,
        job: 0,
        state_json: json!({"equipment":[[12, ITEM]],"skills":[]}).to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    let initial = detailed_actor(&row, &context, false, 0).unwrap();
    let cases = [
        None,
        Some("{}"),
        Some(r#"{"65548":0}"#),
        Some(r#"{"65548":7}"#),
        Some(r#"{"65548":7," +065548 ":4}"#),
        Some(r#"{"65548":7,"9":1.5,"065548":2}"#),
        Some(r#"{"9":2147483648,"65548":3}"#),
        Some(r#"{"65548":0,"065548":-1,"+65548":null}"#),
        Some(r#"{"65548":2147483647}"#),
        Some(r#"{"65547":1}"#),
    ];
    let mut digest = Sha256::new();
    for case in cases {
        let mut candidate = row.clone();
        if let Some(raw) = case {
            let mut state = candidate.state().unwrap();
            state["durability"] = serde_json::from_str::<Value>(raw).unwrap();
            candidate.state_json = state.to_string();
        }
        let before = candidate.clone();
        assert_eq!(
            detailed_actor(&candidate, &context, false, 0).unwrap(),
            initial
        );
        for worn in [
            detailed_actor(&candidate, &context, true, 0).unwrap(),
            dungeon_detailed_actor(&candidate, &context, 0).unwrap(),
        ] {
            assert_eq!(worn[133], 1);
            let record = &worn[134..249];
            assert_eq!(&record[1..5], &ITEM.to_le_bytes());
            digest.update(record);
        }
        assert!(candidate == before);
    }
    assert_eq!(format!("{:x}", digest.finalize()), expected);
    println!(
        "NATIVE_ACTOR_DURABILITY_DISPLAY_PASS cases=10 worn_views=2 select=empty no_state=true"
    );
}
