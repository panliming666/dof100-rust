// Genuine same-run continuation of the actual normal 3146 hand-in.
// Only existing ordinary game actions from the actual source fixture are replayed.
include!("natural_3146_parent_hand_in.rs");

fn actual_natural3147_first_after_parent(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_3146_parent_after_map_step(client, sql, clock, source);
    let summary = &source["First3147"];
    assert!(
        summary["Qualified"] == true
            && summary["Selector"] == 1
            && summary["Entered"] == 1
            && summary["Loaded"] == 1
            && summary["NoCombat"] == true
            && summary["NoSettlement"] == true
    );
    let gate = summary["GateMove"].as_u64().unwrap();
    assert!(gate <= 1);
    assert_eq!(
        summary["FatigueAfter"].as_i64().unwrap(),
        summary["FatigueBefore"].as_i64().unwrap() - 1
    );
    let mut expected = Vec::new();
    if gate == 1 {
        expected.push(("toby-next3147-gate", 36, false));
    }
    expected.extend([
        ("toby-next3147-selector", 15, false),
        ("toby-next3147-entry", 16, false),
        ("toby-next3147-load", 37, true),
    ]);
    let cases = source["First3147Cases"].as_array().unwrap();
    assert_eq!(cases.len(), expected.len());
    let initial = story_role(&snapshot(sql));
    let original = initial.state().unwrap();
    assert!(initial.level >= 5 && initial.level < 70 && initial.job == 9);
    assert!(
        original["accepted_quests"] == json!([3147])
            && original["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146])
    );
    let original_receipts = original["dungeon_reward_receipts"].clone();
    assert_eq!(
        original_receipts
            .as_object()
            .unwrap()
            .iter()
            .filter(|(key, v)| key.starts_with("card:") && v.as_bool() == Some(true))
            .count(),
        2
    );
    let initial_fatigue = original["fatigue"].as_i64().unwrap();
    assert!(initial_fatigue > 0);
    let no_pending = |state: &Value, key: &str| {
        state
            .get(key)
            .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|v| v.is_empty()))
    };
    for (step, (label, opcode, zero)) in cases.iter().zip(expected) {
        assert!(step["Name"] == label && step["Opcode"] == opcode && step["Zero"] == zero);
        let before = snapshot(sql);
        let prior = story_role(&before);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let before_view = progress(&before, now);
        assert!(prior.id == initial.id && prior.account_id == initial.account_id);
        story_projection(&before_view, &step["Before"], true);
        let frames = client.exchange(opcode, &decode(&step["Body"]));
        assert_eq!(step["Signals"], json!(hand_in_signals(&frames)));
        verify_map(&frames, step);
        let after = snapshot(sql);
        let row = story_role(&after);
        let after_view = progress(&after, (clock.unix_millis().unwrap() / 1000) as i64);
        story_projection(&after_view, &step["After"], true);
        assert!(
            row.id == initial.id
                && row.account_id == initial.account_id
                && row.level == initial.level
                && row.job == initial.job
        );
        let state = row.state().unwrap();
        assert!(
            state["accepted_quests"] == original["accepted_quests"]
                && state["completed_quests"] == original["completed_quests"]
        );
        assert!(
            state["dungeon_reward_receipts"] == original_receipts
                && state["story_clear_entry"] == original["story_clear_entry"]
        );
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        assert!(
            state["inventory"] == original["inventory"]
                && state["equipment"] == original["equipment"]
        );
        assert!(
            state["npc_quest_ready"] == original["npc_quest_ready"]
                && state["wisdom_map_ready"] == original["wisdom_map_ready"]
        );
        for key in ["Exp", "Gold", "Cera", "Inventory", "Equipment"] {
            assert!(
                before_view[key] == after_view[key] && step["Before"][key] == step["After"][key]
            );
        }
        assert!(
            before["Accounts"] == after["Accounts"]
                && before["Documents"] == after["Documents"]
                && before["Globals"] == after["Globals"]
        );
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            step["AfterRevision"].as_i64().unwrap() - step["BeforeRevision"].as_i64().unwrap()
        );
        if opcode == 16 {
            assert_eq!(
                after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                1
            );
            assert_eq!(
                after_view["Fatigue"].as_i64().unwrap() - before_view["Fatigue"].as_i64().unwrap(),
                -1
            );
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 16 && f[16] == 1)
            );
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 0 && op(f) == 29)
            );
        } else {
            assert_eq!(before_view["Fatigue"], after_view["Fatigue"]);
            if opcode == 36 {
                assert!(
                    frames
                        .iter()
                        .any(|f| f.len() > 16 && f[0] == 0 && op(f) == 23)
                );
            } else {
                assert_eq!(before, after);
                assert!(
                    frames
                        .iter()
                        .any(|f| f.len() > 16 && f[0] == 1 && op(f) == opcode && f[16] == 1)
                );
                if opcode == 37 {
                    assert!(
                        frames
                            .iter()
                            .any(|f| f.len() > 16 && f[0] == 0 && op(f) == 30)
                    );
                }
            }
        }
        assert!(
            !frames
                .iter()
                .any(|f| f.len() > 16 && f[0] == 0 && matches!(op(f), 31 | 34 | 35 | 38))
        );
    }
    let final_role = story_role(&snapshot(sql));
    let final_state = final_role.state().unwrap();
    assert_eq!(
        final_state["fatigue"].as_i64().unwrap(),
        initial_fatigue - 1
    );
    assert_eq!(final_state["dungeon_reward_receipts"], original_receipts);
    println!(
        "NATIVE_NATURAL_3147_FIRST_PASS genuine_parent=1 ordinary_entry=1 first_load=1 fatigue_paid=1 no_combat=true no_settlement=true"
    );
}

#[test]
#[ignore = "actual fixed source and native normal first 3147 visit after genuine 3146 hand-in"]
fn actual_source_natural_3147_first_visit() {
    run_precondition_with_pin(
        false,
        Some(actual_natural3147_first_after_parent),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
