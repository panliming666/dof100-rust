//! Original ordinary 10100 controlled geography and actual new connection
//! lifecycle. Reuses the already verified normal dynamic session driver.
include!("natural_3145_story.rs");

// Reuse the already established ordinary test request/physical observation
// forms without depending on any new third-story test or workflow.
fn controlled_reply(frames: &[Vec<u8>], code: u16, accepted: bool) {
    assert!(
        frames.iter().any(|frame| frame[0] == 1
            && op(frame) == code
            && frame.get(16) == Some(&u8::from(accepted))),
        "actual ordinary response"
    );
}

fn controlled_notice(frames: &[Vec<u8>], code: u16) -> bool {
    frames
        .iter()
        .any(|frame| frame[0] == 0 && op(frame) == code)
}

fn controlled_view(frames: &[Vec<u8>], code: u16) -> Vec<u8> {
    let mut rows = frames
        .iter()
        .filter(|frame| frame[0] == 0 && op(frame) == code);
    let frame = rows.next().expect("actual ordinary notice");
    assert!(rows.next().is_none());
    if frame[15] == 1 {
        let mut body = Vec::new();
        flate2::read::ZlibDecoder::new(&frame[16..])
            .read_to_end(&mut body)
            .unwrap();
        body
    } else {
        frame[16..].to_vec()
    }
}
// The original ordinary request forms are those already exercised by the
// fixed source driver; transport/registration uses the shared tested Client.

fn controlled_create() -> Vec<u8> {
    // A synthetic ordinary role name unrelated to any real account.
    let name = b"StorySeven";
    let mut body = vec![0; 5 + name.len() + 8];
    body[0] = 9;
    body[1..5].copy_from_slice(&(name.len() as u32).to_le_bytes());
    body[5..5 + name.len()].copy_from_slice(name);
    body[5 + name.len() + 2] = 255;
    body
}

fn controlled_revision(value: &Value) -> i64 {
    value["Revision"].as_i64().expect("physical revision")
}

fn controlled_unchanged_other(before: &Value, after: &Value) {
    for key in ["Accounts", "Globals", "Documents"] {
        assert!(
            before[key] == after[key],
            "unrelated physical state preserved"
        );
    }
}

fn controlled_wallet(row: &CharacterRecord, name: &str) -> i64 {
    row.state().unwrap()[name].as_i64().unwrap_or(0)
}

const MEETING_TASK: u16 = 10100;
fn meeting_task(code: u8) -> Vec<u8> {
    let mut body = vec![0; if code == 31 { 4 } else { 6 }];
    body[0] = code;
    body[2..4].copy_from_slice(&MEETING_TASK.to_le_bytes());
    body
}
fn meeting_area(area: u8, x: u16, y: u16) -> Vec<u8> {
    let mut body = vec![0; 20];
    body[..4].copy_from_slice(&39u32.to_le_bytes());
    body[4] = area;
    body[5..7].copy_from_slice(&x.to_le_bytes());
    body[7..9].copy_from_slice(&y.to_le_bytes());
    body[9] = 5;
    body
}
fn meeting_exit() -> Vec<u8> {
    STANDARD.decode("JgAAAABuAsQABQAAAAAAAAAAAAA=").unwrap()
}
fn meeting_location(frames: &[Vec<u8>], role: u16, area: u8, x: u16, y: u16) {
    let actual = controlled_view(frames, 23);
    assert!(actual.len() >= 13);
    assert!(u16::from_le_bytes(actual[..2].try_into().unwrap()) == role);
    assert!(u32::from_le_bytes(actual[2..6].try_into().unwrap()) == 39 && actual[6] == area);
    assert!(
        u16::from_le_bytes(actual[7..9].try_into().unwrap()) == x
            && u16::from_le_bytes(actual[9..11].try_into().unwrap()) == y
    );
}
fn meeting_same_assets(a: &CharacterRecord, b: &CharacterRecord) {
    assert!(a.id == b.id && a.account_id == b.account_id && story_assets(a) == story_assets(b));
    assert!(a.state().unwrap()["equipment"] == b.state().unwrap()["equipment"]);
    assert!(controlled_wallet(a, "cera") == controlled_wallet(b, "cera"));
}
fn meeting_ready(row: &CharacterRecord) -> bool {
    row.state().unwrap()["npc_quest_ready"]["10100"] == true
}

#[test]
#[ignore = "actual original and native normal ordinary 10100 on isolated controlled geography"]
fn actual_source_controlled_10100_lifecycle() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON").expect("private source aggregate"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        source["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && source["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
    );
    assert!(source["ControlledPriorInitial"] == true);
    for (key, value) in [
        ("InitialLevel", 17),
        ("PriorGeography", 3156),
        ("Accepted", 1),
        ("Ready", 1),
        ("HandIn", 1),
        ("DuplicateZero", 1),
        ("Relogin", 1),
        ("RewardItems", 0),
        ("Town", 39),
        ("Area", 0),
    ] {
        assert!(source[key] == value, "fixed actual source aggregate");
    }
    let metadata: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/ordinary10100-reward.json"
    ))
    .unwrap();
    let expected = metadata["Samples"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["Level"] == 17)
        .expect("actual pinned original reward sample");
    assert!(
        source["RewardExperience"] == expected["Exp"]
            && source["RewardGold"] == expected["Gold"]
            && expected["Items"] == 0
    );
    let ActualIsolatedSession {
        mut client,
        mut sql,
        clock,
        game,
        store,
        auth,
        address,
    } = open_actual_isolated_session(false);
    println!("NATIVE_CONTROLLED_10100_CASE create");
    controlled_reply(&client.exchange(5, &controlled_create()), 5, true);
    let born = story_role(&snapshot(&mut sql));
    assert!(born.job == 9 && born.level == 1 && born.state().unwrap()["tutorial_finished"] != true);
    let prior = store.account_snapshot(&born.account_id).unwrap();
    assert!(prior.characters.as_slice() == [born.clone()]);
    // The only controlled initial test write, before any current role exists.
    // Original normal region 39 requires level 17, private prior 3156 and
    // its known public home position. There is no 10100 task fact.
    let xp = dof100_domain::native_level_progression::experience_for_level(17).unwrap();
    assert!(source["InitialExperience"] == xp);
    let mut initial =
        dof100_native_host::premium_reconcile::grant_growth_experience(&born, xp, 17).unwrap();
    let mut state = initial.state().unwrap();
    state["tutorial_finished"] = json!(true);
    state["completed_quests"] = json!([3156]);
    state["accepted_quests"] = json!([]);
    state["npc_quest_ready"] = json!({});
    state["last_public_town"] = json!({"Town":39,"Area":0,"X":582,"Y":177,"Dir":5});
    initial.state_json = state.to_string();
    assert_eq!(controlled_wallet(&born, "cera"), 0);
    assert_eq!(controlled_wallet(&initial, "cera"), 0);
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
    assert!(saved.character.id == born.id && story_assets(&saved.character) == story_assets(&born));
    drop(store);
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    let exited = client.exchange(36, &meeting_exit());
    meeting_location(&exited, born.id, 0, 582, 177);
    let initial = story_role(&snapshot(&mut sql));
    assert!(
        initial.id == born.id
            && initial.level == 17
            && initial.effective_experience().unwrap() == xp
    );
    assert!(
        initial.state().unwrap()["accepted_quests"] == json!([])
            && initial.state().unwrap()["completed_quests"] == json!([3156])
            && !meeting_ready(&initial)
    );
    let physical = snapshot(&mut sql);
    controlled_reply(&client.exchange(33, &meeting_task(33)), 33, false);
    controlled_reply(&client.exchange(34, &meeting_task(34)), 34, false);
    assert!(snapshot(&mut sql) == physical);
    println!("NATIVE_CONTROLLED_10100_CASE accept");
    controlled_reply(&client.exchange(31, &meeting_task(31)), 31, true);
    println!("NATIVE_CONTROLLED_10100_CASE accept-revision");
    let accepted_physical = snapshot(&mut sql);
    let accepted = story_role(&accepted_physical);
    assert!(controlled_revision(&accepted_physical) == controlled_revision(&physical) + 1);
    println!("NATIVE_CONTROLLED_10100_CASE accept-other");
    controlled_unchanged_other(&physical, &accepted_physical);
    println!("NATIVE_CONTROLLED_10100_CASE accept-projection");
    assert!(
        accepted.state().unwrap()["accepted_quests"] == json!([10100]) && !meeting_ready(&accepted)
    );
    meeting_same_assets(&initial, &accepted);
    println!("NATIVE_CONTROLLED_10100_CASE accept-repeat");
    controlled_reply(&client.exchange(31, &meeting_task(31)), 31, true);
    assert!(snapshot(&mut sql) == accepted_physical);
    println!("NATIVE_CONTROLLED_10100_CASE accept-unready");
    controlled_reply(&client.exchange(34, &meeting_task(34)), 34, false);
    assert!(snapshot(&mut sql) == accepted_physical);

    println!("NATIVE_CONTROLLED_10100_CASE wrong-area");
    let moved = client.exchange(36, &meeting_area(1, 451, 271));
    meeting_location(&moved, born.id, 1, 451, 271);
    let wrong = snapshot(&mut sql);
    controlled_reply(&client.exchange(33, &meeting_task(33)), 33, false);
    assert!(snapshot(&mut sql) == wrong);
    let moved = client.exchange(36, &meeting_area(0, 582, 177));
    meeting_location(&moved, born.id, 0, 582, 177);
    let before = snapshot(&mut sql);
    let mut bad = meeting_task(33);
    *bad.last_mut().unwrap() = 1;
    controlled_reply(&client.exchange(33, &bad), 33, false);
    assert!(snapshot(&mut sql) == before);

    println!("NATIVE_CONTROLLED_10100_CASE meeting");
    let ready_frames = client.exchange(33, &meeting_task(33));
    controlled_reply(&ready_frames, 33, true);
    assert!(controlled_notice(&ready_frames, 561));
    let ready_physical = snapshot(&mut sql);
    let ready = story_role(&ready_physical);
    let old = story_role(&before);
    assert!(
        controlled_revision(&ready_physical) == controlled_revision(&before) + 1
            && meeting_ready(&ready)
    );
    controlled_unchanged_other(&before, &ready_physical);
    meeting_same_assets(&old, &ready);
    assert!(
        ready.effective_experience().unwrap() == old.effective_experience().unwrap()
            && controlled_wallet(&ready, "gold") == controlled_wallet(&old, "gold")
    );
    controlled_reply(&client.exchange(33, &meeting_task(33)), 33, true);
    assert!(snapshot(&mut sql) == ready_physical);
    println!("NATIVE_CONTROLLED_10100_CASE hand-in");
    controlled_reply(&client.exchange(34, &meeting_task(34)), 34, true);
    let final_physical = snapshot(&mut sql);
    let final_role = story_role(&final_physical);
    assert!(controlled_revision(&final_physical) == controlled_revision(&ready_physical) + 1);
    assert!(
        final_role.state().unwrap()["accepted_quests"] == json!([])
            && final_role.state().unwrap()["completed_quests"] == json!([3156, 10100])
            && !meeting_ready(&final_role)
    );
    assert!(
        final_role.effective_experience().unwrap()
            == ready.effective_experience().unwrap() + source["RewardExperience"].as_u64().unwrap()
    );
    assert!(
        controlled_wallet(&final_role, "gold")
            == controlled_wallet(&ready, "gold") + source["RewardGold"].as_i64().unwrap()
    );
    meeting_same_assets(&ready, &final_role);
    controlled_reply(&client.exchange(34, &meeting_task(34)), 34, false);
    assert!(snapshot(&mut sql) == final_physical);

    println!("NATIVE_CONTROLLED_10100_CASE relogin");
    drop(client);
    // Real second connection via the same previously verified driver and
    // runtime-supplied ephemeral identity. No new authentication mechanism.
    let required = |name| std::env::var(name).expect("missing isolated environment");
    let account = required("NATURAL_PREFLIGHT_OWNER");
    let login_password = required("NATURAL_PREFLIGHT_LOGIN_SECRET");
    let mac = required("NATURAL_PREFLIGHT_MAC");
    let mut back = connect(
        address,
        &auth,
        &account,
        &login_password,
        &mac,
        clock.unix_millis().unwrap(),
    );
    controlled_reply(&back.exchange(4, &[0, 0]), 4, true);
    let exited = back.exchange(36, &meeting_exit());
    meeting_location(&exited, born.id, 0, 582, 177);
    let back_physical = snapshot(&mut sql);
    let current = story_role(&back_physical);
    assert!(current.id == final_role.id && current.account_id == final_role.account_id);
    assert!(
        current.level == source["FinalLevel"].as_u64().unwrap() as u8
            && current.effective_experience().unwrap()
                == source["FinalExperience"].as_u64().unwrap()
    );
    assert!(controlled_wallet(&current, "gold") == controlled_wallet(&final_role, "gold"));
    assert!(
        current.state().unwrap()["accepted_quests"] == json!([])
            && current.state().unwrap()["completed_quests"] == json!([3156, 10100])
            && !meeting_ready(&current)
    );
    meeting_same_assets(&final_role, &current);
    controlled_reply(&back.exchange(34, &meeting_task(34)), 34, false);
    assert!(snapshot(&mut sql) == back_physical);
    drop(back);
    game.stop();
    println!(
        "NATIVE_CONTROLLED_10100_PASS accepted=1 ready=1 handin=1 duplicate-zero=1 relogin=1 controlled-prior=true"
    );
}
