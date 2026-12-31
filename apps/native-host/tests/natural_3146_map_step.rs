// Downstream of the exact genuine normal Toby current-visit fixture.
// All commands come from same-run original source, and the existing native
// gameplay runtime supplies actual normal ownership/entry/actor evidence.
include!("natural_3146_toby.rs");

fn actual_3146_map_step_after_toby(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_toby_after_pending(client, sql, clock, source);
    let summary = &source["MapStep"];
    assert!(
        summary["Rooms"] == 5
            && summary["Enemies"] == 34
            && summary["MapStep"] == 1
            && summary["Clear"] == 1
            && summary["Duplicate"] == 2
            && summary["NoParentComplete"] == true
            && summary["NoSettlementPublish"] == true
    );
    let source_wear = summary["WearChangedByEnemy"].as_array().unwrap();
    let source_global = summary["GlobalKeysChangedByEnemy"].as_array().unwrap();
    assert_eq!(source_wear.len(), 34);
    assert_eq!(source_global.len(), 34);
    let limits = source["WearLimits"].as_array().unwrap();
    let cases = source["MapStepCases"].as_array().unwrap();
    let counts = [6usize, 7, 6, 6, 9];
    let mut expected = Vec::new();
    let mut total = 0;
    for (index, count) in counts.into_iter().enumerate() {
        for _ in 0..count {
            expected.push((format!("toby-combat-kill-{total}"), 39u16, false));
            total += 1;
            if total == 1 || total == 34 {
                expected.push((format!("toby-combat-repeat-{total}"), 39, true));
            }
        }
        if index + 1 < counts.len() {
            expected.push((format!("toby-combat-door-{}", index + 1), 45, true));
            expected.push((format!("toby-combat-load-{}", index + 2), 37, true));
        }
    }
    assert_eq!(cases.len(), 44);
    assert_eq!(cases.len(), expected.len());
    let original = story_role(&snapshot(sql));
    let id = original.id;
    let own = original.account_id.clone();
    let archive = HandInArchive::from_state(&original.state().unwrap());
    let mut kills = 0;
    let mut clears = 0;
    let mut completed = 0;
    let mut repeats = 0;
    let mut first = true;
    let changed_globals = |before: &Value, after: &Value| {
        let before: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
        let after: Value = serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
        let before = before.as_object().unwrap();
        let after = after.as_object().unwrap();
        let keys: std::collections::BTreeSet<_> = before.keys().chain(after.keys()).collect();
        keys.into_iter()
            .filter(|key| before.get(*key) != after.get(*key))
            .cloned()
            .collect::<Vec<_>>()
    };
    for (step, (label, opcode, zero)) in cases.iter().zip(expected) {
        assert!(step["Name"] == label && step["Opcode"] == opcode && step["Zero"] == zero);
        let before = snapshot(sql);
        let old = story_role(&before);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let before_view = progress(&before, now);
        assert!(old.id == id && old.account_id == own);
        story_projection(&before_view, &step["Before"], true);
        let body = decode(&step["Body"]);
        let frames = client.exchange(opcode, &body);
        assert!(
            step["Signals"] == json!(hand_in_signals(&frames)),
            "actual source combat notice order"
        );
        verify_map(&frames, step);
        let after = snapshot(sql);
        let row = story_role(&after);
        let after_view = progress(&after, (clock.unix_millis().unwrap() / 1000) as i64);
        assert!(row.id == id && row.account_id == own);
        story_projection(&after_view, &step["After"], true);
        archive.check_native(&row.state().unwrap());
        for key in ["Gold", "Cera", "Fatigue", "Inventory", "Equipment"] {
            assert!(
                before_view[key] == after_view[key],
                "no claimed ground or extra asset"
            );
            assert!(step["Before"][key] == step["After"][key]);
        }
        for key in ["Accounts", "Documents"] {
            assert!(before[key] == after[key], "no unrelated physical mutation");
        }
        let delta =
            |a: &Value, b: &Value, key: &str| b[key].as_i64().unwrap() - a[key].as_i64().unwrap();
        let state = row.state().unwrap();
        if label.starts_with("toby-combat-kill-") {
            assert!(body.len() >= 4);
            let actor = u32::from_le_bytes(body[..4].try_into().unwrap());
            assert!(frames.iter().any(|f| f.len() >= 18
                && f[0] == 0
                && op(f) == 38
                && u16::from_le_bytes(f[16..18].try_into().unwrap())
                    == u16::try_from(actor).unwrap()));
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 0 && op(f) == 37)
            );
            let native_wear = story_wear(&old, &row, first, limits) > 0;
            let source_wear = source_wear[kills].as_bool().unwrap();
            assert!(
                delta(&before, &after, "Revision") - (if native_wear { 1 } else { 0 })
                    == step["AfterRevision"].as_i64().unwrap()
                        - step["BeforeRevision"].as_i64().unwrap()
                        - (if source_wear { 1 } else { 0 }),
                "exact deterministic commit boundaries excluding independent genuine random wear"
            );
            assert_eq!(
                json!(changed_globals(&before, &after)),
                source_global[kills]
            );
            assert!(delta(&before_view, &after_view, "Exp") > 0);
            first = false;
            kills += 1;
            let notices: Vec<u16> = frames
                .iter()
                .filter(|f| f.len() > 16 && f[0] == 0)
                .map(|f| op(f))
                .collect();
            clears += notices.iter().filter(|&&o| o == 31).count();
            if kills == 34 {
                let done = notices.iter().position(|&o| o == 342).unwrap();
                let available = notices.iter().position(|&o| o == 21).unwrap();
                let active = notices.iter().position(|&o| o == 561).unwrap();
                let clear = notices.iter().position(|&o| o == 31).unwrap();
                assert!(done < available && available < active && active < clear);
                assert!(state["accepted_quests"] == json!([3146]));
                assert!(state["completed_quests"] == json!([3145, 4873, 3157, 3054]));
                let catalog = dof100_native_host::quests::NativeQuestCatalog::pinned().unwrap();
                let progress = dof100_native_host::quest_progress::NativeQuestProgressView::new(
                    &row,
                    catalog,
                    dof100_native_host::quest_progress::NativeQuestProgressCatalog::pinned()
                        .unwrap(),
                    now,
                )
                .unwrap();
                assert_eq!(progress.remaining(3146).unwrap(), 0);
                completed += 1;
            } else {
                assert!(!notices.contains(&31) && !notices.contains(&342));
                assert!(state["accepted_quests"] == json!([3146, 3054]));
                assert!(state["completed_quests"] == json!([3145, 4873, 3157]));
            }
        } else {
            assert!(zero && before == after && step["AfterRevision"] == step["BeforeRevision"]);
            if label.starts_with("toby-combat-repeat-") {
                repeats += 1;
                assert!(
                    !frames
                        .iter()
                        .any(|f| f.len() > 16 && f[0] == 0 && matches!(op(f), 31 | 342))
                );
            } else if label.starts_with("toby-combat-door-") {
                assert!(
                    frames
                        .iter()
                        .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 45 && f[16] == 1)
                );
            } else if label.starts_with("toby-combat-load-") {
                first = true;
                assert!(
                    frames
                        .iter()
                        .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 37 && f[16] == 1)
                );
            }
        }
    }
    let final_row = story_role(&snapshot(sql));
    let final_state = final_row.state().unwrap();
    assert!(kills == 34 && clears == 1 && completed == 1 && repeats == 2);
    assert!(final_row.id == id && final_row.account_id == own);
    assert!(final_state["accepted_quests"] == json!([3146]));
    assert!(final_state["completed_quests"] == json!([3145, 4873, 3157, 3054]));
    println!(
        "NATIVE_NATURAL_3146_MAP_STEP_PASS rooms=5 enemies=34 map_step=1 clear=1 duplicates_zero=2 no_parent_complete=true no_settlement_publish=true"
    );
}

#[test]
#[ignore = "actual fixed source and native same genuine current 3146 visit only"]
fn actual_source_natural_3146_map_step() {
    run_precondition_with_pin(
        false,
        Some(actual_3146_map_step_after_toby),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
