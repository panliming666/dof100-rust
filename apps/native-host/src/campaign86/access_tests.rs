use super::*;

#[test]
fn title_counters_do_not_occupy_inventory_slots() {
    let mut state = json!({"title_actions":{"6532":11}});
    assert!(crate::main_bag_moves::gear_positions_known(&state, &[11]));
    state["other_links"] = json!({"source":11});
    assert!(!crate::main_bag_moves::gear_positions_known(&state, &[11]));
}

fn adventurer(level: u8) -> CharacterRecord {
    fixture(
        level,
        json!({"level":level,"job":2,"grow_type":17,"gold":0,"tutorial_finished":true,
        "accepted_quests":[],"completed_quests":[3779],"inventory":[],"equipment":[]}),
    )
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn abyss_dialogues_require_an_eligible_accepted_character() {
    crate::campaign86::validate_release().unwrap();
    for (id, level) in [(4539u32, 81), (2002, 85)] {
        assert!(accept(&adventurer(level - 1), id).is_none());
        let row = accept(&adventurer(level), id).expect("accept");
        let mut s = snapshot(&row);
        assert!(
            crate::quest_complete::campaign_handin(&s, &row, id)
                .unwrap()
                .is_none()
        );
        let mut room = RoomRuntime {
            phase: "Dungeon".into(),
            accepted_quests: vec![id],
            town: 43,
            area: 0,
            ..Default::default()
        };
        let body = [33, 0, id as u8, (id >> 8) as u8, 0, 0];
        assert!(
            crate::quest_arrival::plan_story_arrival(&s, &row, &room, &body, 1798300000)
                .unwrap()
                .is_none()
        );
        room.phase = "Town".into();
        let met = crate::quest_arrival::plan_story_arrival(&s, &row, &room, &body, 1798300000)
            .unwrap()
            .expect("meeting");
        s.characters[0] = met.clone();
        let completed = crate::quest_complete::campaign_handin(&s, &met, id)
            .unwrap()
            .expect("finish");
        assert!(
            quests::ids(&completed.state().unwrap(), "completed_quests")
                .unwrap()
                .contains(&id)
        );
    }
}

#[test]
#[ignore = "requires private AradForge story86 index and Anton enabled"]
fn anton_qualification_cost_and_reward_are_atomic() {
    let id = 12829;
    if !crate::campaign86::anton_enabled() {
        assert!(accept(&adventurer(86), id).is_none());
        return;
    }
    let mut missing = adventurer(86);
    let mut state = missing.state().unwrap();
    state["completed_quests"] = json!([]);
    missing.state_json = state.to_string();
    assert!(accept(&missing, id).is_none());
    let row = accept(&adventurer(86), id).expect("accept");
    let key = &row.account_id;
    let mut s = snapshot(&row);
    s.globals["AccountFixedMaterials"][key]["Counts"][5] = json!(200);
    let check_progress = |s: &crate::store::NativeAccountSnapshot, remaining: u32| {
        let selected = crate::selection_switch::source_selected_runtime(s, &row).unwrap();
        let town = RoomRuntime {
            phase: "Town".into(),
            accepted_quests: vec![id],
            ..Default::default()
        };
        let ack = crate::quest_arrival::collection_progress_response(
            s, &selected, &town, true, id, 1798300000,
        )
        .unwrap();
        assert_eq!(
            ack,
            [
                vec![1],
                (id as u16).to_le_bytes().to_vec(),
                remaining.to_le_bytes().to_vec()
            ]
            .concat()
        );
    };
    // C33 carries a missing-requirement bit mask, not an item count.
    check_progress(&s, 1);
    s.globals["AccountFixedMaterials"][key]["Counts"][4] = json!(99);
    check_progress(&s, 1);
    assert!(
        crate::quest_complete::campaign_handin(&s, &row, id)
            .unwrap()
            .is_none()
    );
    s.globals["AccountFixedMaterials"][key]["Counts"][4] = json!(100);
    check_progress(&s, 0);
    s.globals["AccountFixedMaterials"][key]["Counts"][4] = json!(101);
    check_progress(&s, 0);
    let next = crate::quest_complete::campaign_handin(&s, &row, id)
        .unwrap()
        .expect("finish");
    s.globals = crate::quest_shared_cube::updated_globals(&s, key, id)
        .unwrap()
        .unwrap();
    s.characters[0] = next.clone();
    let state = next.state().unwrap();
    assert_eq!(s.globals["AccountFixedMaterials"][key]["Counts"][5], 200);
    let bag = crate::tutorial_flags::inventory(&state, 1798300000);
    assert_eq!(s.globals["AccountFixedMaterials"][key]["Counts"][4], 1);
    assert!(
        quests::ids(&state, "completed_quests")
            .unwrap()
            .contains(&id)
    );
    assert_eq!(
        bag.iter().map(|b| (b.1, b.2)).collect::<Vec<_>>(),
        [(10095688, 3), (10095689, 3), (10095690, 3), (10095687, 1)]
    );
    assert!(
        crate::quest_complete::campaign_handin(&s, &next, id)
            .unwrap()
            .is_none()
    );
}
