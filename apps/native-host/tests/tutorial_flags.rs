use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    tutorial_flags::{
        POTION_ACK, TUTORIAL_DUNGEONS, TutorialContext, account_flags, account_flags_packet,
        entry_cutscene_flags, initial_flags715, plan143, watched_cutscenes,
    },
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn decoded(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    assert_eq!(
        (
            actual.id,
            &actual.account_id,
            actual.slot,
            &actual.name,
            actual.level,
            actual.job,
            actual.favorite_slot,
            &actual.other
        ),
        (
            expected.id,
            &expected.account_id,
            expected.slot,
            &expected.name,
            expected.level,
            expected.job,
            expected.favorite_slot,
            &expected.other
        )
    );
}

#[test]
#[ignore = "actual C# tutorial flags, C143 and committed tutorial potion receipts; GitHub Actions only"]
fn actual_csharp_tutorial_flags_cutscenes_and_c143_plans() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let source = &source["Game"]["TutorialFlags"];
    assert_eq!(json!(TUTORIAL_DUNGEONS), source["TutorialDungeons"]);
    assert_eq!(POTION_ACK.to_vec(), decoded(&source["PotionAck"]));
    assert_eq!(source["PotionCategory"], "(65, 120)");
    assert_eq!(source["PotionDurability"], 0);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let original = row.clone();
        let globals = case["Globals"].clone();
        let flags = account_flags(&globals, &row.account_id).unwrap();
        assert_eq!(
            flags,
            decoded(&case["Flags"]),
            "actual account flag read {}",
            case["Name"]
        );
        assert_eq!(account_flags_packet(&flags), decoded(&case["Packet715"]));
        assert_eq!(
            initial_flags715(&globals, &row.account_id).unwrap(),
            decoded(&case["Packet715"])
        );
        assert_eq!(watched_cutscenes(&row).unwrap(), decoded(&case["Watched"]));
        assert_eq!(entry_cutscene_flags(&row).unwrap(), decoded(&case["Entry"]));
        assert_eq!(
            account_flags(&globals, "tutorial_other_owner").unwrap(),
            decoded(&case["Other"])
        );
        assert_eq!(
            account_flags(&globals, "").unwrap(),
            decoded(&source["EmptyFlags"])
        );
        assert_eq!(
            globals, case["After"],
            "reads never normalize the raw stored flag list"
        );
        assert_eq!(row, original);
    }
    let commands = source["CommandCases"].as_array().unwrap();
    assert_eq!(commands.len(), 52);
    let mut changed = 0;
    let mut rewards = 0;
    let mut denied = 0;
    let mut bag7115 = 0;
    let mut rejected_setups = std::collections::BTreeSet::new();
    for case in commands {
        let selected: Option<CharacterRecord> =
            serde_json::from_value(case["Selected"].clone()).unwrap();
        let account = selected
            .as_ref()
            .map_or("tcp_account", |r| r.account_id.as_str());
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: case["Globals"].clone(),
            account: AccountRecord {
                id: account.to_owned(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: selected.iter().cloned().collect(),
        };
        let body = decoded(&case["Body"]);
        let context = TutorialContext {
            phase: case["Phase"].as_str().unwrap(),
            current_player: case["Current"].as_bool().unwrap(),
            dungeon: case["Dungeon"].as_u64().unwrap() as u32,
            room: case["Room"].as_i64().unwrap() as i32,
        };
        let plan = plan143(
            &snapshot,
            selected.as_ref(),
            &body,
            case["Now"].as_i64().unwrap(),
            context,
        )
        .unwrap();
        if !case["SetupCommitted"].as_bool().unwrap() {
            assert_eq!(case["SetupAttempted"], true);
            assert_eq!(case["SetupRejected"], true);
            let candidate: CharacterRecord =
                serde_json::from_value(case["SetupCandidate"].clone()).unwrap();
            let physical_before: CharacterRecord =
                serde_json::from_value(case["PhysicalBefore"].clone()).unwrap();
            let physical_after: CharacterRecord =
                serde_json::from_value(case["PhysicalAfter"].clone()).unwrap();
            same_row(&physical_before, &physical_after);
            assert_ne!(candidate.state().unwrap(), physical_before.state().unwrap());
            same_row(selected.as_ref().unwrap(), &candidate);
            assert!(
                !plan.changed,
                "rejected setup remains an in-memory rejection input"
            );
            rejected_setups.insert(case["Name"].as_str().unwrap().to_owned());
        }
        assert_eq!(
            plan.globals, case["After"],
            "actual committed world {}",
            case["Name"]
        );
        let expected: Option<CharacterRecord> =
            serde_json::from_value(case["AfterRow"].clone()).unwrap();
        match (&plan.character, &expected) {
            (Some(a), Some(e)) => same_row(a, e),
            (None, None) => {}
            _ => panic!("selected character changed unexpectedly {}", case["Name"]),
        }
        let expected_changed = snapshot.globals != case["After"]
            || match (&selected, &expected) {
                (Some(a), Some(e)) => a.state().unwrap() != e.state().unwrap(),
                (None, None) => false,
                _ => true,
            };
        assert_eq!(
            plan.changed, expected_changed,
            "source no-op versus write {}",
            case["Name"]
        );
        changed += usize::from(plan.changed);
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            plan.packets.len(),
            frames.len(),
            "complete C143 packet order {}",
            case["Name"]
        );
        for (packet, expected) in plan.packets.iter().zip(frames) {
            let expected = decoded(expected);
            assert!(expected.len() >= 16);
            let seq = u16::from_le_bytes(expected[11..13].try_into().unwrap());
            let actual = encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                seq,
                &packet.body,
                packet.compressed,
            )
            .unwrap();
            assert_eq!(
                actual, expected,
                "actual original C143 frame {} opcode{}",
                case["Name"], packet.opcode
            );
            if packet.class == 1 && packet.opcode == 143 && packet.body.len() == 12 {
                rewards += 1;
            }
            if packet.body == [0, 20, 0] {
                denied += 1;
            }
            if packet.class == 0 && packet.opcode == 13 {
                bag7115 += 1;
            }
        }
        assert_eq!(
            snapshot.globals, case["Globals"],
            "planning leaves the snapshot untouched"
        );
    }
    assert!(
        changed >= 10 && rewards >= 8 && denied >= 5 && bag7115 >= 2,
        "all real receipt paths must execute"
    );
    assert_eq!(
        json!(rejected_setups.into_iter().collect::<Vec<_>>()),
        source["RejectedSetupNames"]
    );
    let malformed = source["MalformedWatched"].as_array().unwrap();
    assert_eq!(malformed.len(), 5);
    for case in malformed {
        assert_eq!(case["Rejected"], true);
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        assert!(watched_cutscenes(&row).is_err());
    }
    println!(
        "NATIVE_TUTORIAL_FLAGS_CSHARP_PASS profiles=16 commands=52 malformed=5 flags=exact history=separate potion=atomic-receipt packets=exact readonly=preserved"
    );
}
