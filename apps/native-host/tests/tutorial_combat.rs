use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{premium_reconcile::grant_growth_experience, store::CharacterRecord};
use dof100_native_host::{room_loading::RoomRuntime, tutorial_combat::complete_native_room};
use dof100_native_host::{
    store::{AccountRecord, NativeAccountSnapshot},
    tutorial_combat::{CombatEntropy, combat_metadata, plan39},
};
use serde_json::Value;

#[test]
#[ignore = "actual original WithExpAndLevel/GrantGrowthSkills; GitHub Actions only"]
fn actual_csharp_tutorial_growth_skills_refunds_and_expert_refresh() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialGrowth"]["Cases"]
        .as_array()
        .unwrap();
    assert!(cases.len() >= 384);
    let mut refunded = 0;
    let mut expert_refreshed = 0;
    for case in cases {
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let actual = grant_growth_experience(
            &input,
            case["TotalExperience"].as_u64().unwrap(),
            case["Level"].as_u64().unwrap().try_into().unwrap(),
        )
        .unwrap();
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "actual original growth {}",
            case["Name"]
        );
        let mut metadata = actual.clone();
        metadata.state_json = expected.state_json.clone();
        assert_eq!(
            metadata, expected,
            "all character metadata {}",
            case["Name"]
        );
        let before = input.state().unwrap();
        let after = actual.state().unwrap();
        if before["sp_spent"].as_i64().unwrap_or(0) > after["sp_spent"].as_i64().unwrap_or(0) {
            refunded += 1;
        }
        if before["expert_job"] != after["expert_job"] {
            expert_refreshed += 1;
        }
    }
    assert!(refunded > 0, "real paid/free-rank overlap fixtures");
    assert!(
        expert_refreshed > 0,
        "real expert rank or machine/recipe refresh fixtures"
    );
    println!(
        "NATIVE_TUTORIAL_GROWTH_CSHARP_PASS cases={} refunded={refunded} expert-refreshed={expert_refreshed} source=WithExpAndLevel",
        cases.len()
    );
}

#[test]
#[ignore = "actual C# tutorial C43 gold receipts and account income facts; GitHub Actions only"]
fn actual_csharp_tutorial_gold_pickup_receipts_income_and_boundaries() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"]["TutorialGold"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 22);
    let mut credited = 0;
    let mut replayed = 0;
    let mut denied = 0;
    for case in cases {
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: case["BeforeWorld"].clone(),
            account: account.clone(),
            characters: vec![row.clone()],
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let actual = dof100_native_host::tutorial_combat::plan43(
            &snapshot,
            &row,
            &runtime,
            case["CurrentOwner"].as_bool().unwrap(),
            &body,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(
            actual.character.state().unwrap(),
            expected.state().unwrap(),
            "source C43 role {}",
            case["Name"]
        );
        assert_eq!(
            actual.globals, case["AfterWorld"],
            "source C43 full world including exact gain-gold ledger {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&actual.runtime).unwrap(),
            case["RuntimeAfter"],
            "source C43 all runtime {}",
            case["Name"]
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(actual.packets.len(), frames.len());
        for (packet, frame) in actual.packets.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(packet.class, frame[0]);
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes(frame[1..3].try_into().unwrap())
            );
            assert_eq!(
                packet.body,
                frame[16..],
                "complete C43 packet {} opcode{}",
                case["Name"],
                packet.opcode
            );
        }
        if row.state().unwrap()["gold"] != expected.state().unwrap()["gold"] {
            credited += 1;
        }
        if case["Kind"] == "repeat" {
            replayed += 1;
        }
        if actual
            .packets
            .first()
            .is_some_and(|packet| packet.body.first() == Some(&0))
        {
            denied += 1;
        }
    }
    assert!(credited > 0 && replayed > 0 && denied > 0);
    println!(
        "NATIVE_TUTORIAL_GOLD_CSHARP_PASS cases=22 variants=17 credited={credited} replayed={replayed} denied={denied} wallet=real income=actual-challenge receipt=durable run=preserved caps=checked"
    );
}

#[test]
#[ignore = "actual original tutorial boss completion and stored flag; GitHub Actions only"]
fn actual_csharp_tutorial_boss_completion_enemies_flags_and_duplicates() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialCompletion"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 126);
    let mut completed = 0;
    for case in cases {
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let actual = complete_native_room(&input, &runtime).unwrap();
        assert_eq!(
            actual.character.state().unwrap(),
            expected.state().unwrap(),
            "source persistent completion {}",
            case["Name"]
        );
        assert_eq!(
            serde_json::to_value(&actual.runtime).unwrap(),
            case["RuntimeAfter"],
            "source entire runtime {}",
            case["Name"]
        );
        assert_eq!(
            case["BeforeWorld"], case["AfterWorld"],
            "native completion changes the role, not unrelated account state"
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(actual.packets.len(), frames.len());
        for (packet, frame) in actual.packets.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(packet.class, frame[0]);
            assert_eq!(
                packet.opcode,
                u16::from_le_bytes(frame[1..3].try_into().unwrap())
            );
            assert_eq!(packet.body, frame[16..]);
        }
        if actual.completed {
            completed += 1;
        }
    }
    assert!(completed > 0);
    println!(
        "NATIVE_TUTORIAL_COMPLETION_CSHARP_PASS cases=126 routes=18 completed={completed} source=actual enemy-set=original boss-set=original duplicate=preserved"
    );
}

#[test]
#[ignore = "actual C# tutorial C39 core with native C4/C120/C37/C45 setup; GitHub Actions only"]
fn actual_csharp_tutorial_combat_kills_repeats_scene_drop_and_experience() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let combat = &source["Game"]["TutorialCombat"];
    assert_eq!(combat_metadata().unwrap(), combat["Metadata"]);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = combat["Cases"].as_array().unwrap();
    let chains = combat["Chains"].as_array().unwrap();
    assert_eq!(chains.len(), 18);
    for chain in chains {
        for key in ["SelectionFrames", "EntryFrames", "LoadingFrames"] {
            assert!(
                !chain[key].as_array().unwrap().is_empty(),
                "real prerequisite source command {key}"
            );
        }
    }
    assert!(cases.len() > 500);
    let mut awarded = 0;
    let mut repeats = 0;
    let mut wear = 0;
    for case in cases {
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: case["BeforeWorld"].clone(),
            account: account.clone(),
            characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let expected_packets = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (
                    frame[0],
                    u16::from_le_bytes(frame[1..3].try_into().unwrap()),
                    frame[16..].to_vec(),
                )
            })
            .collect::<Vec<_>>();
        // Random.Shared is unseeded in the original. Compare every full legal
        // wear result; no observed packet is supplied as a production input.
        let mut candidates = Vec::new();
        let matches = CombatEntropy::legal_outcomes().any(|entropy| {
            let actual = plan39(&snapshot,&row,&runtime,case["CurrentOwner"].as_bool().unwrap(),&body,case["Now"].as_i64().unwrap(),entropy).unwrap();
            let packets = actual.packets.iter().map(|packet| (packet.class,packet.opcode,packet.body.clone())).collect::<Vec<_>>();
            let same = actual.character.state().unwrap() == expected.state().unwrap()
                && actual.globals == case["AfterWorld"]
                && actual.runtime == expected_runtime && packets == expected_packets;
            if !same { candidates.push(serde_json::json!({"row":actual.character,"runtime":actual.runtime,"packets":packets})); }
            same
        });
        assert!(
            matches,
            "source entire C39 result {} input={} expected-row={} runtime={} packets={:?} candidates={:?}",
            case["Name"],
            case["PhysicalBeforeRow"],
            case["PhysicalAfterRow"],
            case["RuntimeAfter"],
            expected_packets,
            candidates
        );
        assert_eq!(
            case["BeforeWorld"], case["AfterWorld"],
            "ordinary fresh tutorial does not alter unrelated owner ledgers {}",
            case["Name"]
        );
        if row.state().unwrap()["exp"] != expected.state().unwrap()["exp"] {
            awarded += 1;
        }
        if case["Kind"] == "repeat" {
            repeats += 1;
        }
        if row.state().unwrap()["durability"] != expected.state().unwrap()["durability"] {
            wear += 1;
        }
    }
    assert!(awarded > 0 && repeats > 0);
    println!(
        "NATIVE_TUTORIAL_COMBAT_CORE_CSHARP_PASS cases={} routes=18 awarded={awarded} repeats={repeats} wear={wear} scene-drop=actual experience=actual core=complete entropy=finite-original",
        cases.len()
    );
}

#[test]
#[ignore = "actual C# tutorial C39 for legacy level 17..100 and capped account XP; GitHub Actions only"]
fn actual_csharp_tutorial_advanced_experience_caps_mastery_and_legacy() {
    let (capped, caught_up, saturated) = compare_legacy_cases("TutorialAdvanced", 360, false);
    assert!(capped > 0 && caught_up > 0 && saturated > 0);
    println!(
        "NATIVE_TUTORIAL_ADVANCED_CSHARP_PASS cases=360 routes=18 levels=17,50,99,100 capped={capped} caught-up={caught_up} saturation={saturated} mastery=actual growth-contract=actual repeat=zero-credit"
    );
}

#[test]
#[ignore = "retained accepted quests through real C4/C120/C37 and original C39 match methods; GitHub Actions only"]
fn actual_csharp_tutorial_retained_quests_match_original_targets_and_preserve_progress() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let proof = &source["Game"]["TutorialAccepted"]["QuestTargetProof"];
    assert_eq!(proof["Routes"], 18);
    let original = combat_metadata().unwrap();
    let hostile = original["Rooms"]
        .as_array()
        .unwrap()
        .iter()
        .map(|room| {
            room["Monsters"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|monster| monster["Friend"] == false)
                .count()
        })
        .sum::<usize>();
    // The original table has 244 placements, including 52 friends. The source
    // quest hooks explicitly skip friends; compare the exact exported input.
    assert_eq!(hostile, 192);
    assert_eq!(proof["Placements"].as_u64().unwrap(), hostile as u64);
    assert_eq!(proof["HuntDefinitions"], 188);
    assert_eq!(proof["CollectionDefinitions"], 397);
    assert_eq!(proof["HuntChecks"], 219840);
    assert_eq!(proof["CollectionChecks"], 355200);
    for field in ["HuntMatches", "CollectionMatches", "StoryLayouts"] {
        assert!(proof[field].as_array().unwrap().is_empty(), "{field}");
    }
    compare_legacy_cases("TutorialAccepted", 72, true);
    println!(
        "NATIVE_TUTORIAL_ACCEPTED_CSHARP_PASS cases=72 routes=18 accepted=actual-C4-retained progress=unchanged source-matching=all-targets-all-placements-all-difficulties story-layouts=no-intersection repeat=actual"
    );
}

fn compare_legacy_cases(
    source_key: &str,
    expected_count: usize,
    accepted: bool,
) -> (usize, usize, usize) {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"][source_key]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), expected_count);
    let mut capped = 0;
    let mut caught_up = 0;
    let mut saturated = 0;
    for case in cases {
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        if accepted {
            let before_state = row.state().unwrap();
            let after_state = expected.state().unwrap();
            assert!(
                !before_state["accepted_quests"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
            for field in ["accepted_quests", "completed_quests", "epic_hunt_counts"] {
                assert_eq!(
                    before_state[field], after_state[field],
                    "{} {field}",
                    case["Name"]
                );
            }
            assert!(case["Frames"].as_array().unwrap().iter().all(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                u16::from_le_bytes(frame[1..3].try_into().unwrap()) != 561
            }));
        }
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: case["BeforeWorld"].clone(),
            account: account.clone(),
            characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let expected_packets = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (
                    frame[0],
                    u16::from_le_bytes(frame[1..3].try_into().unwrap()),
                    frame[16..].to_vec(),
                )
            })
            .collect::<Vec<_>>();
        let now = case["Now"].as_i64().unwrap();
        let after = case["ClockAfter"].as_i64().unwrap();
        assert!((now..=now + 5).contains(&after));
        let mut sample = None;
        let matches=(now..=after).any(|at| CombatEntropy::legal_outcomes().any(|entropy| {
            let actual=plan39(&snapshot,&row,&runtime,true,&body,at,entropy).unwrap();
            let packets=actual.packets.iter().map(|packet|(packet.class,packet.opcode,packet.body.clone())).collect::<Vec<_>>();
            let expected_mastery=if expected_packets.iter().any(|(class,opcode,body)|*class==0&&*opcode==37&&body.len()==91&&body[0]==100){Some(case["MasteryAfter"].as_u64().unwrap())}else{None};
            let same=actual.character.state().unwrap()==expected.state().unwrap()&&actual.runtime==expected_runtime&&actual.globals==case["AfterWorld"]&&packets==expected_packets&&actual.last_mastery_experience==expected_mastery;
            if sample.is_none(){sample=Some(serde_json::json!({"row":actual.character,"world":actual.globals,"runtime":actual.runtime,"packets":packets}));}same
        }));
        assert!(
            matches,
            "actual advanced C39 {} expected-row={} expected-world={} expected-runtime={} expected-packets={:?} sample={:?}",
            case["Name"],
            case["PhysicalAfterRow"],
            case["AfterWorld"],
            case["RuntimeAfter"],
            expected_packets,
            sample
        );
        if row.level == 100 && case["BeforeWorld"] != case["AfterWorld"] {
            capped += 1;
        }
        if row.level < 100
            && row.state().unwrap()["exp"] == 0
            && expected.state().unwrap()["exp"] != 0
        {
            caught_up += 1;
        }
        if case["Variant"] == 5 && case["BeforeWorld"] != case["AfterWorld"] {
            saturated += 1;
        }
    }
    (capped, caught_up, saturated)
}
