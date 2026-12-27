use base64::Engine;
use dof100_native_host::{
    elite_deployment::{
        DarkDeployment, EliteDeploymentContext, EliteParty, eligible_key, elite1762_body, group_of,
        plan_elite_deployment, visible_parties,
    },
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
};
use serde_json::{Value, json};

#[test]
#[ignore = "actual pinned C# first-load NoteEliteDeployment and DarkRun.ObserveGroup; GitHub Actions only"]
fn actual_csharp_elite_deployment_bindings_days_and_trace_observation() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["EliteDeployment"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 39);
    let mut changed = 0;
    let mut rejected = 0;
    let mut observed = 0;
    for case in cases {
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: serde_json::from_value::<AccountRecord>(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let notification = &case["Notification"];
        let now = case["Now"].as_i64().unwrap();
        let visible = visible_parties(&snapshot, now);
        assert_eq!(
            visible.is_err(),
            notification["Parties"].is_null(),
            "source visible groups {}",
            case["Name"]
        );
        if let Ok(parties) = visible {
            assert_eq!(
                serde_json::to_value(parties).unwrap(),
                notification["Parties"],
                "source retained APC holes {}",
                case["Name"]
            );
        }
        let body = elite1762_body(&snapshot, now);
        assert_eq!(
            body.is_err(),
            notification["Rejected"].as_bool().unwrap(),
            "source N1762 encoding error {}",
            case["Name"]
        );
        if let Ok(body) = body {
            assert_eq!(
                base64::engine::general_purpose::STANDARD.encode(body),
                notification["Body"].as_str().unwrap(),
                "source exact N1762 bytes {}",
                case["Name"]
            );
        }
        let owner: Option<CharacterRecord> = serde_json::from_value(case["Owner"].clone()).unwrap();
        let source_context = &case["Context"];
        let loaded: Option<EliteParty> =
            serde_json::from_value(source_context["Loaded"].clone()).unwrap();
        let dark: Option<DarkDeployment> =
            serde_json::from_value(source_context["Dark"].clone()).unwrap();
        let context = EliteDeploymentContext {
            account: source_context["Account"].as_str().unwrap(),
            dungeon_id: source_context["DungeonId"].as_u64().unwrap() as u32,
            map_id: source_context["MapId"].as_u64().unwrap() as u32,
            elite_owner: source_context["EliteOwner"].as_i64().unwrap() as i32,
            party_id: source_context["PartyId"].as_u64().unwrap() as u32,
            solo_raid_squad: source_context["SoloRaidSquad"].as_bool().unwrap(),
            loaded: loaded.as_ref(),
            dark: dark.as_ref(),
        };
        let plan = plan_elite_deployment(
            &snapshot,
            owner.as_ref(),
            &context,
            case["Now"].as_i64().unwrap(),
        );
        assert_eq!(
            plan.is_err(),
            case["Rejected"].as_bool().unwrap(),
            "source exception/whole-plan behavior {}",
            case["Name"]
        );
        if let Ok(plan) = plan {
            assert_eq!(
                plan.globals, case["AfterGlobals"],
                "complete source world/account write {}",
                case["Name"]
            );
            assert_eq!(
                plan.changed,
                case["Changed"].as_bool().unwrap(),
                "actual durable change {}",
                case["Name"]
            );
            assert_eq!(
                serde_json::to_value(&plan.dark).unwrap(),
                case["Dark"],
                "source one-time trace deployment qualification {}",
                case["Name"]
            );
            if plan.changed {
                changed += 1;
            } else {
                assert_eq!(
                    plan.globals, snapshot.globals,
                    "read/reset alone creates no source save"
                );
            }
            if plan.dark.as_ref().is_some_and(|d| d.checked_deployment) {
                observed += 1;
            }
        } else {
            rejected += 1;
            assert_eq!(
                case["Globals"], case["AfterGlobals"],
                "source exception retains physical account state"
            );
        }
    }
    assert!(changed >= 10);
    assert_eq!(rejected, 5);
    assert!(observed >= 20);
    let sample: CharacterRecord =
        serde_json::from_value(cases[0]["Characters"][0].clone()).unwrap();
    let eligibility = data["Eligibility"].as_array().unwrap();
    assert_eq!(eligibility.len(), 8192);
    for case in eligibility {
        let mut row = sample.clone();
        row.job = case["Job"].as_u64().unwrap() as u8;
        row.level = case["Level"].as_u64().unwrap() as u8;
        row.state_json = json!({"grow_type":case["Grow"]}).to_string();
        assert_eq!(
            serde_json::to_value(eligible_key(&row).unwrap()).unwrap(),
            case["Key"],
            "actual complete career eligibility {case}"
        );
    }
    for case in data["Groups"].as_array().unwrap() {
        assert_eq!(
            group_of(case["Dungeon"].as_u64().unwrap() as u32),
            case["Group"].as_i64().unwrap() as i32
        );
    }
    println!(
        "NATIVE_ELITE_DEPLOYMENT_CSHARP_PASS cases=39 eligibility=8192 writes={changed} rejected={rejected} loaded=required days=source trace=one-time foreign=preserved"
    );
}

#[test]
#[ignore = "actual pinned C# C1718 block reader and SaveEliteParty MySQL writes; GitHub Actions only"]
fn actual_csharp_elite_preset_reader_and_store_save() {
    use dof100_native_host::elite_deployment::{plan_elite_edit, read_elite_party};
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["EliteDeployment"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let read = data["ReadCases"].as_array().unwrap();
    assert_eq!(read.len(), 32);
    for case in read {
        let body = base64::engine::general_purpose::STANDARD
            .decode(case["Body"].as_str().unwrap())
            .unwrap();
        assert_eq!(
            serde_json::to_value(read_elite_party(&body)).unwrap(),
            case["Parsed"],
            "source C1718 exact parser {}",
            case["Name"]
        );
    }
    let saves = data["SaveCases"].as_array().unwrap();
    assert_eq!(saves.len(), 39);
    let mut saved = 0;
    let mut refused = 0;
    let mut exceptions = 0;
    for case in saves {
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            globals: case["Globals"].clone(),
            characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
        };
        let owner: CharacterRecord = serde_json::from_value(case["Owner"].clone()).unwrap();
        let party: EliteParty = serde_json::from_value(case["Party"].clone()).unwrap();
        let plan = plan_elite_edit(&snapshot, &owner, &party, case["Now"].as_i64().unwrap());
        assert_eq!(
            plan.is_err(),
            case["Rejected"].as_bool().unwrap(),
            "source save exception {}",
            case["Name"]
        );
        match plan {
            Ok(plan) => {
                assert_eq!(
                    plan.saved,
                    case["Saved"].as_bool().unwrap(),
                    "source save predicate {}",
                    case["Name"]
                );
                assert_eq!(
                    plan.changed,
                    case["Changed"].as_bool().unwrap(),
                    "source durable write {}",
                    case["Name"]
                );
                assert_eq!(
                    plan.globals, case["AfterGlobals"],
                    "source complete account preservation {}",
                    case["Name"]
                );
                if plan.saved {
                    saved += 1;
                } else {
                    refused += 1;
                }
            }
            Err(_) => {
                exceptions += 1;
                assert_eq!(case["Globals"], case["AfterGlobals"]);
            }
        }
    }
    assert!(saved > 0 && refused > 0 && exceptions > 0);
    println!(
        "NATIVE_ELITE_EDIT_CSHARP_PASS read={} saves={} accepted={} refused={} exceptions={}",
        read.len(),
        saves.len(),
        saved,
        refused,
        exceptions
    );
}
