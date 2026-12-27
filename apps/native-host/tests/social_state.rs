use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    entry_actor::{ActorContext, scene_actor},
    social_state::{block_entry_body, block_list_body, standing},
    store::CharacterRecord,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
fn optional_bytes(value: &Value) -> Option<Vec<u8>> {
    value.as_str().map(|s| STANDARD.decode(s).unwrap())
}

#[test]
#[ignore = "actual C# social account publisher; GitHub Actions only"]
fn actual_csharp_social_state_standing_block_list_and_limits() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let social = &source["Game"]["SocialState"];
    let cases = social["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let globals = case["Globals"].clone();
        let original = globals.clone();
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let actual = standing(&globals, &row.account_id, i32::from(row.id)).unwrap();
        assert_eq!(
            i64::from(actual),
            case["Standing"].as_i64().unwrap(),
            "current owner {}",
            case["Name"]
        );
        assert_eq!(
            i64::from(standing(&globals, "social_other_owner", i32::from(row.id)).unwrap()),
            case["OtherStanding"].as_i64().unwrap()
        );
        assert_eq!(
            i64::from(standing(&globals, &row.account_id, 65535).unwrap()),
            case["UnknownStanding"].as_i64().unwrap()
        );
        assert_eq!(
            block_list_body(&globals, &row.account_id).unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "original C120 body {}",
            case["Name"]
        );
        for entry in case["Entries"].as_array().unwrap() {
            assert_eq!(
                block_entry_body(&entry["Record"], true).unwrap(),
                optional_bytes(&entry["WithDate"])
            );
            assert_eq!(
                block_entry_body(&entry["Record"], false).unwrap(),
                optional_bytes(&entry["WithoutDate"])
            );
        }
        let context = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: case["AdventureLevel"].as_u64().unwrap() as u8,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: actual,
            guild_id: 0,
            guild_group: 0,
        };
        assert_eq!(
            scene_actor(&row, &context, case["Now"].as_i64().unwrap()).unwrap(),
            STANDARD.decode(case["Scene"].as_str().unwrap()).unwrap(),
            "original scene standing {}",
            case["Name"]
        );
        assert_eq!(case["Frames"].as_array().unwrap().len(), 1);
        let frame = STANDARD
            .decode(case["Frames"][0].as_str().unwrap())
            .unwrap();
        assert_eq!(frame[0], 1);
        assert_eq!(u16::from_le_bytes(frame[1..3].try_into().unwrap()), 120);
        assert_eq!(
            frame[16..],
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap()
        );
        assert_eq!(globals, original, "read-only social archive");
    }
    let limits = social["LimitCases"].as_array().unwrap();
    assert_eq!(limits.len(), 4);
    for case in limits {
        let count = case["Count"].as_u64().unwrap() as usize;
        let blocks = vec![case["Template"].clone(); count];
        let globals = json!({"SocialAccounts":{"limit_owner":{"Blocks":blocks}}});
        let body = block_list_body(&globals, "limit_owner").unwrap();
        assert_eq!(body.len(), case["Length"].as_u64().unwrap() as usize);
        assert_eq!(
            format!("{:x}", Sha256::digest(&body)),
            case["Sha256"].as_str().unwrap()
        );
        assert_eq!(
            body[..3],
            STANDARD.decode(case["Prefix"].as_str().unwrap()).unwrap()
        );
    }
    let dates = social["DateCases"].as_array().unwrap();
    assert_eq!(dates.len(), 6);
    for case in dates {
        assert_eq!(
            block_entry_body(&case["Record"], true).unwrap().unwrap(),
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap()
        );
    }
    let guards = social["GuardCases"].as_array().unwrap();
    assert_eq!(guards.len(), 4);
    assert_eq!(guards[0]["Frames"].as_array().unwrap().len(), 0);
    assert_eq!(guards[1]["Frames"].as_array().unwrap().len(), 0);
    assert_eq!(guards[2]["Frames"].as_array().unwrap().len(), 1);
    assert_eq!(guards[3]["Frames"].as_array().unwrap().len(), 1);
    println!(
        "NATIVE_SOCIAL_STATE_CSHARP_PASS profiles=16 guards=4 limits=4 dates=6 text=exact owner=isolated standing=signed archive=preserved"
    );
}
