// Actual continuation from the completely verified same-run natural story.
// No new login path, activity, synthetic eligibility or object interactions.
include!("natural_3145_hand_in.rs");

fn next_entry_fixture(source: &Value) {
    assert!(source["MeetingCaseCount"] == 4 && source["SceneCaseCount"] == 6);
    assert!(source["ArchivePreserved"] == true);
    let meeting = &source["MeetingHandIn"];
    assert!(
        meeting["HandIn"] == 1
            && meeting["Duplicate"] == 1
            && meeting["Reselect"] == 1
            && meeting["Archive"] == 1
            && meeting["NextAvailable"] == true
    );
    let scene = &source["SceneEntry"];
    assert!(
        scene["Accepted"] == 1
            && scene["Entered"] == 1
            && scene["Loaded"] == 1
            && scene["DoorRejected"] == 1
            && scene["FirstStepPending"] == true
            && scene["ParentPending"] == true
    );
    let labels = [
        ("meeting-handin-4873", 34, false),
        ("meeting-handin-repeat", 34, true),
        ("meeting-handin-reselect-list", 7, false),
        ("meeting-handin-reselect-role", 4, false),
        ("next-scene-accept", 31, false),
        ("next-scene-gate", 36, false),
        ("next-scene-select-open", 15, false),
        ("next-scene-entry", 16, false),
        ("next-scene-load", 37, true),
        ("next-scene-door-rejected", 45, true),
    ];
    let cases = source["NextEntryCases"].as_array().unwrap();
    let facts = source["NextEntryFacts"].as_array().unwrap();
    assert_eq!(cases.len(), labels.len());
    assert_eq!(facts.len(), labels.len());
    for ((step, observation), (label, opcode, zero)) in cases.iter().zip(facts).zip(labels) {
        assert!(step["Name"] == label && observation["Name"] == label);
        assert!(step["Opcode"] == opcode && step["Zero"] == zero);
        assert!(observation["Before"]["Selected"] == (label != "meeting-handin-reselect-role"));
        assert!(observation["After"]["Selected"] == (label != "meeting-handin-reselect-list"));
        let runtime = &observation["SceneAfter"]["Runtime"];
        let phase = match label {
            "meeting-handin-reselect-list" => None,
            "next-scene-entry" => Some("DungeonSelect"),
            "next-scene-load" | "next-scene-door-rejected" => Some("Dungeon"),
            _ => Some("Town"),
        };
        if label == "next-scene-select-open" {
            // The original selected-map prompt is checked by its actual ACK and notice.
            assert!(runtime.is_object());
        } else if let Some(phase) = phase {
            assert!(runtime["Phase"] == phase);
        } else {
            assert!(runtime.is_null());
        }
        assert!(observation["SceneBefore"]["NextStepAccepted"] == false);
        assert!(observation["SceneAfter"]["NextStepAccepted"] == false);
        assert!(observation["SceneBefore"]["NextStepActive"] == false);
        assert!(observation["SceneAfter"]["NextStepActive"] == false);
    }
}

fn next_scene_facts(row: &CharacterRecord, fact: &Value, now: i64) {
    use dof100_native_host::{
        quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
        quests::NativeQuestCatalog,
    };
    let catalog = NativeQuestCatalog::pinned().unwrap();
    let active = catalog.effective_accepted(row, false).unwrap();
    let completed = catalog.effective_completed(row).unwrap();
    let state = row.state().unwrap();
    let raw = state["accepted_quests"].as_array().unwrap();
    let view = NativeQuestProgressView::new(
        row,
        catalog,
        NativeQuestProgressCatalog::pinned().unwrap(),
        now,
    )
    .unwrap();
    assert!(fact["NextStepAccepted"] == raw.iter().any(|value| value.as_u64() == Some(3054)));
    assert!(fact["NextStepActive"] == active.contains(&3054));
    for (quest, field) in [(3146, "ParentRemaining"), (3157, "FirstStepRemaining")] {
        if active.contains(&quest) {
            assert_eq!(
                u64::from(view.remaining(quest).unwrap()),
                fact[field].as_u64().unwrap()
            );
        } else {
            assert!(fact[field].is_null());
        }
    }
    let first_pending =
        active.contains(&3146) && active.contains(&3157) && !completed.contains(&3157);
    assert!(fact["FirstStepPending"] == first_pending);
    assert!(fact["ParentPending"] == (active.contains(&3146) && !completed.contains(&3157)));
    assert!(!completed.contains(&3146) && !completed.contains(&3157) && !completed.contains(&3054));
}

fn actual_next_entry(client: &mut Client, sql: &mut Conn, clock: &SystemHostClock, source: &Value) {
    next_entry_fixture(source);
    let cases = source["NextEntryCases"].as_array().unwrap();
    let facts = source["NextEntryFacts"].as_array().unwrap();
    let initial = story_role(&snapshot(sql));
    let own_id = initial.id;
    let own_account = initial.account_id.clone();
    let state = initial.state().unwrap();
    let native_archive = HandInArchive::from_state(&state);
    let source_archive = HandInArchive::from_source(&facts[0]["Before"]);
    let native_worn = hand_in_worn(&state);
    let source_worn = facts[0]["Before"]["WornDurability"].clone();
    assert!(
        state["accepted_quests"] == json!([4873])
            && state["completed_quests"] == json!([3145])
            && state["npc_quest_ready"] == json!({"4873":true})
    );
    let mut checked = 0;
    for (step, observation) in cases.iter().zip(facts) {
        let name = step["Name"].as_str().unwrap();
        println!("NATURAL_3146_ENTRY_CASE {name}");
        let before = snapshot(sql);
        let prior = story_role(&before);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let before_view = progress(&before, now);
        assert!(prior.id == own_id && prior.account_id == own_account);
        println!("NATURAL_3146_ENTRY_CHECK {name} before");
        story_projection(&before_view, &step["Before"], true);
        hand_in_facts(
            &prior,
            &observation["Before"],
            &native_archive,
            &source_archive,
            &native_worn,
            &source_worn,
            now,
        );
        next_scene_facts(&prior, &observation["SceneBefore"], now);

        // Only the fixed, actual current-source steps above may reach this
        // existing isolated fixture. No handcrafted requests or added actors.
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let frames = client.exchange(opcode, &decode(&step["Body"]));
        let expected = step["Signals"].as_array().unwrap();
        let mut actual = Vec::new();
        for frame in &frames {
            // The one original pending-scene business notice distinguishes
            // a real storyline door denial from a generic topology failure.
            if name == "next-scene-door-rejected"
                && frame.len() > 16
                && frame[0] == 0
                && op(frame) == 488
            {
                actual.push(json!({"Class":0,"Opcode":488,"Success":Value::Null}));
            } else {
                actual.extend(hand_in_signals(std::slice::from_ref(frame)));
            }
        }
        if name == "next-scene-door-rejected" {
            assert_eq!(
                expected
                    .iter()
                    .filter(|signal| signal["Class"] == 0 && signal["Opcode"] == 488)
                    .count(),
                1
            );
            assert_eq!(
                actual
                    .iter()
                    .filter(|signal| signal["Class"] == 0 && signal["Opcode"] == 488)
                    .count(),
                1
            );
        }
        if expected != &actual {
            println!(
                "NATURAL_3146_ENTRY_SIGNALS source={} native={}",
                hand_in_signal_labels(expected),
                hand_in_signal_labels(&actual)
            );
        }
        println!("NATURAL_3146_ENTRY_CHECK {name} signals");
        assert!(
            expected == &actual,
            "exact actual original continuation signals"
        );
        verify_map(&frames, step);
        println!("NATURAL_3146_ENTRY_CHECK {name} after");
        let after = snapshot(sql);
        let role = story_role(&after);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let after_view = progress(&after, now);
        assert!(role.id == own_id && role.account_id == own_account);
        story_projection(&after_view, &step["After"], true);
        hand_in_facts(
            &role,
            &observation["After"],
            &native_archive,
            &source_archive,
            &native_worn,
            &source_worn,
            now,
        );
        next_scene_facts(&role, &observation["SceneAfter"], now);

        println!("NATURAL_3146_ENTRY_CHECK {name} conservation");
        assert!(hand_in_delta(&before_view, &after_view).is_empty());
        assert!(hand_in_delta(&step["Before"], &step["After"]).is_empty());
        assert!(before_view["Inventory"] == after_view["Inventory"]);
        assert!(step["Before"]["Inventory"] == step["After"]["Inventory"]);
        for key in ["Cera", "Equipment"] {
            assert!(
                before_view[key] == after_view[key] && step["Before"][key] == step["After"][key]
            );
        }
        let delta = |old: &Value, new: &Value, key: &str| {
            new[key].as_i64().unwrap() - old[key].as_i64().unwrap()
        };
        for key in ["Exp", "Gold", "Fatigue"] {
            assert_eq!(
                delta(&before_view, &after_view, key),
                delta(&step["Before"], &step["After"], key)
            );
        }
        let xp = delta(&step["Before"], &step["After"], "Exp");
        let gold = delta(&step["Before"], &step["After"], "Gold");
        let fatigue = delta(&step["Before"], &step["After"], "Fatigue");
        let current_state = role.state().unwrap();
        let scene = &observation["SceneAfter"];
        match name {
            "meeting-handin-4873" => {
                assert!(xp > 0 && fatigue == 0);
                assert!(
                    current_state["accepted_quests"] == json!([])
                        && current_state["completed_quests"] == json!([3145, 4873])
                        && current_state["wisdom_map_ready"] == json!({})
                        && current_state["npc_quest_ready"] == json!({})
                );
                let ack = frames
                    .iter()
                    .find(|frame| frame[0] == 1 && op(frame) == opcode && frame.get(16) == Some(&1))
                    .expect("actual original award ACK");
                assert!(ack.len() >= 24);
                assert_eq!(u16::from_le_bytes(ack[17..19].try_into().unwrap()), 4873);
                assert_eq!(
                    u64::from(u32::from_le_bytes(ack[20..24].try_into().unwrap())),
                    xp as u64
                );
                assert!(scene["ParentAvailable"] == true);
            }
            "meeting-handin-reselect-role" => {
                assert!(xp == 0 && gold == 0 && fatigue == 0);
                assert!(
                    current_state["accepted_quests"] == json!([])
                        && current_state["completed_quests"] == json!([3145, 4873])
                        && current_state["wisdom_map_ready"] == json!({})
                        && current_state["npc_quest_ready"] == json!({})
                );
                assert!(scene["ParentAvailable"] == true);
            }
            "next-scene-accept" => {
                assert!(xp == 0 && gold == 0 && fatigue == 0);
                assert!(observation["SceneBefore"]["ParentAvailable"] == true);
                assert!(
                    scene["ParentAvailable"] == false
                        && scene["FirstStepPending"] == true
                        && scene["ParentPending"] == true
                );
                assert!(frames.iter().any(|frame| frame[0] == 1
                    && op(frame) == opcode
                    && frame.get(16) == Some(&1)));
            }
            "next-scene-gate" => {
                assert!(xp == 0 && gold == 0 && fatigue == 0);
                println!("NATURAL_3146_ENTRY_CHECK {name} location");
                hand_in_location(&frames, &observation["After"], own_id, expected);
            }
            "next-scene-entry" => {
                assert!(xp == 0 && gold == 0 && fatigue == -1);
                assert!(scene["FirstStepPending"] == true && scene["ParentPending"] == true);
                assert!(scene["Runtime"]["Quest"] == 3146);
                assert!(frames.iter().any(|frame| frame[0] == 1
                    && op(frame) == opcode
                    && frame.get(16) == Some(&1)));
            }
            "next-scene-load" | "next-scene-door-rejected" => {
                assert!(xp == 0 && gold == 0 && fatigue == 0);
                assert!(scene["FirstStepPending"] == true && scene["ParentPending"] == true);
                let runtime = &scene["Runtime"];
                assert!(
                    runtime["Loaded"] == true
                        && runtime["Quest"] == 3146
                        && runtime["NoPendingObject"] == true
                        && runtime["Kills"] == 0
                        && runtime["DestroyedCount"] == 0
                        && runtime["GroundCount"] == 0
                        && runtime["SettlementStarted"] == false
                        && runtime["SettlementPublished"] == false
                );
                if name == "next-scene-door-rejected" {
                    assert!(
                        scene["Runtime"]["MapId"] == observation["SceneBefore"]["Runtime"]["MapId"]
                    );
                }
            }
            _ => assert!(xp == 0 && gold == 0 && fatigue == 0),
        }
        if matches!(name, "meeting-handin-4873" | "next-scene-entry") {
            for key in ["Accounts", "Globals", "Documents"] {
                assert!(before[key] == after[key], "no unrelated physical mutation");
            }
            assert_eq!(delta(&before, &after, "Revision"), 1);
        }
        println!("NATURAL_3146_ENTRY_CHECK {name} revision");
        assert_eq!(
            delta(&before, &after, "Revision"),
            step["AfterRevision"].as_i64().unwrap() - step["BeforeRevision"].as_i64().unwrap()
        );
        if step["Zero"] == true {
            println!("NATURAL_3146_ENTRY_CHECK {name} zero");
            assert!(
                before == after,
                "actual original duplicate or pending-door zero write"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 10);
    let last = story_role(&snapshot(sql));
    let state = last.state().unwrap();
    assert!(last.id == own_id && last.account_id == own_account);
    assert!(state["completed_quests"] == json!([3145, 4873]));
    assert!(state["accepted_quests"] == facts[9]["After"]["Accepted"]);
    native_archive.check_native(&state);
    println!(
        "NATIVE_NATURAL_3146_ENTRY_PASS cases=10 handin=1 duplicate=1 reselect=1 accepted=1 entered=1 loaded=1 door-rejected=1 first-step-pending=1 parent-pending=1"
    );
}

fn actual_story_hand_in_and_entry(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_story_and_hand_in(client, sql, clock, source);
    actual_next_entry(client, sql, clock, source);
}

#[test]
#[ignore = "actual fixed source and own natural ordinary continuation only"]
fn actual_source_natural_3146_pending_entry() {
    run_precondition_with(false, Some(actual_story_hand_in_and_entry));
}
