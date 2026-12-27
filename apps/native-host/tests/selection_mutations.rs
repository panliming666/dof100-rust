use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    premium_state::PremiumView,
    selection_switch::{
        SelectionSaveFailure, SelectionSaveKind, SelectionStage, plan_stage, prepare_character,
    },
    skill_switch_projection::{active_switch, inventory_body, wears_learned_light_sword},
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;
use std::collections::BTreeSet;
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["Game"]["SelectionMutations"]["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    source
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn snapshot(case: &Value, globals: &Value, roles: &Value) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: 0,
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        globals: globals.clone(),
        characters: serde_json::from_value(roles.clone()).unwrap(),
    }
}
fn equal(actual: &CharacterRecord, expected: &CharacterRecord, name: &str) {
    assert_eq!(actual.id, expected.id, "source id {name}");
    assert_eq!(actual.account_id, expected.account_id);
    assert_eq!(actual.level, expected.level, "source header level {name}");
    assert_eq!(actual.job, expected.job);
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "actual physical state {name}"
    );
}
fn stage(name: &str) -> SelectionStage {
    match name {
        "Starter" => SelectionStage::Starter,
        "Level" => SelectionStage::LevelDirect,
        "Growth" => SelectionStage::Growth,
        "Guide" => SelectionStage::Guide,
        "AcceptedAppend" => SelectionStage::AcceptedAppend,
        "AcceptedRetain" => SelectionStage::AcceptedRetain,
        "Perks" => SelectionStage::Perks,
        "Avatar" => SelectionStage::Avatar,
        "DailyFatigue" => SelectionStage::DailyFatigue,
        "LegacyFragments" => SelectionStage::LegacyFragments,
        "DenseOre" => SelectionStage::DenseOre,
        "Medals" => SelectionStage::Medals,
        "SharedQuests" => SelectionStage::SharedQuests,
        "Mail" => SelectionStage::MailMarker,
        _ => SelectionStage::Hunt(
            name.strip_prefix("Hunt:")
                .expect("original C4 stage")
                .parse()
                .unwrap(),
        ),
    }
}
#[test]
#[ignore = "actual C# C4 migration phases, individual save candidates and ACK boundary; GitHub Actions only"]
fn actual_csharp_selection_mutations_stage_candidates_and_ack_boundary() {
    let source = source();
    let cases = source["Game"]["SelectionMutations"]["Stages"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 16);
    let mut writes = 0;
    let mut reached = BTreeSet::new();
    for case in cases {
        assert_eq!(case["Stopped"], false);
        assert_eq!(case["FaultInjected"], false);
        assert_eq!(case["AckEligible"], true);
        let now = case["Now"].as_i64().unwrap();
        let initial = row(&case["Initial"]);
        let original = snapshot(case, &case["Globals"], &case["Characters"]);
        let whole = prepare_character(&original, &initial, now).unwrap();
        equal(
            &whole.character,
            &row(&case["BeforeMail"]),
            case["Name"].as_str().unwrap(),
        );
        let mut expected_commits: Vec<&str> = Vec::new();
        let phases = case["Phases"].as_array().unwrap();
        for phase in phases {
            let name = phase["Name"].as_str().unwrap();
            let before = row(&phase["Before"]);
            let after = row(&phase["After"]);
            assert!(phase["Error"].is_null());
            assert_eq!(phase["Stopped"], false);
            if name == "AdventureLogin" {
                equal(
                    &before,
                    &after,
                    "account login does not replace the selected physical role",
                );
                continue;
            }
            let snapshot = snapshot(
                case,
                &phase["GlobalsBefore"],
                &phase["PhysicalRosterBefore"],
            );
            let candidate = plan_stage(&snapshot, &before, stage(name), now).unwrap();
            equal(&candidate.before, &before, "stage source input");
            equal(&candidate.next, &after, name);
            let committed = phase["SqlCommits"].as_i64().unwrap();
            assert!(
                committed == 0 || committed == 1,
                "single source operation {name}"
            );
            assert_eq!(
                candidate.attempted,
                committed > 0,
                "actual original save attempt {name} {}",
                case["Name"]
            );
            assert_eq!(
                candidate.kind,
                if name == "Level" {
                    SelectionSaveKind::DirectRoster
                } else {
                    SelectionSaveKind::CommitCharacterState
                }
            );
            let policy = match name {
                "Starter" | "Mail" => SelectionSaveFailure::ReloadAndKeepSelected,
                "Level" => SelectionSaveFailure::Propagate,
                "AcceptedAppend" => SelectionSaveFailure::RestoreAcceptedAndContinue,
                "AcceptedRetain" | "Perks" => SelectionSaveFailure::AbortIo,
                _ if name.starts_with("Hunt:") => SelectionSaveFailure::StopHuntAndContinue,
                _ => SelectionSaveFailure::KeepSelected,
            };
            assert_eq!(
                candidate.failure, policy,
                "original null/failure boundary {name}"
            );
            if candidate.attempted {
                assert_eq!(phase["MethodInvoked"], true);
                writes += 1;
                let label = if name.starts_with("Hunt:") {
                    "Hunt"
                } else {
                    name
                };
                reached.insert(label.to_owned());
                if !matches!(name, "Level" | "Mail") {
                    expected_commits.push(match label {
                        "AcceptedAppend" | "AcceptedRetain" => "Accepted",
                        other => other,
                    });
                }
            } else {
                assert_eq!(
                    candidate.next, before,
                    "original skipped stage preserves exact row {name}"
                );
            }
            assert_eq!(
                phase["GlobalsBefore"], phase["GlobalsAfter"],
                "these character operations preserve account authority {name}"
            );
        }
        assert_eq!(
            whole.commits, expected_commits,
            "original actual save order {}",
            case["Name"]
        );
        let position = |name: &str| phases.iter().position(|p| p["Name"] == name).unwrap();
        assert!(position("Perks") < position("Avatar"));
        assert!(position("Avatar") < position("DailyFatigue"));
        assert!(position("DailyFatigue") < position("LegacyFragments"));
        assert!(position("SharedQuests") < position("AdventureLogin"));
        assert!(position("AdventureLogin") < position("Mail"));
        equal(
            &row(&case["SelectAckRow"]),
            &row(&phases[position("Perks")]["After"]),
            "C4 select ACK precedes avatar/daily writes",
        );
        equal(
            &row(&case["SelectBurstRow"]),
            &row(&phases[position("DailyFatigue")]["After"]),
            "select burst row",
        );
        equal(
            &row(&case["TownAreaRow"]),
            &row(&phases[position("SharedQuests")]["After"]),
            "town area packets follow character migrations",
        );
    }
    for required in [
        "Starter",
        "Level",
        "Growth",
        "Guide",
        "AcceptedAppend",
        "AcceptedRetain",
        "Hunt",
        "Avatar",
        "DailyFatigue",
        "DenseOre",
        "Medals",
        "SharedQuests",
        "Mail",
    ] {
        assert!(
            reached.contains(required),
            "must prove a real source save for {required}"
        );
    }
    assert!(writes > 25);
    println!(
        "NATIVE_SELECTION_MUTATIONS_STAGES_CSHARP_PASS cases={} actual-saves={} stages={} ack=before-avatar,daily town=after-migrations policies=recorded fault-injection=separate",
        cases.len(),
        writes,
        reached.len()
    );
}
#[test]
#[ignore = "actual full C4 dispatch with raw migration fixtures and live switch packets; GitHub Actions only"]
fn actual_csharp_selection_mutations_full_c4_rows_and_switch_packets() {
    let source = source();
    let cases = source["Game"]["SelectionMutations"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 16);
    let mut frames_count = 0;
    let mut early_count = 0;
    for case in cases {
        assert!(
            case["Error"].is_null(),
            "actual C4 must complete {}",
            case["Name"]
        );
        assert_eq!(case["FaultInjected"], false);
        assert_eq!(case["Runtime"]["Phase"], "Town");
        assert_eq!(case["EntryQuestSyncPending"], true);
        let now = case["BeforeMillis"].as_i64().unwrap() / 1000;
        let snapshot = snapshot(case, &case["Globals"], &case["Characters"]);
        let input = row(&case["Input"]);
        let expected = row(&case["Final"]);
        let before_mail = prepare_character(&snapshot, &input, now).unwrap().character;
        let final_plan =
            plan_stage(&snapshot, &before_mail, SelectionStage::MailMarker, now).unwrap();
        equal(&final_plan.next, &expected, case["Name"].as_str().unwrap());
        let frames = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
            .collect::<Vec<_>>();
        assert!(frames.iter().all(|f| f.len() >= 16));
        assert!(frames.len() > 50);
        let is =
            |f: &[u8], class: u8, op: u16| f[0] == class && u16::from_le_bytes([f[1], f[2]]) == op;
        assert_eq!(
            frames.iter().filter(|f| is(f, 1, 4)).count(),
            1,
            "actual C4 ACK {}",
            case["Name"]
        );
        let switch = frames.iter().filter(|f| is(f, 0, 1361)).collect::<Vec<_>>();
        assert_eq!(switch.len(), 1);
        let premium = PremiumView::read(&snapshot.globals, &input.account_id).unwrap();
        let view = active_switch(&expected, now, premium.active(22, now)).unwrap();
        assert_eq!(
            inventory_body(&view).unwrap(),
            switch[0][16..],
            "actual final N1361 {}",
            case["Name"]
        );
        let anchor = frames.iter().position(|f| is(f, 0, 1437)).unwrap();
        let detail = frames
            .iter()
            .enumerate()
            .skip(anchor + 1)
            .find(|(_, f)| is(f, 0, 2))
            .unwrap()
            .0;
        let skills = frames
            .iter()
            .enumerate()
            .skip(anchor + 1)
            .find(|(_, f)| is(f, 0, 19))
            .unwrap()
            .0;
        let early = wears_learned_light_sword(&expected, now).unwrap();
        assert_eq!(
            skills < detail,
            early,
            "source learned-light-saber N19 boundary {}",
            case["Name"]
        );
        early_count += usize::from(early);
        frames_count += frames.len();
    }
    assert!(early_count > 0 && early_count < 16);
    println!(
        "NATIVE_SELECTION_MUTATIONS_C4_CSHARP_PASS cases={} full-source-frames={} early-skills={} final-row=source switch=source families=independent",
        cases.len(),
        frames_count,
        early_count
    );
}
