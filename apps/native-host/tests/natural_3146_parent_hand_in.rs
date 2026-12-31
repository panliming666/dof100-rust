// Same genuine current 3146 visit: ordinary settlement, own free card,
// source parent hand-in and only then ordinary available 3147 acceptance.
// No next entry, fake task state or account/asset setup.
include!("natural_3146_map_step.rs");

fn parent_signals(frames: &[Vec<u8>]) -> Vec<Value> {
    frames
        .iter()
        .filter(|f| {
            f.len() > 16
                && (f[0] == 0
                    && (HAND_IN_NOTIFICATIONS.contains(&op(f)) || matches!(op(f), 14 | 53))
                    || f[0] == 1 && HAND_IN_REPLIES.contains(&op(f)))
        })
        .map(|f| json!({"Class":f[0],"Opcode":op(f),"Success":(f[0]==1).then_some(f[16])}))
        .collect()
}

fn actual_3146_parent_after_map_step(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_3146_map_step_after_toby(client, sql, clock, source);
    let summary = &source["Parent"];
    assert!(
        summary["Settled"] == 1
            && summary["CardReturned"] == 1
            && summary["ParentHandIn"] == 1
            && summary["DuplicatesZero"] == 3
            && summary["Reselect"] == 1
            && summary["NextAccepted"] == 1
            && summary["ReachedNextLevel"] == true
            && summary["NoNextEntry"] == true
    );
    let items = summary["QuestItems"].as_array().unwrap();
    let mut expected_items = std::collections::BTreeMap::new();
    for row in items {
        let item = row["Item"].as_u64().unwrap();
        let count = row["Count"].as_u64().unwrap();
        assert!(item > 0 && count > 0 && expected_items.insert(item, count).is_none());
    }
    let cases = source["ParentCases"].as_array().unwrap();
    let expected = [
        ("toby-parent-settle", 46, false),
        ("toby-parent-settle-repeat", 46, true),
        ("toby-parent-return-card", 42, false),
        ("toby-parent-handin-3146", 34, false),
        ("toby-parent-handin-repeat", 34, true),
        ("toby-parent-reselect-list", 7, false),
        ("toby-parent-reselect-role", 4, false),
        ("toby-parent-accept-3147", 31, false),
        ("toby-parent-accept-repeat", 31, true),
    ];
    assert_eq!(cases.len(), expected.len());
    let original = story_role(&snapshot(sql));
    let owner = original.account_id.clone();
    let id = original.id;
    let original_state = original.state().unwrap();
    let old_entry = original_state["story_clear_entry"].as_i64().unwrap();
    let old_receipts = original_state["dungeon_reward_receipts"].clone();
    assert!(old_entry > 0 && old_receipts[format!("card:{old_entry}")] == true);
    let no_pending = |state: &Value, key: &str| {
        state
            .get(key)
            .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|v| v.is_empty()))
    };
    assert!(
        no_pending(&original_state, "pending_story_cards")
            && no_pending(&original_state, "pending_story_card_mail")
    );
    let mut card = None;
    let mut retained_receipts = None;
    let mut duplicates = 0;
    for (step, (label, opcode, zero)) in cases.iter().zip(expected) {
        assert!(step["Name"] == label && step["Opcode"] == opcode && step["Zero"] == zero);
        let before = snapshot(sql);
        let prior = story_role(&before);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        let before_view = progress(&before, now);
        assert!(prior.id == id && prior.account_id == owner);
        story_projection(&before_view, &step["Before"], true);
        let old = prior.state().unwrap();
        let frames = client.exchange(opcode, &decode(&step["Body"]));
        assert!(
            step["Signals"] == json!(parent_signals(&frames)),
            "exact source parent response signals"
        );
        verify_map(&frames, step);
        let after = snapshot(sql);
        let row = story_role(&after);
        let view = progress(&after, (clock.unix_millis().unwrap() / 1000) as i64);
        let state = row.state().unwrap();
        assert!(row.id == id && row.account_id == owner);
        story_projection(&view, &step["After"], true);
        assert!(before_view["Fatigue"] == view["Fatigue"] && before_view["Cera"] == view["Cera"]);
        assert!(
            before["Accounts"] == after["Accounts"] && before["Documents"] == after["Documents"]
        );
        let delta = |key: &str| view[key].as_i64().unwrap() - before_view[key].as_i64().unwrap();
        let revision = after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap();
        if label == "toby-parent-settle" {
            let entry = state["story_clear_entry"].as_i64().unwrap();
            assert!(entry > old_entry && state["dungeon_reward_receipts"] == old_receipts);
            let key = format!("card:{entry}");
            let reservations = state["pending_story_cards"].as_object().unwrap();
            assert_eq!(reservations.len(), 1);
            let reservation = reservations.get(&key).unwrap();
            let item = reservation["item"].as_u64().unwrap();
            let gold = reservation["gold"].as_u64().unwrap();
            let catalog = dof100_native_host::ordinary3_settlement::metadata().unwrap();
            let pool = catalog["CardPools"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["Level"].as_u64() == Some(u64::from(prior.level)))
                .unwrap();
            assert!(
                pool["Items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v.as_u64() == Some(item))
            );
            let level = u64::from(prior.level.max(1));
            assert!((level * 170..=level * 230).contains(&gold));
            assert!(story_assets(&prior) == story_assets(&row) && delta("Gold") == 0);
            assert_eq!(delta("Exp"), summary["ClearExp"].as_i64().unwrap());
            assert!(revision > 0 && state["accepted_quests"] == json!([3146]));
            assert!(state["completed_quests"] == json!([3145, 4873, 3157, 3054]));
            card = Some((entry, key, item, gold));
        } else if label == "toby-parent-return-card" {
            let (entry, key, item, gold) = card.as_ref().expect("actual own reserved card");
            let mut wanted = story_assets(&prior);
            *wanted.entry(*item).or_default() += 1;
            let mut receipts = old_receipts.clone();
            receipts[key.as_str()] = json!(true);
            assert!(story_assets(&row) == wanted && state["story_clear_entry"] == *entry);
            assert!(
                state["dungeon_reward_receipts"] == receipts
                    && no_pending(&state, "pending_story_cards")
                    && no_pending(&state, "pending_story_card_mail")
            );
            assert_eq!(delta("Gold"), i64::try_from(*gold).unwrap());
            assert_eq!(delta("Exp"), 0);
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 42 && f[16] == 1)
            );
            assert!(
                step["Runtime"]["Phase"] == "Town"
                    && step["Runtime"]["Town"] == 38
                    && step["Runtime"]["Area"] == 2
            );
            retained_receipts = Some(receipts);
        } else if label == "toby-parent-handin-3146" {
            let mut wanted = story_assets(&prior);
            for (&item, &amount) in &expected_items {
                *wanted.entry(item).or_default() += amount;
            }
            assert!(story_assets(&row) == wanted && state["accepted_quests"] == json!([]));
            assert!(state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146]));
            assert_eq!(delta("Exp"), summary["QuestExp"].as_i64().unwrap());
            assert_eq!(delta("Gold"), summary["QuestGold"].as_i64().unwrap());
            assert!(revision == 1 && before["Globals"] == after["Globals"]);
            let ack = frames
                .iter()
                .find(|f| f.len() >= 24 && f[0] == 1 && op(f) == 34 && f[16] == 1)
                .unwrap();
            assert_eq!(u16::from_le_bytes(ack[17..19].try_into().unwrap()), 3146);
            assert_eq!(
                u32::from_le_bytes(ack[20..24].try_into().unwrap()),
                u32::try_from(summary["QuestExp"].as_u64().unwrap()).unwrap()
            );
            assert!(row.level >= 5);
        } else {
            assert!(
                story_assets(&row) == story_assets(&prior)
                    && delta("Exp") == 0
                    && delta("Gold") == 0
            );
            if label == "toby-parent-accept-3147" {
                assert!(state["accepted_quests"] == json!([3147]));
                assert!(state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146]));
                assert!(revision == 1 && before["Globals"] == after["Globals"]);
                assert!(
                    frames
                        .iter()
                        .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 31 && f[16] == 1)
                );
            }
        }
        if zero {
            assert!(before == after);
            duplicates += 1;
        }
        if let Some(receipts) = retained_receipts.as_ref() {
            let (entry, _, _, _) = card.as_ref().unwrap();
            assert!(
                state["story_clear_entry"] == *entry
                    && state["dungeon_reward_receipts"] == *receipts
                    && no_pending(&state, "pending_story_cards")
                    && no_pending(&state, "pending_story_card_mail")
            );
        }
        if label == "toby-parent-reselect-role" {
            assert!(row.level >= 5 && state["accepted_quests"] == json!([]));
            assert!(state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146]));
            assert!(
                frames
                    .iter()
                    .any(|f| f.len() > 16 && f[0] == 1 && op(f) == 4 && f[16] == 1)
            );
        }
        let _ = old; // no incoming synthetic prior or arbitrary state setter
    }
    let final_role = story_role(&snapshot(sql));
    let state = final_role.state().unwrap();
    assert!(final_role.id == id && final_role.account_id == owner && duplicates == 3);
    assert!(
        state["accepted_quests"] == json!([3147])
            && state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146])
    );
    println!(
        "NATIVE_NATURAL_3146_PARENT_PASS settled=1 card=1 handin=1 duplicates_zero=3 reselect=1 next_accepted=1 no_next_entry=true"
    );
}

#[test]
#[ignore = "actual fixed source and native genuine same-visit ordinary parent completion only"]
fn actual_source_natural_3146_parent_hand_in() {
    run_precondition_with_pin(
        false,
        Some(actual_3146_parent_after_map_step),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
