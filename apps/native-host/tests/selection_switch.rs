use dof100_native_host::{
    selection_switch::{commit_projection, prepare_character},
    store::{CharacterRecord, NativeAccountSnapshot},
};
use serde_json::Value;
fn snapshot(case: &Value) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: 0,
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        globals: case["Globals"].clone(),
        characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
    }
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn equal(actual: &CharacterRecord, expected: &CharacterRecord, name: &str) {
    assert_eq!(actual.id, expected.id, "source id {name}");
    assert_eq!(
        actual.account_id, expected.account_id,
        "source owner {name}"
    );
    assert_eq!(actual.level, expected.level, "source level {name}");
    assert_eq!(actual.job, expected.job, "source job {name}");
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "source physical state {name}"
    );
}
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source fixture");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["Game"]["SelectionSwitch"]["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    source
}

#[test]
#[ignore = "actual pinned C# selection mutators and physical character stages; GitHub Actions only"]
fn actual_csharp_selection_switch_mutator_order_and_physical_stages() {
    let source = source();
    let cases = source["Game"]["SelectionSwitch"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 16);
    let mut writes = 0;
    let mut sql_writes = 0;
    for case in cases {
        let snapshot = snapshot(case);
        let stages = &case["Stages"];
        let revisions = &case["Revisions"];
        let initial = row(&stages["Initial"]);
        let now = case["Now"].as_i64().unwrap();
        for (before, after) in [
            ("Initial", "Starter"),
            ("Starter", "Level"),
            ("Growth", "Guide"),
            ("Accepted", "Hunt"),
            ("Hunt", "Perks"),
            ("DailyFatigue", "DenseOre"),
            ("Medals", "SharedQuests"),
        ] {
            assert_eq!(
                row(&stages[before]).state().unwrap(),
                row(&stages[after]).state().unwrap(),
                "this family must not bypass an unimplemented source migration {} {before}->{after}",
                case["Name"]
            );
        }
        assert_eq!(case["StarterGranted"], false);
        assert_eq!(case["LevelReconcile"], false);
        let plan = prepare_character(&snapshot, &initial, now).unwrap();
        equal(
            &plan.character,
            &row(&stages["SharedQuests"]),
            case["Name"].as_str().unwrap(),
        );
        let mut expected = Vec::new();
        for (before, after, name) in [
            ("Level", "Growth", "Growth"),
            ("Guide", "Accepted", "Accepted"),
            ("Perks", "Avatar", "Avatar"),
            ("Avatar", "DailyFatigue", "DailyFatigue"),
            ("DenseOre", "Medals", "Medals"),
        ] {
            if row(&stages[before]).state().unwrap() != row(&stages[after]).state().unwrap() {
                expected.push(name);
                assert!(
                    revisions[after].as_i64().unwrap() > revisions[before].as_i64().unwrap(),
                    "actual source SQL write {before}->{after} {}",
                    case["Name"]
                );
                sql_writes += 1;
            } else {
                assert_eq!(
                    revisions[after], revisions[before],
                    "unchanged source phase has no hidden SQL commit {before}->{after} {}",
                    case["Name"]
                );
            }
        }
        assert_eq!(
            plan.commits, expected,
            "source actual CommitCharacterState steps {}",
            case["Name"]
        );
        writes += plan.commits.len();
        assert_eq!(
            plan.reset,
            row(&stages["Avatar"]).state().unwrap()
                != row(&stages["DailyFatigue"]).state().unwrap()
        );
        let before_mail = row(&stages["SharedQuests"]);
        let mut next = before_mail.clone();
        let mut state = next.state().unwrap();
        state["level100_highest_mail_sent"] = Value::Bool(true);
        next.state_json = state.to_string();
        let final_row = commit_projection(&snapshot, &before_mail, &next, now).unwrap();
        equal(
            &final_row,
            &row(&stages["Mail"]),
            "source mail CommitCharacterState",
        );
        assert_eq!(
            case["Globals"], case["AfterGlobals"],
            "source character migration keeps fixed-material pool and account state unchanged"
        );
    }
    assert!(writes > 0);
    assert!(
        sql_writes > 0,
        "source fixtures must prove an actual CommitCharacterState migration"
    );
    println!(
        "NATIVE_SELECTION_SWITCH_CSHARP_PASS cases={} real-commits={} order=growth,accepted,avatar,daily,medal mail=source fixedpool=physical",
        cases.len(),
        writes
    );
}

#[test]
#[ignore = "actual pinned C# account-material projections and mail commits; GitHub Actions only"]
fn actual_csharp_switch_commit_fixed_pool_presence_and_direct_save_exclusion() {
    let source = source();
    let cases = source["Game"]["SelectionSwitch"]["CommitCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 18);
    let mut preserved = 0;
    let mut rejected = 0;
    for case in cases {
        let snapshot = snapshot(case);
        let before = row(&case["Before"]);
        let next = row(&case["Next"]);
        let expected = row(&case["After"]);
        let now = case["Now"].as_i64().unwrap();
        let result = commit_projection(&snapshot, &before, &next, now);
        if case["Rejected"].as_bool().unwrap() {
            assert!(result.is_err(), "actual source rejection {}", case["Name"]);
            equal(&before, &expected, "source rejected commit is atomic");
            assert_eq!(case["Globals"], case["AfterGlobals"]);
            rejected += 1;
            continue;
        }
        let actual = result.unwrap();
        equal(&actual, &expected, case["Name"].as_str().unwrap());
        assert_eq!(
            actual.state().unwrap()["inventory"],
            next.state().unwrap()["inventory"],
            "temporary account rows never enter physical storage"
        );
        assert_eq!(
            actual.state().unwrap()["proof_unrelated"],
            next.state().unwrap()["proof_unrelated"]
        );
        let direct = row(&case["DirectAfter"]);
        assert_eq!(
            direct.state().unwrap().get("skill_switch_cn"),
            before.state().unwrap().get("skill_switch_cn"),
            "actual SetGold direct SaveRosterRow must not prune missing references"
        );
        assert_eq!(
            case["Globals"], case["AfterGlobals"],
            "source mail marker never debits or rewrites account pool"
        );
        if actual.state().unwrap().get("skill_switch_cn")
            == next.state().unwrap().get("skill_switch_cn")
        {
            preserved += 1;
            assert_eq!(
                actual.state_json, next.state_json,
                "unchanged registrations preserve exact next JSON"
            );
        }
    }
    assert!(preserved >= 5);
    assert_eq!(rejected, 1);
    println!(
        "NATIVE_SWITCH_COMMIT_PROJECTION_CSHARP_PASS cases={} unchanged={} pool=source count1=presence direct-save=no-prune physical=unchanged raw-ordinary=source pet-errors=atomic",
        cases.len(),
        preserved
    );
}

#[test]
#[ignore = "actual pinned C# full light-saber set and early N19 predicate; GitHub Actions only"]
fn actual_csharp_selection_early_skill_packet_predicate_complete_resource() {
    use dof100_native_host::skill_switch_projection::wears_learned_light_sword;
    let source = source();
    let data = &source["Game"]["SelectionSwitch"];
    let base = row(&data["EarlyBase"]);
    let rules = data["EarlyItems"].as_array().unwrap();
    assert_eq!(rules.len(), 811);
    for rule in rules {
        let mut role = base.clone();
        let mut state = role.state().unwrap();
        state["equipment"] = serde_json::json!([[11, rule["Item"]]]);
        role.state_json = state.to_string();
        assert_eq!(
            wears_learned_light_sword(&role, 0).unwrap(),
            rule["Early"].as_bool().unwrap(),
            "actual original light-saber resource {}",
            rule["Item"]
        );
    }
    let cases = data["EarlyCases"].as_array().unwrap();
    assert_eq!(cases.len(), 520);
    for case in cases {
        assert_eq!(
            wears_learned_light_sword(&row(&case["Row"]), 0).unwrap(),
            case["Early"].as_bool().unwrap(),
            "actual early skill job/grow/learned/slot {case}"
        );
    }
    println!(
        "NATIVE_SELECTION_EARLY_SKILL_CSHARP_PASS items={} cases={} resource=actual skills=stored initial=false slots=11,25",
        rules.len(),
        cases.len()
    );
}

#[test]
#[ignore = "actual pinned C# C4 AddExp(0) and direct-save skill grants; GitHub Actions only"]
fn actual_csharp_selection_level_reconciliation_preserves_stale_switch_references() {
    use dof100_native_host::selection_switch::reconcile_level_direct;
    let source = source();
    let cases = source["Game"]["SelectionSwitch"]["LevelCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 18);
    let mut changed = 0;
    for case in cases {
        let before = row(&case["Before"]);
        let expected = row(&case["After"]);
        let actual = reconcile_level_direct(&before).unwrap();
        equal(&actual, &expected, case["Name"].as_str().unwrap());
        assert_eq!(
            actual.state().unwrap().get("skill_switch_cn"),
            before.state().unwrap().get("skill_switch_cn"),
            "direct C4 AddExp must not prune old missing avatar references"
        );
        if case["Changed"].as_bool().unwrap() {
            changed += 1;
        } else {
            assert_eq!(actual, before);
        }
    }
    assert_eq!(changed, 15);
    println!(
        "NATIVE_SELECTION_DIRECT_LEVEL_CSHARP_PASS cases={} changed={} header-vs-state=source grants=source stale-switch=retained",
        cases.len(),
        changed
    );
}

#[test]
#[ignore = "actual pinned C# original missing-equipment migration; GitHub Actions only"]
fn actual_csharp_selection_legacy_starter_write_and_explicit_null_preservation() {
    use dof100_native_host::selection_switch::restore_starter_equipment;
    let source = source();
    let cases = source["Game"]["SelectionSwitch"]["StarterCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 64);
    let mut granted = 0;
    for case in cases {
        let before = row(&case["Before"]);
        let expected = row(&case["After"]);
        let actual =
            restore_starter_equipment(&snapshot(case), &before, case["Now"].as_i64().unwrap())
                .unwrap();
        equal(&actual, &expected, case["Name"].as_str().unwrap());
        assert_eq!(case["Globals"], case["AfterGlobals"]);
        if case["Granted"].as_bool().unwrap() {
            granted += 1;
            assert_eq!(
                actual.state().unwrap()["equipment"]
                    .as_array()
                    .unwrap()
                    .len(),
                6
            );
        } else {
            assert_eq!(
                actual, before,
                "source does not replace or prune an existing null/empty/damaged equipment property"
            );
        }
    }
    assert_eq!(granted, 16);
    println!(
        "NATIVE_SELECTION_LEGACY_STARTER_CSHARP_PASS cases={} grants={} jobs=16 kit=original missing=commit existing-null,empty,damaged=preserved",
        cases.len(),
        granted
    );
}

#[test]
#[ignore = "actual pinned C# NormalizeDenseOre and physical SQL commit boundary; GitHub Actions only"]
fn actual_csharp_selection_dense_ore_migration_and_attempted_commit() {
    use dof100_native_host::selection_switch::normalize_dense_ore;
    let source = source();
    let cases = source["Game"]["SelectionSwitch"]["DenseOreCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 36);
    let mut writes = 0;
    let mut rejected = 0;
    for case in cases {
        let before = row(&case["Before"]);
        let expected = row(&case["After"]);
        let revision_before = case["RevisionBefore"].as_i64().unwrap();
        let revision_after = case["RevisionAfter"].as_i64().unwrap();
        let result = normalize_dense_ore(&snapshot(case), &before, case["Now"].as_i64().unwrap());
        if case["Rejected"].as_bool().unwrap() {
            assert!(
                result.is_err(),
                "actual dense-ore rejection {}",
                case["Name"]
            );
            equal(&before, &expected, "source failed migration is atomic");
            assert_eq!(revision_after, revision_before);
            rejected += 1;
        } else {
            let (actual, attempted) = result.unwrap();
            equal(&actual, &expected, case["Name"].as_str().unwrap());
            assert_eq!(
                attempted,
                revision_after > revision_before,
                "actual SQL world revision proves source CommitCharacterState {}",
                case["Name"]
            );
            if attempted {
                writes += 1;
            } else {
                assert_eq!(actual, before, "early return preserves exact row");
            }
        }
        assert_eq!(case["Globals"], case["AfterGlobals"]);
    }
    assert_eq!(rejected, 2);
    assert!(writes > 15);
    println!(
        "NATIVE_SELECTION_DENSE_ORE_CSHARP_PASS cases={} attempted={} rejected={} capacity=source sum=checked first-slot=source expiry-catch=commit fixedpool=unchanged",
        cases.len(),
        writes,
        rejected
    );
}

#[test]
#[ignore = "actual C# quest 6404 repair, private inventory hooks and physical SQL boundary; GitHub Actions only"]
fn actual_csharp_selection_guide_reward_receipt_and_inventory_repair() {
    use dof100_native_host::selection_switch::repair_guide_reward;
    let source = source();
    let cases = source["Game"]["SelectionSwitch"]["GuideRewardCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 36);
    assert_eq!(dof100_native_host::period_inventory::classify(490014161), 0);
    let mut writes = 0;
    let mut rejected = 0;
    for case in cases {
        let before = row(&case["Before"]);
        let expected = row(&case["After"]);
        let revision_before = case["RevisionBefore"].as_i64().unwrap();
        let revision_after = case["RevisionAfter"].as_i64().unwrap();
        let result = repair_guide_reward(&snapshot(case), &before, case["Now"].as_i64().unwrap());
        if case["Rejected"].as_bool().unwrap() {
            assert!(
                result.is_err(),
                "actual guide reward rejection {}",
                case["Name"]
            );
            equal(&before, &expected, "source rejected reward remains atomic");
            assert_eq!(revision_before, revision_after);
            rejected += 1;
        } else {
            let (actual, attempted) = result.unwrap();
            equal(&actual, &expected, case["Name"].as_str().unwrap());
            assert_eq!(
                attempted,
                revision_after > revision_before,
                "actual SQL reward commit {}",
                case["Name"]
            );
            if attempted {
                writes += 1;
                assert_eq!(
                    actual.state().unwrap()["quest_reward_receipts"]["6404"],
                    true
                );
            } else {
                assert_eq!(
                    actual, before,
                    "already marked, absent completion or full bag retains exact row"
                );
            }
        }
        assert_eq!(case["Globals"], case["AfterGlobals"]);
    }
    assert_eq!(rejected, 6);
    assert!(writes > 20);
    println!(
        "NATIVE_SELECTION_GUIDE_REWARD_CSHARP_PASS cases={} attempted={} rejected={} receipts=source overflow=checked first-stack=source full=retained expiry-catch=receipt-commit",
        cases.len(),
        writes,
        rejected
    );
}

#[test]
#[ignore = "actual C# physical missing/null bag startup and account fixed-pool serialization; GitHub Actions only"]
fn actual_csharp_selection_fixed_pool_commit_physical_bag_shape() {
    let source = source();
    let cases = source["Game"]["SelectionFixedShape"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 8);
    let mut normalized = 0;
    for case in cases {
        let before = row(&case["Before"]);
        let next = row(&case["Next"]);
        let expected = row(&case["After"]);
        let actual = commit_projection(
            &snapshot(case),
            &before,
            &next,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        equal(&actual, &expected, case["Name"].as_str().unwrap());
        let positive = case["FixedCount"].as_i64().unwrap() > 0;
        for (physical, returned) in [
            ("Before", "RuntimeBefore"),
            ("DirectAfter", "DirectReturned"),
            ("After", "CommittedReturned"),
        ] {
            let actual = dof100_native_host::selection_switch::source_selected_runtime(
                &snapshot(case),
                &row(&case[physical]),
            )
            .unwrap();
            let expected = row(&case[returned]);
            equal(&actual, &expected, returned);
            let mut metadata = expected.clone();
            metadata.state_json = actual.state_json.clone();
            assert_eq!(actual, metadata, "exact returned role metadata {returned}");
            if !positive {
                assert_eq!(
                    actual.state_json, expected.state_json,
                    "zero pool keeps the source raw returned JSON {returned}"
                );
            }
            let mut cached = snapshot(case);
            for stored in &mut cached.characters {
                if stored.id == actual.id {
                    *stored = row(&case[physical]);
                }
            }
            let inverse =
                dof100_native_host::selection_switch::source_selected_physical(&cached, &actual)
                    .unwrap();
            assert_eq!(
                inverse,
                row(&case[physical]),
                "runtime inverse keeps exact source physical row {physical}"
            );
        }
        for key in ["After", "DirectAfter", "PeerAfter", "PeerDirectAfter"] {
            let state = row(&case[key]).state().unwrap();
            if positive {
                assert_eq!(
                    state["inventory"],
                    serde_json::json!([]),
                    "original FixedMaterialStorage strips positive pool and leaves an empty physical bag {key}"
                );
            } else {
                assert_eq!(
                    state.get("inventory"),
                    before.state().unwrap().get("inventory"),
                    "original zero-pool serialization retains old missing/null bag {key}"
                );
            }
        }
        assert_eq!(case["Globals"], case["AfterGlobals"]);
        normalized += usize::from(positive);
    }
    assert_eq!(normalized, 4);
    let stable = source["Game"]["SelectionFixedShape"]["StablePeers"]
        .as_array()
        .unwrap();
    assert_eq!(stable.len(), 4);
    for case in stable {
        assert_eq!(case["UpdateTriggerProtected"], true);
        let before = row(&case["Before"]);
        let next = row(&case["Next"]);
        let actual = commit_projection(
            &snapshot(case),
            &before,
            &next,
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        equal(
            &actual,
            &row(&case["After"]),
            case["Name"].as_str().unwrap(),
        );
        for (before, after) in [
            ("PeerBefore", "PeerAfter"),
            ("ForeignBefore", "ForeignAfter"),
        ] {
            let before = row(&case[before]);
            let after = row(&case[after]);
            assert_eq!(
                before, after,
                "source rejects any UPDATE of the canonical unselected/foreign peer"
            );
            assert_eq!(
                before.state_json, after.state_json,
                "source preserves insertion order and original encoder bytes"
            );
            assert_eq!(before.state().unwrap()["inventory"], serde_json::json!([]));
        }
        assert_eq!(case["Globals"], case["AfterGlobals"]);
    }
    println!(
        "NATIVE_SELECTION_FIXED_SHAPE_CSHARP_PASS cases={} positive={} startup=actual commits=source direct-save=source sibling-effect=recorded pool=unchanged",
        cases.len(),
        normalized
    );
}
