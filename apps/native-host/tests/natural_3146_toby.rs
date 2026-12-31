// Source-defined ordinary object action after the genuinely completed
// #225 normal current-visit prefix. The source fixture is not a recording
// of the actual client. No native role, quest, actor or phase is assigned.
include!("natural_3146_entry.rs");

fn actual_toby_after_pending(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_story_hand_in_and_entry(client, sql, clock, source);
    let summary = &source["Toby"];
    assert!(
        summary["ObjectStep"] == 1
            && summary["Duplicate"] == 1
            && summary["NextDoor"] == 1
            && summary["NextLoaded"] == 1
            && summary["SameOwner"] == true
            && summary["QuestOnly"] == true
            && summary["NoParentComplete"] == true
            && summary["SourceSemanticAction"] == true
            && summary["ObjectNotices"] == json!([342, 21, 561])
    );
    let cases = source["TobyCases"]
        .as_array()
        .expect("actual fixed source steps");
    let expected = [
        ("toby-first-object", 39, false),
        ("toby-repeat-object", 39, true),
        ("toby-next-door", 45, true),
        ("toby-next-load", 37, true),
    ];
    assert_eq!(cases.len(), expected.len());
    let prior = story_role(&snapshot(sql));
    let owner = prior.account_id.clone();
    let id = prior.id;
    let initial_state = prior.state().unwrap();
    assert!(initial_state["accepted_quests"] == json!([3146, 3157]));
    assert!(initial_state["completed_quests"] == json!([3145, 4873]));
    let archive = HandInArchive::from_state(&initial_state);
    let mut retained = None;
    for (step, (label, opcode, zero)) in cases.iter().zip(expected) {
        assert!(step["Name"] == label && step["Opcode"] == opcode && step["Zero"] == zero);
        let before = snapshot(sql);
        let old = story_role(&before);
        assert!(old.id == id && old.account_id == owner);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let before_view = progress(&before, now);
        story_projection(&before_view, &step["Before"], true);
        // Use the same-run actual source fixture command, not a constructed
        // native postimage or role progression. The original normal scene
        // preconditions have already been observed and checked above.
        let frames = client.exchange(opcode, &decode(&step["Body"]));
        let signals = hand_in_signals(&frames);
        assert!(
            step["Signals"] == json!(signals),
            "exact source continuation notices"
        );
        verify_map(&frames, step);
        let after = snapshot(sql);
        let row = story_role(&after);
        let after_view = progress(&after, now);
        assert!(row.id == id && row.account_id == owner);
        story_projection(&after_view, &step["After"], true);
        let state = row.state().unwrap();
        archive.check_native(&state);

        let delta =
            |a: &Value, b: &Value, key: &str| b[key].as_i64().unwrap() - a[key].as_i64().unwrap();
        for key in ["Exp", "Gold", "Fatigue"] {
            assert_eq!(delta(&before_view, &after_view, key), 0);
            assert_eq!(delta(&step["Before"], &step["After"], key), 0);
        }
        for key in ["Inventory", "Equipment", "Cera"] {
            assert!(before_view[key] == after_view[key]);
            assert!(step["Before"][key] == step["After"][key]);
        }
        for key in ["Accounts", "Globals", "Documents"] {
            assert!(before[key] == after[key], "no unrelated physical mutation");
        }
        assert_eq!(
            delta(&before, &after, "Revision"),
            step["AfterRevision"].as_i64().unwrap() - step["BeforeRevision"].as_i64().unwrap()
        );
        assert!(state["accepted_quests"] == json!([3146, 3054]));
        assert!(state["completed_quests"] == json!([3145, 4873, 3157]));
        if label == "toby-first-object" {
            assert_eq!(delta(&before, &after, "Revision"), 1);
            let mut expected = old.state().unwrap();
            for key in [
                "npc_quest_ready",
                "epic_hunt_counts",
                "quest_hunt_ready",
                "wisdom_map_ready",
                "quest_clear_counts",
                "quest_last_clear_day",
            ] {
                if let Some(values) = expected.get_mut(key).and_then(Value::as_object_mut) {
                    values.remove("3157");
                }
            }
            expected["accepted_quests"] = json!([3146, 3054]);
            expected["completed_quests"] = json!([3145, 4873, 3157]);
            let mut exact_row = old.clone();
            exact_row.state_json = row.state_json.clone();
            assert!(
                row == exact_row && state == expected,
                "exact source quest-only row"
            );
            let task_notices: Vec<u16> = frames
                .iter()
                .filter(|frame| {
                    frame.len() > 16 && frame[0] == 0 && matches!(op(frame), 342 | 21 | 561)
                })
                .map(|frame| op(frame))
                .collect();
            assert_eq!(task_notices, [342, 21, 561]);
            assert!(!frames.iter().any(|frame| {
                frame.len() > 16 && frame[0] == 0 && matches!(op(frame), 38 | 31 | 14 | 53)
            }));
            retained = Some(after);
        } else {
            assert!(
                before == after && retained.as_ref() == Some(&after),
                "no duplicate or next room write"
            );
        }
        if label == "toby-next-door" {
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 45 && f[16] == 1)
            );
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 0 && op(f) == 29)
            );
        }
        if label == "toby-next-load" {
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 37 && f[16] == 1)
            );
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 0 && op(f) == 30)
            );
        }
    }
    println!(
        "NATIVE_NATURAL_TOBY_PASS actual_normal_visit=1 object_step=1 next_step=1 duplicate_zero=1 next_door=1 next_load=1 source_semantic_action=true no_parent_complete=true"
    );
}

#[test]
#[ignore = "same-run fixed original source semantic action and genuine normal own native scene only"]
fn actual_source_natural_toby_step() {
    run_precondition_with_pin(
        false,
        Some(actual_toby_after_pending),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
