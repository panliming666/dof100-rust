use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    elite_loading::{EliteLoadContext, plan_elite_load},
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;

#[test]
#[ignore = "actual pinned C# C1810 handler and complete nonempty N1382; GitHub Actions only"]
fn actual_csharp_elite_actor_loading_equipment_skills_and_guards() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["EliteLoading"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 48);
    let mut accepted = 0;
    let mut refused = 0;
    let mut nonempty = 0;
    for case in cases {
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let owner: Option<CharacterRecord> = serde_json::from_value(case["Owner"].clone()).unwrap();
        let context = &case["Context"];
        let context = EliteLoadContext {
            account: context["Account"].as_str().unwrap(),
            current_player: context["CurrentPlayer"].as_bool().unwrap(),
            login_channel_type: context["LoginChannelType"].as_i64().unwrap() as i32,
            dark_ship: context["DarkShip"].as_bool().unwrap(),
            elite_owner: context["EliteOwner"].as_i64().unwrap() as i32,
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let plan = plan_elite_load(
            &snapshot,
            owner.as_ref(),
            &body,
            &context,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            plan.elite_owner,
            case["EliteOwner"].as_i64().unwrap() as i32,
            "source owner assignment {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&plan.loaded).unwrap(),
            case["Loaded"],
            "source loaded APC slots {}",
            case["Name"]
        );
        assert_eq!(
            snapshot.globals, case["AfterGlobals"],
            "source load has no account write {}",
            case["Name"]
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            plan.packets.len(),
            frames.len(),
            "source packet batch {}",
            case["Name"]
        );
        for (index, (actual, expected)) in plan.packets.iter().zip(frames).enumerate() {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert!(expected.len() >= 16);
            assert_eq!(
                actual.class, expected[0],
                "source class {} #{index}",
                case["Name"]
            );
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap()),
                "source opcode {} #{index}",
                case["Name"]
            );
            assert_eq!(
                actual.body,
                expected[16..],
                "complete source N1810/N1382/N1887 {} #{index}",
                case["Name"]
            );
        }
        if plan.packets.len() == 3 {
            accepted += 1;
        } else {
            refused += 1;
        }
        nonempty += usize::from(plan.loaded.is_some());
    }
    assert!(accepted >= 25 && refused >= 10 && nonempty >= 25);
    println!(
        "NATIVE_ELITE_LOADING_CSHARP_PASS cases={} accepted={} refused={} nonempty={} N1382=exact gear+avatar+craft+skill=actual",
        cases.len(),
        accepted,
        refused,
        nonempty
    );
}

#[test]
#[ignore = "actual pinned C# C1718 response ordering and same-account peer broadcasts; GitHub Actions only"]
fn actual_csharp_elite_save_command_refresh_and_peer_broadcasts() {
    use dof100_native_host::{
        elite_deployment::EliteParty,
        elite_loading::{EliteSaveContext, plan_elite_save_command},
    };
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["EliteLoading"];
    let cases = data["CommandCases"].as_array().unwrap();
    assert_eq!(cases.len(), 48);
    let mut saved = 0;
    let mut refused = 0;
    let mut failed_reloads = 0;
    let mut reloads = 0;
    let mut ignored = 0;
    for case in cases {
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let owner: Option<CharacterRecord> = serde_json::from_value(case["Owner"].clone()).unwrap();
        let raw = &case["Context"];
        let loaded: Option<EliteParty> = serde_json::from_value(raw["Loaded"].clone()).unwrap();
        let context = EliteSaveContext {
            load: EliteLoadContext {
                account: raw["Account"].as_str().unwrap(),
                current_player: raw["CurrentPlayer"].as_bool().unwrap(),
                login_channel_type: raw["LoginChannelType"].as_i64().unwrap() as i32,
                dark_ship: raw["DarkShip"].as_bool().unwrap(),
                elite_owner: raw["EliteOwner"].as_i64().unwrap() as i32,
            },
            phase: raw["Phase"].as_str().unwrap(),
            loaded: loaded.as_ref(),
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let plan = plan_elite_save_command(
            &snapshot,
            owner.as_ref(),
            &body,
            &context,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            plan.globals, case["AfterGlobals"],
            "source complete account edit {}",
            case["Name"]
        );
        assert_eq!(
            plan.changed,
            case["Changed"].as_bool().unwrap(),
            "source storage write {}",
            case["Name"]
        );
        assert_eq!(
            plan.saved,
            case["Saved"].as_bool().unwrap(),
            "source successful peer publication {}",
            case["Name"]
        );
        assert_eq!(
            plan.elite_owner,
            case["EliteOwner"].as_i64().unwrap() as i32
        );
        assert_eq!(
            serde_json::to_value(&plan.loaded).unwrap(),
            case["Loaded"],
            "source load invalidation/reload {}",
            case["Name"]
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            plan.packets.len(),
            frames.len(),
            "source full command batch {}",
            case["Name"]
        );
        for (index, (actual, expected)) in plan.packets.iter().zip(frames).enumerate() {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert!(expected.len() >= 16);
            assert_eq!(
                actual.class, expected[0],
                "source class {} #{index}",
                case["Name"]
            );
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap()),
                "source opcode {} #{index}",
                case["Name"]
            );
            assert_eq!(
                actual.body,
                expected[16..],
                "source N1762 and immediate squad loading {} #{index}",
                case["Name"]
            );
        }
        let shared = case["SharedFrames"].as_array().unwrap();
        assert_eq!(
            shared.len(),
            usize::from(plan.shared_notification.is_some())
        );
        if let Some(notification) = plan.shared_notification {
            let frame = STANDARD.decode(shared[0].as_str().unwrap()).unwrap();
            assert_eq!(frame[0], 0);
            assert_eq!(u16::from_le_bytes(frame[1..3].try_into().unwrap()), 1762);
            assert_eq!(notification, frame[16..]);
        }
        assert!(
            case["DungeonPeerFrames"].as_array().unwrap().is_empty(),
            "source only shares to Town peers"
        );
        if plan.saved {
            saved += 1;
        } else {
            refused += 1;
        }
        failed_reloads +=
            usize::from(plan.packets.iter().any(|packet| {
                packet.class == 1 && packet.opcode == 1810 && packet.body == [0, 1, 0]
            }));
        reloads += usize::from(plan.packets.len() > 1);
        ignored += usize::from(plan.packets.is_empty());
    }
    assert!(
        failed_reloads >= 1,
        "actual saved preset with refused automatic details preserves the account save and peer notification"
    );
    assert!(saved > 15 && refused > 10 && reloads >= 2 && ignored >= 4);
    println!(
        "NATIVE_ELITE_SAVE_COMMAND_CSHARP_PASS cases={} saved={} refused={} squad-reloads={} ignored={} failed-reloads={failed_reloads} peer=actualTown siblingDungeon=excluded",
        cases.len(),
        saved,
        refused,
        reloads,
        ignored
    );
}

#[test]
#[ignore = "actual pinned C# SendElitePartiesAsync ownership and reset behavior; GitHub Actions only"]
fn actual_csharp_elite_refresh_reset_and_selection_guards() {
    use dof100_native_host::{elite_deployment::EliteParty, elite_loading::plan_elite_refresh};
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["EliteLoading"];
    let cases = data["RefreshCases"].as_array().unwrap();
    assert_eq!(cases.len(), 48);
    let mut sent = 0;
    let mut offline_sent = 0;
    for case in cases {
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let owner: Option<CharacterRecord> = serde_json::from_value(case["Owner"].clone()).unwrap();
        let raw = &case["Context"];
        let loaded: Option<EliteParty> = serde_json::from_value(raw["Loaded"].clone()).unwrap();
        let plan = plan_elite_refresh(
            &snapshot,
            owner.as_ref(),
            raw["Account"].as_str().unwrap(),
            raw["EliteOwner"].as_i64().unwrap() as i32,
            loaded.as_ref(),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            plan.elite_owner,
            case["EliteOwner"].as_i64().unwrap() as i32,
            "source refresh owner {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&plan.loaded).unwrap(),
            case["Loaded"],
            "source refresh clears valid owner's old load {}",
            case["Name"]
        );
        assert_eq!(
            snapshot.globals, case["AfterGlobals"],
            "source refresh has no durable write {}",
            case["Name"]
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(plan.packets.len(), frames.len());
        for (actual, expected) in plan.packets.iter().zip(frames) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert!(expected.len() >= 16);
            assert_eq!(actual.class, expected[0]);
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert_eq!(
                actual.body,
                expected[16..],
                "source refresh N1762 {}",
                case["Name"]
            );
        }
        if !plan.packets.is_empty() {
            sent += 1;
            offline_sent += usize::from(!raw["CurrentPlayer"].as_bool().unwrap());
        }
    }
    assert_eq!(sent, 46);
    assert_eq!(offline_sent, 2);
    println!(
        "NATIVE_ELITE_REFRESH_CSHARP_PASS cases={} sent={} offline-sent={} oldload=reset ownership=actual CurrentPlayer=not-a-guard",
        cases.len(),
        sent,
        offline_sent
    );
}

#[test]
#[ignore = "actual pinned C# nullable craft references and dictionary converter; GitHub Actions only"]
fn actual_csharp_elite_craft_nulls_aliases_and_unused_records() {
    use dof100_native_host::elite_loading::{EliteActorView, elite_characters_body};
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["EliteLoading"]["ReferenceCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 24);
    let mut errors = 0;
    let mut encoded = 0;
    for case in cases {
        let raw = &case["Actor"];
        let skills = raw["Skills"]
            .as_array()
            .unwrap()
            .iter()
            .map(|cells| {
                (
                    cells[0].as_i64().unwrap() as i32,
                    (
                        cells[1].as_i64().unwrap() as i32,
                        cells[2].as_i64().unwrap() as i32,
                    ),
                )
            })
            .collect();
        let actor = EliteActorView {
            slot: raw["Slot"].as_u64().unwrap() as usize,
            role: serde_json::from_value(raw["Role"].clone()).unwrap(),
            skills,
        };
        let actual = elite_characters_body(
            case["Owner"].as_u64().unwrap() as u16,
            &[actor],
            case["Now"].as_i64().unwrap(),
        );
        assert_eq!(
            actual.is_err(),
            case["Rejected"].as_bool().unwrap(),
            "actual nullable references/dictionary conversion {}",
            case["Name"]
        );
        match actual {
            Ok(body) => {
                encoded += 1;
                assert_eq!(
                    serde_json::to_value(body.map(|body| STANDARD.encode(body))).unwrap(),
                    case["Details"],
                    "actual N1382 reference output {}",
                    case["Name"]
                );
            }
            Err(_) => errors += 1,
        }
    }
    assert!(errors >= 8 && encoded >= 8);
    println!(
        "NATIVE_ELITE_CRAFT_REFERENCE_CSHARP_PASS cases={} encoded={} errors={} nullable=actual aliases=actual unused=preserved",
        cases.len(),
        encoded,
        errors
    );
}
