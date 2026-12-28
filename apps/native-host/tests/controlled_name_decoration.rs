//! Actual isolated controlled existing decoration, never natural purchase.
include!("natural_3145_story.rs");

fn decoration_create() -> Vec<u8> {
    // Original ordinary new-role driver shape, independent synthetic name.
    let name = b"VisualView";
    let mut body = vec![0; 5 + name.len() + 8];
    body[0] = 9;
    body[1..5].copy_from_slice(&(name.len() as u32).to_le_bytes());
    body[5..5 + name.len()].copy_from_slice(name);
    body[5 + name.len() + 2] = 255;
    body
}

fn decoration_reply(frames: &[Vec<u8>], code: u16) {
    assert!(
        frames
            .iter()
            .any(|frame| frame[0] == 1 && op(frame) == code && frame.get(16) == Some(&1)),
        "actual normal selected-owner response"
    );
}

fn decoration_views(frames: &[Vec<u8>], item: u32, until: u32, stage: &str) {
    println!("NATIVE_NAME_DECORATION_CASE {stage}-views-shape");
    let mut tag = item.to_le_bytes().to_vec();
    tag.extend(until.to_le_bytes());
    let views = frames
        .iter()
        .filter(|f| f.len() > 16 && f[0] == 0 && op(f) == 2 && matches!(f[16], 0 | 1))
        .take(4)
        .collect::<Vec<_>>();
    println!(
        "NATIVE_NAME_DECORATION_VIEW_SHAPE count_ok={} order_ok={}",
        views.len() == 4,
        views.iter().map(|f| f[16]).eq([0, 1, 0, 1])
    );
    assert_eq!(views.len(), 4);
    assert!(views.iter().map(|f| f[16]).eq([0, 1, 0, 1]));
    for (i, frame) in views.into_iter().enumerate() {
        println!("NATIVE_NAME_DECORATION_CASE {stage}-view-{i}");
        // Actual appearance may include variable names/gear. The separate
        // source pure oracle proves the original position in each layout.
        let count = frame[16..]
            .windows(tag.len())
            .filter(|bytes| *bytes == tag.as_slice())
            .count();
        println!(
            "NATIVE_NAME_DECORATION_VIEW_MATCH index={i} wanted={} exact={}",
            i != 1,
            count == usize::from(i != 1)
        );
        assert_eq!(count, usize::from(i != 1));
    }
}

fn decoration_wallet(row: &CharacterRecord, name: &str) -> i64 {
    row.state().unwrap()[name].as_i64().unwrap_or(0)
}

#[test]
#[ignore = "actual isolated original/native normal selection of preheld display only"]
fn actual_controlled_name_decoration() {
    let evidence: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(evidence["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
    assert!(evidence["RustCommit"] == std::env::var("RUST_COMMIT").unwrap());
    assert!(evidence["ControlledPreheld"] == true && evidence["AssetsPreserved"] == true);
    assert!(evidence["Selected"] == 1 && evidence["Town"] == 1 && evidence["Reselect"] == 1);
    let item = u32::try_from(evidence["Item"].as_u64().unwrap()).unwrap();
    let until = u32::try_from(evidence["Until"].as_u64().unwrap()).unwrap();
    assert_eq!(item, 2681313);
    let ActualIsolatedSession {
        mut client,
        mut sql,
        clock,
        game,
        store,
        auth: _auth,
        address: _address,
    } = open_actual_isolated_session(false);
    let now = clock.unix_millis().unwrap() / 1000;
    assert!(u64::from(until) > now && u64::from(until) <= now + 3600);
    println!("NATIVE_NAME_DECORATION_CASE controlled-preheld");
    decoration_reply(&client.exchange(5, &decoration_create()), 5);
    let born = story_role(&snapshot(&mut sql));
    assert!(born.job == 9 && born.level == 1 && born.state().unwrap()["tutorial_finished"] != true);
    let prior = store.account_snapshot(&born.account_id).unwrap();
    assert!(prior.characters.as_slice() == [born.clone()]);
    assert_eq!(decoration_wallet(&born, "cera"), 0);
    let mut initial = born.clone();
    let mut state = initial.state().unwrap();
    assert!(state.get("name_tag").is_none());
    let held = json!({"item": item, "until": until});
    state["name_tag"] = held.clone();
    initial.state_json = state.to_string();

    // Same original initial no-delta save as source's strictly isolated
    // controlled setup: only that actual zero own-wallet canonicalization
    // and one existing visual archive. No asset, new task or phase is set.
    let mut expected_globals = prior.globals.clone();
    let wallets = expected_globals
        .as_object_mut()
        .unwrap()
        .entry("AccountCera")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .unwrap();
    assert!(
        wallets
            .iter()
            .all(|(owner, value)| owner == &born.account_id && value.as_i64() == Some(0))
    );
    wallets
        .entry(born.account_id.clone())
        .or_insert_with(|| json!(0));
    let saved = store
        .save_native_character_no_cera_delta_stage(&prior, &initial)
        .unwrap();
    assert!(
        saved.snapshot.revision == prior.revision + 1
            && saved.snapshot.globals == expected_globals
            && saved.snapshot.characters == vec![initial.clone()]
            && serde_json::to_value(&saved.snapshot.account).unwrap()
                == serde_json::to_value(&prior.account).unwrap()
    );
    drop(store);
    println!("NATIVE_NAME_DECORATION_CASE select");
    let first = client.exchange(4, &[0, 0]);
    println!("NATIVE_NAME_DECORATION_CASE select-ack");
    decoration_reply(&first, 4);
    decoration_views(&first, item, until, "select");
    println!("NATIVE_NAME_DECORATION_CASE select-physical");
    let selected = story_role(&snapshot(&mut sql));
    assert!(selected.id == born.id && selected.account_id == born.account_id);
    assert!(selected.state().unwrap()["name_tag"] == held);
    println!("NATIVE_NAME_DECORATION_CASE reselect");
    println!("NATIVE_NAME_DECORATION_CASE reselect-list");
    decoration_reply(&client.exchange(7, &[]), 7);
    let second = client.exchange(4, &[0, 0]);
    println!("NATIVE_NAME_DECORATION_CASE reselect-ack");
    decoration_reply(&second, 4);
    decoration_views(&second, item, until, "reselect");
    println!("NATIVE_NAME_DECORATION_CASE reselect-physical");
    let after = story_role(&snapshot(&mut sql));
    assert!(after.id == selected.id && after.account_id == selected.account_id);
    assert!(after.state().unwrap()["name_tag"] == held);
    println!("NATIVE_NAME_DECORATION_CASE reselect-conservation");
    assert!(
        story_assets(&after) == story_assets(&selected)
            && after.state().unwrap()["equipment"] == selected.state().unwrap()["equipment"]
            && decoration_wallet(&after, "gold") == decoration_wallet(&selected, "gold")
            && decoration_wallet(&after, "cera") == decoration_wallet(&selected, "cera")
            && after.effective_experience().unwrap() == selected.effective_experience().unwrap()
    );
    drop(client);
    game.stop();
    println!(
        "NATIVE_NAME_DECORATION_ACTUAL_PASS selected=1 town=1 reselect=1 controlled-preheld=true"
    );
}
