//! Isolated ordinary fifth-story regression after an explicitly controlled
//! initial prior archive. No prior natural progression is claimed.
include!("natural_3145_story.rs");
#[path = "support/controlled_3149_observation.rs"]
mod controlled_3149_observation;

use controlled_3149_observation::Controlled3149Observation;
use dof100_wire::{InventoryRow153, ROW_LENGTH};
const CONTROLLED_QUEST: u16 = 3149;

fn controlled_reply(frames: &[Vec<u8>], code: u16, accepted: bool) {
    let expected = frames
        .iter()
        .filter(|frame| {
            frame[0] == 1 && op(frame) == code && frame.get(16) == Some(&u8::from(accepted))
        })
        .count();
    let responses = frames
        .iter()
        .filter(|frame| frame[0] == 1 && op(frame) == code)
        .count();
    println!(
        "NATIVE_CONTROLLED_3149_CASE response-code-{code} expected={expected} responses={responses}"
    );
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
fn controlled_quest(code: u8) -> Vec<u8> {
    let mut body = vec![0; if code == 31 { 4 } else { 6 }];
    body[0] = code;
    body[2..4].copy_from_slice(&CONTROLLED_QUEST.to_le_bytes());
    body
}
fn controlled_area(area: u8) -> Vec<u8> {
    let mut body = vec![0; 10];
    body[..4].copy_from_slice(&38u32.to_le_bytes());
    body[4] = area;
    body[5..7].copy_from_slice(&1677u16.to_le_bytes());
    body[7..9].copy_from_slice(&222u16.to_le_bytes());
    body[9] = 5;
    body
}
fn controlled_create() -> Vec<u8> {
    // A synthetic ordinary role name unrelated to any real account.
    let name = b"StoryNine";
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
fn controlled_fatigue(row: &CharacterRecord, clock: &SystemHostClock) -> i64 {
    let now = (clock.unix_millis().unwrap() / 1000) as i64;
    dof100_native_host::daily_fatigue::normalize_fatigue(&row.state().unwrap(), now)
        .unwrap()["fatigue"].as_i64().unwrap_or(156)
}
fn controlled_wallet(row: &CharacterRecord, name: &str) -> i64 {
    row.state().unwrap()[name].as_i64().unwrap_or(0)
}
fn controlled_bag_add(bag: &mut std::collections::BTreeMap<u64, u64>, item: u32, count: u32) {
    *bag.entry(u64::from(item)).or_default() += u64::from(count);
}
fn controlled_ground(frames: &[Vec<u8>], actor: u16) -> Vec<(u32, u32, u32)> {
    // Same local wire-row reader already used by story3145_ground.
    let body = controlled_view(frames, 38);
    assert!(body.len() >= 9);
    assert!(u16::from_le_bytes(body[..2].try_into().unwrap()) == actor);
    let count = usize::from(u16::from_le_bytes(body[2..4].try_into().unwrap()));
    let row_len = 4 + ROW_LENGTH + 4;
    assert!(body.len() == 4 + count * row_len + 5);
    assert!(body[body.len() - 5..] == [0, 0, 255, 0, 0]);
    body[4..body.len() - 5]
        .chunks_exact(row_len)
        .map(|bytes| {
            let key = u32::from_le_bytes(bytes[..4].try_into().unwrap());
            let row =
                InventoryRow153::decode(&bytes[4..4 + ROW_LENGTH]).expect("actual own ground row");
            assert!(key > 0 && row.quantity > 0 && row.slot > 0);
            assert!(bytes[4 + ROW_LENGTH..] == [255, 255, 0, 0]);
            (key, row.template, row.quantity)
        })
        .collect()
}
fn controlled_map(frames: &[Vec<u8>], original: &Value, revisited: bool) {
    // First visit is the original fixed display. The original cached
    // surface revisit has the same coordinate/header and no new actors.
    let full = decode(&original["Body29"]);
    let expected = if revisited {
        let mut short = vec![0; 16];
        short[..13].copy_from_slice(&full[..13]);
        short[15] = 255;
        short
    } else {
        full
    };
    assert!(
        controlled_view(frames, 29) == expected,
        "actual native original room display or cached revisit"
    );
}
fn controlled_reselect(client: &mut Client, sql: &mut Conn, observer: &Controlled3149Observation) {
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
    );
    let frames = client.exchange(4, &[0, 0]);
    controlled_reply(&frames, 4, true);
    observer.reselected(&story_role(&snapshot(sql)));
}

#[test]
#[ignore = "actual source and native controlled ordinary fifth visit in an isolated database only"]
fn actual_source_controlled_3149_story() {
    controlled_3149_story(false, false, false, false);
}

#[test]
#[ignore = "actual fixed source and native 3150 acceptance/reselection after the same controlled fifth visit only"]
fn actual_source_controlled_3150_accept_reselect() {
    controlled_3149_story(true, false, false, false);
}

#[test]
#[ignore = "actual fd72 first-room directory and same-owner 3150 ordinary entry; no post-entry combat"]
fn actual_source_controlled_3150_entry() {
    controlled_3149_story(true, true, false, false);
}

#[test]
#[ignore = "actual fd72 adjacent second cell and ordinary retreat, no combat"]
fn actual_source_controlled_3150_adjacent() {
    controlled_3149_story(true, true, true, false);
}

#[test]
#[ignore = "actual fd72 single current original event and same-owner incomplete retreat"]
fn actual_source_controlled_3150_one_event() {
    controlled_3149_story(true, true, true, true);
}

#[test]
#[ignore = "actual fd72 whole second cell and next third-cell load/retreat in an isolated database"]
fn actual_source_controlled_3150_whole_cell() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private whole-cell source fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(source["Next3150"]["WholeCell"]["SecondActualEvents"] == 5);
    controlled_3149_story(true, true, true, true);
}

#[test]
#[ignore = "actual fd72 ordinary third/fourth cells and next fifth-cell load/retreat in isolated DB"]
fn actual_source_controlled_3150_middle_cells() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private middle-cell source fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(source["Next3150"]["MiddleCells"]["ActualEvents"] == 14);
    controlled_3149_story(true, true, true, true);
}

#[test]
#[ignore = "actual fd72 terminal, ordinary settlement and source-proven own ready/pending recovery, isolated DB only"]
fn actual_source_controlled_3150_terminal_recovery() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private original terminal recovery fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(source["Next3150"]["Terminal"]["ActualEvents"] == 7);
    assert!(
        source["Next3150"]["Settlement"].is_object()
            || source["Next3150"]["ReadyRecovery"].is_object()
    );
    controlled_3149_story(true, true, true, true);
}

#[test]
#[ignore = "actual fd72 current own 3151 acceptance/reselection after real isolated 3150 hand-in; no 3151 entry"]
fn actual_source_controlled_3151_accept_reselect() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private actual source 3151 acceptance fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    let acceptance = &source["Next3150"]["Settlement"]["NextAcceptance"];
    assert!(
        acceptance["Quest"] == 3151
            && acceptance["PredecessorDenied"] == 1
            && acceptance["ActualAccept"] == 1
            && acceptance["RepeatZero"] == 1
            && acceptance["Reselect"] == 1
            && acceptance["ExactPhysical"] == true
            && acceptance["NoEntry"] == true
    );
    controlled_3149_story(true, true, true, true);
}

#[test]
#[ignore = "actual fd72 same-owner 3151 first legal layered cell and incomplete return only"]
fn actual_source_controlled_3151_first_room() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private original first-room 3151 fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    let settlement = &source["Next3150"]["Settlement"];
    let acceptance = &settlement["NextAcceptance"];
    let entry = &settlement["NextEntry"];
    assert!(
        acceptance["Quest"] == 3151
            && acceptance["PredecessorDenied"] == 1
            && acceptance["ActualAccept"] == 1
            && acceptance["RepeatZero"] == 1
            && acceptance["Reselect"] == 1
            && acceptance["ExactPhysical"] == true
            && acceptance["NoEntry"] == false
            && entry["Quest"] == 3151
            && entry["Dungeon"] == 1000
            && entry["First"] == 76181
            && entry["LayeredTarget"] == 76187
            && entry.get("Adjacent").is_none()
    );
    controlled_3149_story(true, true, true, true);
}

#[test]
#[ignore = "actual fd72 same-owner 3151 first north adjacent cell and incomplete return only"]
fn actual_source_controlled_3151_adjacent_room() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private original adjacent-room 3151 fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    let settlement = &source["Next3150"]["Settlement"];
    let acceptance = &settlement["NextAcceptance"];
    let entry = &settlement["NextEntry"];
    let adjacent = &entry["Adjacent"];
    assert!(
        acceptance["Quest"] == 3151
            && acceptance["ActualAccept"] == 1
            && acceptance["NoEntry"] == false
            && entry["Quest"] == 3151
            && entry["First"] == 76181
            && adjacent.is_object()
            && adjacent["WrongDoorZero"] == 1
            && adjacent["MoveZero"] == 1
            && adjacent["SecondLoadZero"] == 1
            && adjacent["NextCell"] == 76182
            && adjacent["Actors"] == 7
            && adjacent["Enemies"] == 7
            && adjacent["NoCombat"] == true
            && adjacent["NoLayer"] == true
    );
    controlled_3149_story(true, true, true, true);
}

fn controlled_3149_story(accept_next: bool, enter_next: bool, adjacent: bool, one_event: bool) {
    let aggregate: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private aggregate source fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    let (source, pin) = if accept_next {
        assert!(aggregate["Next3150"]["ArchivePreserved"] == true);
        for (name, value) in [
            ("Quest", 3150),
            ("Prior3149HandIn", 1),
            ("Accepted", 1),
            ("DuplicateAcceptZero", 1),
            ("Reselect", 1),
        ] {
            assert!(
                aggregate["Next3150"][name] == value,
                "fixed source continuation"
            );
        }
        (
            &aggregate["Prior3149"],
            "fd72e69992bcdf9cf46257469944832420df8a28",
        )
    } else {
        (&aggregate, "68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
    };
    assert!(source["SourceCommit"] == pin);
    assert!(source["RustCommit"] == std::env::var("RUST_COMMIT").unwrap());
    assert!(source["ControlledPriorInitial"] == true && source["ArchivePreserved"] == true);
    for (name, value) in [
        ("InitialLevel", 11),
        ("InitialFatigue", 156),
        ("PriorReceiptCount", 7),
        ("Rooms", 6),
        ("Kills", 31),
        ("Clear", 1),
        ("Ready", 1),
        ("Settled", 1),
        ("Card", 1),
        ("ReadyReselect", 1),
        ("HandIn", 1),
        ("DuplicateHandInZero", 1),
        ("FinalReselect", 1),
        ("NextAvailable", 1),
        ("FinalAcceptedCount", 0),
        ("ClearBasis", 15036),
        ("QuestRewardStacks", 6),
        ("QuestRewardCount", 6),
    ] {
        assert!(source[name] == value, "fixed original aggregate");
    }
    assert!(
        source["PickupTransactions"].as_u64().unwrap() >= 1
            && source["DuplicatePickupZero"] == source["PickupTransactions"]
    );

    let ActualIsolatedSession {
        mut client,
        mut sql,
        clock,
        game,
        store,
        ..
    } = open_actual_isolated_session(false);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-create");
    controlled_reply(&client.exchange(5, &controlled_create()), 5, true);
    let fresh = story_role(&snapshot(&mut sql));
    assert!(
        fresh.job == 9 && fresh.level == 1 && fresh.state().unwrap()["tutorial_finished"] != true
    );
    let prior = store.account_snapshot(&fresh.account_id).unwrap();
    assert!(prior.characters.as_slice() == [fresh.clone()]);
    // This is the only controlled test setup write. It happens before any
    // selection/admission and contains only the prior source-shaped archive.
    let initial_xp = dof100_domain::native_level_progression::experience_for_level(11).unwrap();
    assert!(source["InitialExperience"] == initial_xp);
    let mut initialized =
        dof100_native_host::premium_reconcile::grant_growth_experience(&fresh, initial_xp, 11)
            .unwrap();
    let mut state = initialized.state().unwrap();
    state["tutorial_finished"] = json!(true);
    state["accepted_quests"] = json!([]);
    state["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875]);
    state["wisdom_map_ready"] = json!({});
    state["npc_quest_ready"] = json!({});
    state["story_clear_entry"] = json!(40);
    state["dungeon_reward_receipts"] = json!({"card:10":true,"card:20":true,"pickup:20:7":true,"card:30":true,"pickup:30:8":true,"card:40":true,"pickup:40:9":true});
    initialized.state_json = state.to_string();
    // Match the actual source's CommitCharacterState preparation: the
    // first zero-Cera role creates no wallet delta; the next normal save
    // reconciles its absent owner mirror into the durable zero ledger.
    // Use the production Cera-preserving normalizer, not an invented
    // account write or the lower-level Preserve-only stage.
    println!("NATIVE_CONTROLLED_3149_CASE controlled-prior-normalized-cera");
    assert!(
        prior.characters.len() == 1
            && prior.characters[0] == fresh
            && controlled_wallet(&fresh, "cera") == 0
            && controlled_wallet(&initialized, "cera") == 0
    );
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
            .all(|(owner, value)| owner == &fresh.account_id && value.as_i64() == Some(0))
    );
    wallets
        .entry(fresh.account_id.clone())
        .or_insert_with(|| json!(0));
    let saved = store
        .save_native_character_no_cera_delta_stage(&prior, &initialized)
        .unwrap();
    // The sole allowed source normalisation is that owner's actual zero
    // mapping. All other durable global values/roles remain exact.
    assert!(
        saved.snapshot.revision == prior.revision + 1
            && saved.snapshot.globals == expected_globals
            && saved.snapshot.characters == vec![initialized.clone()]
            && serde_json::to_value(&saved.snapshot.account).unwrap()
                == serde_json::to_value(&prior.account).unwrap()
    );
    assert!(
        saved.character.id == fresh.id && story_assets(&saved.character) == story_assets(&fresh)
    );
    assert!(controlled_wallet(&saved.character, "gold") == controlled_wallet(&fresh, "gold"));
    drop(store);
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    let initial = story_role(&snapshot(&mut sql));
    assert!(
        initial.id == fresh.id
            && initial.level == 11
            && initial.effective_experience().unwrap() == initial_xp
    );
    assert!(controlled_fatigue(&initial, clock.as_ref()) == 156);
    let mut observed = Controlled3149Observation::controlled_initial(&initial);

    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept");
    let before = snapshot(&mut sql);
    let accepted_frames = client.exchange(31, &controlled_quest(31));
    let mut accepted_replies = accepted_frames.iter().filter(|f| f[0] == 1 && op(f) == 31);
    println!(
        "NATIVE_CONTROLLED_3149_ACCEPT_ACK count={} ok={} fail={}",
        accepted_replies.clone().count(),
        accepted_replies.clone().any(|f| f.get(16) == Some(&1)),
        accepted_replies.any(|f| f.get(16) == Some(&0))
    );
    controlled_reply(&accepted_frames, 31, true);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-revision");
    let after = snapshot(&mut sql);
    assert!(controlled_revision(&after) == controlled_revision(&before) + 1);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-other");
    println!(
        "NATIVE_CONTROLLED_3149_ACCEPT_OTHER accounts={} globals={} documents={}",
        before["Accounts"] == after["Accounts"],
        before["Globals"] == after["Globals"],
        before["Documents"] == after["Documents"]
    );
    controlled_unchanged_other(&before, &after);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-observer");
    observed.accepted(&story_role(&after));
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-repeat");
    controlled_reply(&client.exchange(31, &controlled_quest(31)), 31, true);
    assert!(snapshot(&mut sql) == after);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-early-handin");
    controlled_reply(&client.exchange(34, &controlled_quest(34)), 34, false);
    assert!(snapshot(&mut sql) == after);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-reselect-list");
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
    );
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-reselect-role");
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-accept-reselect-observer");
    observed.rejected_or_duplicate(&story_role(&snapshot(&mut sql)));
    println!("NATIVE_CONTROLLED_3149_CASE controlled-wrong-gate");

    let wrong = client.exchange(36, &controlled_area(0));
    assert!(controlled_notice(&wrong, 23));
    let mut selection = vec![0; 25];
    selection[..4].copy_from_slice(&7u32.to_le_bytes());
    let before = snapshot(&mut sql);
    controlled_reply(&client.exchange(16, &selection), 16, false);
    assert!(snapshot(&mut sql) == before);
    let gate = client.exchange(36, &controlled_area(2));
    let origin = controlled_view(&gate, 23);
    controlled_reply(&client.exchange(15, &[]), 15, true);

    let directory: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/story3149-room-resource.json"
    ))
    .unwrap();
    let catalog: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/story3149-combat-catalog.json"
    ))
    .unwrap();
    dof100_native_host::story3149_catalog::validate_story3149_source_catalog().unwrap();
    dof100_native_host::story3149_room::validate_story3149_room_resource().unwrap();
    let rooms = directory["Layout"]["Rooms"].as_array().unwrap();
    assert!(rooms.len() == 6);
    let room_data = |id: &Value| {
        directory["Maps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| &row["Map"] == id)
            .unwrap()
    };
    let before = snapshot(&mut sql);
    let before_role = story_role(&before);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-entry");
    let entered = client.exchange(16, &selection);
    controlled_reply(&entered, 16, true);
    controlled_map(&entered, room_data(&rooms[0]["Id"]), false);
    let after = snapshot(&mut sql);
    let paid = story_role(&after);
    assert!(controlled_revision(&after) == controlled_revision(&before) + 1);
    controlled_unchanged_other(&before, &after);
    assert!(
        paid.effective_experience().unwrap() == before_role.effective_experience().unwrap()
            && story_assets(&paid) == story_assets(&before_role)
    );
    assert!(controlled_fatigue(&paid, clock.as_ref()) == 155);
    observed.entered(&paid);
    let mut kills = 0;
    let mut clears = 0;
    let mut pickups = 0;
    let mut gold_picked = false;
    let mut item_picked = false;
    let mut all_ground = std::collections::BTreeSet::new();
    // The frozen original graph is the six-room linear layout. As in
    // the actual original source driver, traverse the five non-target
    // rooms, backtrack, then use their cached path to the true target.
    let walk: Vec<usize> = (0..5).chain((0..4).rev()).chain(1..6).collect();
    let mut visited = std::collections::BTreeSet::new();
    let mut revisits = 0;
    for (index, &room_index) in walk.iter().enumerate() {
        let room = &rooms[room_index];
        let map = room["Id"].as_u64().unwrap() as u32;
        let first_visit = visited.insert(map);
        if !first_visit {
            revisits += 1;
        }
        println!("NATIVE_CONTROLLED_3149_CASE room-{index}-load");
        let load = client.exchange(37, &[]);
        controlled_reply(&load, 37, true);
        assert!(controlled_notice(&load, 30));
        let placements = catalog["Placements"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|actor| actor["Map"] == map)
            .collect::<Vec<_>>();
        assert!(!placements.is_empty());
        let original_room = room_data(&room["Id"]);
        assert!(original_room["RoomMonsterCount"].as_u64().unwrap() as usize == placements.len());
        let actual_actors = original_room["Actors"].as_array().unwrap();
        let friend_count = actual_actors.iter().filter(|a| a["Friend"] == true).count();
        if room["Id"] == directory["Layout"]["Target"] {
            assert!(actual_actors.len() == 2 && placements.len() == 1 && friend_count == 1);
        } else {
            assert!(actual_actors.len() == placements.len() && friend_count == 0);
        }
        if !first_visit {
            assert!(!controlled_notice(&load, 31));
            assert!(
                story_role(&snapshot(&mut sql)).state().unwrap()["wisdom_map_ready"]["3149"]
                    != true
            );
        }
        for (index_in_room, placement) in placements.iter().enumerate().filter(|_| first_visit) {
            let actor = u16::try_from(placement["Actor"].as_u64().unwrap()).unwrap();
            let monster_level = u8::try_from(placement["Level"].as_u64().unwrap()).unwrap();
            assert!(monster_level == 13);
            println!("NATIVE_CONTROLLED_3149_CASE room-{index}-kill-{index_in_room}");
            let last = room["Id"] == directory["Layout"]["Target"]
                && index_in_room + 1 == placements.len();
            let before = snapshot(&mut sql);
            let role = story_role(&before);
            let expected = 2 * u64::from(
                dof100_native_host::tutorial_combat::monster_experience(
                    monster_level,
                    role.level,
                    0,
                )
                .unwrap(),
            );
            let mut action = vec![0; 38];
            action[..4].copy_from_slice(&u32::from(actor).to_le_bytes());
            let response = client.exchange(39, &action);
            if last {
                println!("NATIVE_CONTROLLED_3149_CASE final-kill-exchange-complete");
            }
            assert!(controlled_notice(&response, 37));
            let ground = controlled_ground(&response, actor);
            kills += 1;
            let after = snapshot(&mut sql);
            let actual = story_role(&after);
            assert!(
                actual.effective_experience().unwrap()
                    == role.effective_experience().unwrap() + expected
            );
            assert!(
                story_assets(&actual) == story_assets(&role)
                    && controlled_wallet(&actual, "gold") == controlled_wallet(&role, "gold")
                    && controlled_wallet(&actual, "cera") == controlled_wallet(&role, "cera")
            );
            assert!(controlled_fatigue(&actual, clock.as_ref()) == 155);
            clears += response.iter().filter(|f| f[0] == 0 && op(f) == 31).count();
            if last {
                let ready = response
                    .iter()
                    .position(|f| f[0] == 0 && op(f) == 561)
                    .expect("actual task-ready view");
                let clear = response
                    .iter()
                    .position(|f| f[0] == 0 && op(f) == 31)
                    .expect("actual clear signal");
                assert!(
                    ready < clear && actual.state().unwrap()["wisdom_map_ready"]["3149"] == true
                );
            } else {
                assert!(
                    !controlled_notice(&response, 31)
                        && actual.state().unwrap()["wisdom_map_ready"]["3149"] != true
                );
            }
            if kills == 1 || last {
                if last {
                    println!("NATIVE_CONTROLLED_3149_CASE final-kill-duplicate-begin");
                }
                let repeat = client.exchange(39, &action);
                if last {
                    println!("NATIVE_CONTROLLED_3149_CASE final-kill-duplicate-end");
                }
                assert!(controlled_ground(&repeat, actor).is_empty());
                assert!(!controlled_notice(&repeat, 37) && !controlled_notice(&repeat, 561));
                assert!(!controlled_notice(&repeat, 31) && snapshot(&mut sql) == after);
                observed.rejected_or_duplicate(&story_role(&after));
            }
            for (key, item, count) in ground {
                assert!(all_ground.insert(key));
                if (item == 0 && gold_picked) || (item != 0 && item_picked) {
                    continue;
                }
                let before = snapshot(&mut sql);
                let prior = story_role(&before);
                println!("NATIVE_CONTROLLED_3149_CASE room-{index}-pickup");
                let reply = client.exchange(43, &key.to_le_bytes());
                controlled_reply(&reply, 43, true);
                let after = snapshot(&mut sql);
                let picked = story_role(&after);
                let mut expected_bag = story_assets(&prior);
                if item != 0 {
                    controlled_bag_add(&mut expected_bag, item, count);
                    item_picked = true;
                } else {
                    gold_picked = true;
                }
                assert!(
                    controlled_revision(&after) == controlled_revision(&before) + 1
                        && story_assets(&picked) == expected_bag
                );
                assert!(
                    controlled_wallet(&picked, "gold")
                        == controlled_wallet(&prior, "gold")
                            + if item == 0 { i64::from(count) } else { 0 }
                );
                assert!(
                    picked.effective_experience().unwrap() == prior.effective_experience().unwrap()
                        && controlled_fatigue(&picked, clock.as_ref()) == 155
                );
                observed.pickup(&picked);
                pickups += 1;
                let _ = client.exchange(43, &key.to_le_bytes());
                assert!(snapshot(&mut sql) == after);
                observed.rejected_or_duplicate(&picked);
            }
        }
        if let Some(&next_index) = walk.get(index + 1) {
            let next = &rooms[next_index];
            assert_eq!(
                room["X"]
                    .as_i64()
                    .unwrap()
                    .abs_diff(next["X"].as_i64().unwrap())
                    + room["Y"]
                        .as_i64()
                        .unwrap()
                        .abs_diff(next["Y"].as_i64().unwrap()),
                1
            );
            println!("NATIVE_CONTROLLED_3149_CASE room-{index}-move");
            let mut move_body = vec![0; 64];
            move_body[0] = u8::try_from(next["X"].as_u64().unwrap()).unwrap();
            move_body[1] = u8::try_from(next["Y"].as_u64().unwrap()).unwrap();
            let moved = client.exchange(45, &move_body);
            controlled_reply(&moved, 45, true);
            controlled_map(
                &moved,
                room_data(&next["Id"]),
                visited.contains(&(next["Id"].as_u64().unwrap() as u32)),
            );
            assert!(controlled_fatigue(&story_role(&snapshot(&mut sql)), clock.as_ref()) == 155);
        }
    }
    assert!(
        visited.len() == 6
            && revisits > 0
            && source["Revisits"] == revisits
            && kills == 31
            && clears == 1
            && pickups >= 1
    );
    println!("NATIVE_CONTROLLED_3149_CASE controlled-settlement");
    let before = snapshot(&mut sql);
    let ready = story_role(&before);
    let settlement = client.exchange(46, &[0; 16]);
    assert!(controlled_notice(&settlement, 34) && controlled_notice(&settlement, 35));
    let after = snapshot(&mut sql);
    let settled = story_role(&after);
    assert!(
        controlled_revision(&after) == controlled_revision(&before) + 1
            && story_assets(&settled) == story_assets(&ready)
    );
    assert!(
        settled.effective_experience().unwrap()
            == ready.effective_experience().unwrap() + source["ClearExperience"].as_u64().unwrap()
    );
    assert!(controlled_wallet(&settled, "gold") == controlled_wallet(&ready, "gold"));
    observed.settled(&settled);
    let state = settled.state().unwrap();
    let marker = state["story_clear_entry"].as_i64().unwrap();
    let draw = &state["pending_story_cards"][format!("card:{marker}")];
    let item = u32::try_from(draw["item"].as_u64().unwrap()).unwrap();
    let gold = draw["gold"].as_i64().unwrap();
    assert!(item > 0 && (170..=23000).contains(&gold));
    let repeated = client.exchange(46, &[0; 16]);
    assert!(!controlled_notice(&repeated, 34) && !controlled_notice(&repeated, 35));
    assert!(snapshot(&mut sql) == after);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-return");
    let returned = client.exchange(42, &[]);
    controlled_reply(&returned, 42, true);
    assert!(controlled_view(&returned, 23) == origin);
    let physical = snapshot(&mut sql);
    let now = story_role(&physical);
    let mut bag = story_assets(&settled);
    controlled_bag_add(&mut bag, item, 1);
    assert!(
        story_assets(&now) == bag
            && controlled_wallet(&now, "gold") == controlled_wallet(&settled, "gold") + gold
    );
    assert!(
        now.effective_experience().unwrap() == settled.effective_experience().unwrap()
            && controlled_revision(&physical) == controlled_revision(&after) + 1
    );
    observed.card_and_return(&now);
    controlled_reselect(&mut client, &mut sql, &observed);
    println!("NATIVE_CONTROLLED_3149_CASE controlled-hand-in");
    let before = snapshot(&mut sql);
    let role = story_role(&before);
    controlled_reply(&client.exchange(34, &controlled_quest(34)), 34, true);
    let after = snapshot(&mut sql);
    let finished = story_role(&after);
    assert!(controlled_revision(&after) == controlled_revision(&before) + 1);
    assert!(
        finished.effective_experience().unwrap()
            == role.effective_experience().unwrap()
                + source["QuestHandInExperience"].as_u64().unwrap()
    );
    let mut expected_bag = story_assets(&role);
    let reward: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/quest-complete-rewards.json"
    ))
    .unwrap();
    let fixed = reward["Quests"]["3149"]["Fix"]
        .as_array()
        .expect("original source ordinary reward directory");
    let mut count = 0;
    let mut stacks = 0;
    for item in fixed {
        let (item_id, quantity, job, grow) = (
            item[0].as_i64().unwrap(),
            item[1].as_i64().unwrap(),
            item[2].as_i64().unwrap(),
            item[3].as_i64().unwrap(),
        );
        if item_id > 0 && quantity > 0 && (job < 0 || job == 9) && grow <= 0 {
            controlled_bag_add(&mut expected_bag, item_id as u32, quantity as u32);
            count += quantity;
            stacks += 1;
        }
    }
    assert!(stacks == 6 && count == 6 && story_assets(&finished) == expected_bag);
    assert!(controlled_wallet(&finished, "gold") == controlled_wallet(&role, "gold"));
    observed.handed_in(&finished);
    controlled_reply(&client.exchange(34, &controlled_quest(34)), 34, false);
    assert!(snapshot(&mut sql) == after);
    controlled_reselect(&mut client, &mut sql, &observed);
    let last = story_role(&snapshot(&mut sql));
    assert!(last.level == source["FinalLevel"].as_u64().unwrap() as u8);
    assert!(
        last.effective_experience().unwrap() == source["FinalExperience"].as_u64().unwrap()
            && controlled_fatigue(&last, clock.as_ref()) == 155
    );
    assert!(
        story_assets(&last) == story_assets(&finished)
            && controlled_wallet(&last, "gold") == controlled_wallet(&finished, "gold")
    );
    assert!(
        dof100_native_host::quests::NativeQuestCatalog::pinned()
            .unwrap()
            .available(
                &last,
                &dof100_native_host::quests::QuestEnvironment {
                    visible_events: &std::collections::BTreeSet::new(),
                    sanctuary_week: -1
                }
            )
            .unwrap()
            .contains(&3150)
    );
    if accept_next {
        // Continue only after the existing genuine native 3149 hand-in
        // and final reselect, never by reconstructing the current receipts.
        let before = snapshot(&mut sql);
        assert!(story_role(&before) == last);
        let mut request = controlled_quest(31);
        request[2..4].copy_from_slice(&3150u16.to_le_bytes());
        println!("NATIVE_CONTROLLED_3150_CASE accept");
        controlled_reply(&client.exchange(31, &request), 31, true);
        let after = snapshot(&mut sql);
        let accepted = story_role(&after);
        assert!(controlled_revision(&after) == controlled_revision(&before) + 1);
        controlled_unchanged_other(&before, &after);
        observed.next_accepted(&accepted);
        let mut expected = last.state().unwrap();
        expected["accepted_quests"] = json!([3150]);
        assert!(
            accepted.state().unwrap() == expected,
            "only original ordinary acceptance"
        );
        assert!(accepted.id == last.id && accepted.level == last.level && accepted.job == last.job);
        println!("NATIVE_CONTROLLED_3150_CASE accepted");
        println!("NATIVE_CONTROLLED_3150_CASE repeat-accept");
        controlled_reply(&client.exchange(31, &request), 31, true);
        assert!(
            snapshot(&mut sql) == after,
            "duplicate acceptance is non-writing"
        );
        println!("NATIVE_CONTROLLED_3150_CASE reselect-list");
        assert!(
            client
                .exchange(7, &[])
                .iter()
                .any(|f| f[0] == 1 && op(f) == 7)
        );
        println!("NATIVE_CONTROLLED_3150_CASE reselect-role");
        controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
        let reselected_snapshot = snapshot(&mut sql);
        let reselected = story_role(&reselected_snapshot);
        observed.next_accepted(&reselected);
        let accepted_globals: Value =
            serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
        let reselected_globals: Value =
            serde_json::from_str(reselected_snapshot["Globals"].as_str().unwrap()).unwrap();
        assert!(
            accepted_globals["AccountCera"][&accepted.account_id]
                == reselected_globals["AccountCera"][&accepted.account_id],
            "current owner account wallet preserved"
        );
        assert!(
            reselected.effective_experience().unwrap() == accepted.effective_experience().unwrap()
                && controlled_fatigue(&reselected, clock.as_ref())
                    == controlled_fatigue(&accepted, clock.as_ref())
                && story_assets(&reselected) == story_assets(&accepted)
                && controlled_wallet(&reselected, "gold") == controlled_wallet(&accepted, "gold")
                && controlled_wallet(&reselected, "cera") == controlled_wallet(&accepted, "cera")
        );
        println!(
            "NATIVE_CONTROLLED_3150_ACCEPT_RESELECT_PASS prior3149=actual accepted=1 duplicate-zero=1 reselect=1 controlled-prior=true"
        );
        if enter_next {
            // Only use the actual original same-run directory captured by
            // the explicit directory source mode. No base dungeon 8 room
            // or current receipt is manufactured or reused as an entry.
            observe_next3150_entry(
                &aggregate["Next3150"],
                &mut client,
                &mut sql,
                clock.as_ref(),
                &observed,
                adjacent,
                one_event,
            );
        }
    }
    drop(client);
    game.stop();
    println!(
        "NATIVE_CONTROLLED_3149_PASS rooms=6 kills=31 pickups={pickups} clear=1 ready=1 settled=1 card=1 handin=1 controlled-prior=true"
    );
}

fn observe_next3150_entry(
    source: &Value,
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    observed: &Controlled3149Observation,
    adjacent: bool,
    one_event: bool,
) {
    use sha2::{Digest, Sha256};
    let whole_cell = source["WholeCell"].is_object();
    let middle_cells = source["MiddleCells"].is_object();
    let terminal = source["Terminal"].is_object();
    let directory = &source["Directory"];
    let cleanup = &source["Cleanup"];
    let first_return = &source["FirstReturn"];
    if !terminal {
        assert!(
            first_return["FirstLoadZero"] == 1
                && first_return["IncompleteReturn"] == 1
                && first_return["RestSeconds"] == 600
                && first_return["NoReward"] == true
                && first_return["ReturnRevisionDelta"] == 1
                && first_return["PaidFatiguePreserved"] == true
        );
        assert!(
            cleanup["RosterReturn"] == 1
                && cleanup["Reselect"] == 1
                && cleanup["PaidFatiguePreserved"] == true
                && cleanup["NoReward"] == true
        );
    } else {
        assert!(source["FirstLoadOps"].is_array());
    }
    let static_directory: Value =
        serde_json::from_str(include_str!("support/story3150-static-room-directory.json")).unwrap();
    assert!(static_directory["SourceCommit"] == "fd72e69992bcdf9cf46257469944832420df8a28");
    assert!(
        directory["SourceCommit"] == static_directory["SourceCommit"]
            && directory["Quest"] == 3150
            && directory["Dungeon"] == 8
            && directory["First"] == 76171
            && directory["ActualEntryMatch"] == true
    );
    assert!(source["WrongGateZero"] == 1 && source["FreshEntry"] == 1 && source["EntryDebit"] == 1);
    fn canonical_sha(value: &Value) -> bool {
        value.as_str().is_some_and(|v| {
            v.len() == 64
                && v.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    }
    assert!(
        directory["Body28Length"].as_u64().is_some_and(|n| n > 9)
            && canonical_sha(&directory["Body28Sha256"])
    );
    let maps = directory["Maps"].as_array().unwrap();
    let static_maps = static_directory["Maps"].as_array().unwrap();
    assert!(maps.len() == 6 && static_maps.len() == 6);
    for (actual, raw) in maps.iter().zip(static_maps) {
        let rows = raw["Room"]["Monsters"].as_array().unwrap().len();
        assert!(raw["Room"]["Id"] == actual["Map"] && actual["Body29Length"] == 23 + 22 * rows);
        assert!(
            actual["Rows"] == rows
                && actual["Enemies"] == raw["Room"]["Enemies"].as_array().unwrap().len()
                && canonical_sha(&actual["Body29Sha256"])
        );
    }
    assert!(maps[0]["Map"] == 76171 && maps[0]["Rows"] == 2 && maps[0]["Enemies"] == 0);
    let mut selection = vec![0; 25];
    selection[..4].copy_from_slice(&8u32.to_le_bytes());
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE wrong-gate");
    assert!(controlled_notice(
        &client.exchange(36, &controlled_area(0)),
        23
    ));
    let before_wrong = snapshot(sql);
    controlled_reply(&client.exchange(16, &selection), 16, false);
    assert!(snapshot(sql) == before_wrong);
    observed.next_accepted(&story_role(&before_wrong));
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE original-gate");
    let gate = client.exchange(36, &controlled_area(2));
    let origin = controlled_view(&gate, 23);
    controlled_reply(&client.exchange(15, &[]), 15, true);
    let before = snapshot(sql);
    let prior = story_role(&before);
    observed.next_accepted(&prior);
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE fresh-entry");
    let entered = client.exchange(16, &selection);
    controlled_reply(&entered, 16, true);
    let info = controlled_view(&entered, 28);
    assert!(
        directory["Body28Length"] == info.len()
            && info[7..10] == [1, 3, 2]
            && directory["Body28Sha256"] == format!("{:x}", Sha256::digest(&info)),
        "original story directory selector"
    );
    let first = controlled_view(&entered, 29);
    assert!(
        maps[0]["Body29Length"] == first.len()
            && first.len() >= 23
            && u32::from_le_bytes(first[14..18].try_into().unwrap()) == 76171
            && maps[0]["Body29Sha256"] == format!("{:x}", Sha256::digest(&first)),
        "original first room serializer body"
    );
    let mut after = snapshot(sql);
    let mut current = story_role(&after);
    observed.next_accepted(&current);
    assert!(controlled_revision(&after) == controlled_revision(&before) + 1);
    controlled_unchanged_other(&before, &after);
    assert!(
        current.effective_experience().unwrap() == prior.effective_experience().unwrap()
            && controlled_fatigue(&current, clock) == controlled_fatigue(&prior, clock) - 1
            && story_assets(&current) == story_assets(&prior)
            && controlled_wallet(&current, "gold") == controlled_wallet(&prior, "gold")
            && controlled_wallet(&current, "cera") == controlled_wallet(&prior, "cera")
    );
    fn require_order(label: &str, frames: &[Vec<u8>], expected: &Value) {
        let actual = frames
            .iter()
            .map(|f| [u16::from(f[0]), op(f)])
            .collect::<Vec<_>>();
        let expected: Vec<[u16; 2]> = serde_json::from_value(expected.clone()).unwrap();
        if actual != expected {
            let index = actual
                .iter()
                .zip(&expected)
                .position(|(a, b)| a != b)
                .unwrap_or(actual.len().min(expected.len()));
            let a = actual.get(index).copied().unwrap_or([255, 0]);
            let e = expected.get(index).copied().unwrap_or([255, 0]);
            println!(
                "NATIVE_CONTROLLED_3150_ORDER_MISMATCH phase={label} expected-count={} actual-count={} index={index} expected-class={} expected-op={} actual-class={} actual-op={}",
                expected.len(),
                actual.len(),
                e[0],
                e[1],
                a[0],
                a[1]
            );
        }
        assert!(actual == expected, "actual source response order");
    }
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE first-load");
    let loaded = client.exchange(37, &[]);
    controlled_reply(&loaded, 37, true);
    require_order(
        "first-load",
        &loaded,
        if terminal {
            &source["FirstLoadOps"]
        } else {
            &first_return["LoadOps"]
        },
    );
    assert!(
        !controlled_notice(&loaded, 31)
            && !controlled_notice(&loaded, 34)
            && !controlled_notice(&loaded, 35)
    );
    assert!(snapshot(sql) == after);
    // Unsupported downstream commands are only safety-rejections here.
    // Do not create a target kill, pickup, movement or settlement authority.
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE unrelated-reject");
    let mut move_body = vec![0; 64];
    // The formerly unsupported first-to-second edge is now separately
    // proven. Preserve a genuine unsupported nonadjacent room rejection.
    move_body[0] = 1;
    move_body[1] = 1;
    let rejected = client.exchange(45, &move_body);
    controlled_reply(&rejected, 45, false);
    if adjacent {
        require_order("nonadjacent", &rejected, &source["Adjacent"]["RejectOps"]);
    }
    controlled_reply(&client.exchange(39, &[]), 39, false);
    controlled_reply(&client.exchange(43, &[]), 43, false);
    assert!(snapshot(sql) == after);

    // Existing local source fixture's ordinary C18 skill payment shape.
    // This is a negative request in the disposable current visit: do not
    // seed cubes, change eligibility or construct a paid-skill receipt.
    fn varint(out: &mut Vec<u8>, mut value: u32) {
        while value >= 128 {
            out.push((value as u8 & 127) | 128);
            value >>= 7;
        }
        out.push(value as u8);
    }
    fn field(out: &mut Vec<u8>, tag: u8, value: u32) {
        out.push(tag << 3);
        varint(out, value);
    }
    let mut proto = Vec::new();
    field(&mut proto, 2, 0);
    let mut line = Vec::new();
    for (tag, value) in [(1, 2), (2, 367), (3, 3037), (4, 1)] {
        field(&mut line, tag, value);
    }
    proto.push(26);
    varint(&mut proto, u32::try_from(line.len()).unwrap());
    proto.extend(line);
    field(&mut proto, 4, 0);
    let mut payment = u32::try_from(proto.len()).unwrap().to_le_bytes().to_vec();
    payment.extend(proto);
    payment.push(0);
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE cube-skill-reject");
    let denied = client.exchange(18, &payment);
    assert!(
        denied
            .iter()
            .any(|f| f[0] == 1 && op(f) == 18 && f[16..] == [0, 20, 0])
    );
    assert!(
        !controlled_notice(&denied, 13)
            && !controlled_notice(&denied, 14)
            && snapshot(sql) == after
    );
    // A normally shaped skill report references an existing learned skill
    // when the selected source-shaped row has one, never a seeded skill.
    let mut skill = [0u8; 11];
    if let Some(id) = current.state().unwrap()["skills"]
        .as_array()
        .and_then(|skills| {
            skills.iter().find_map(|s| {
                let id = u16::try_from(s[0].as_u64()?).ok()?;
                (id > 0 && s[1].as_u64()? > 0).then_some(id)
            })
        })
    {
        skill[1..3].copy_from_slice(&id.to_le_bytes());
    }
    let denied = client.exchange(38, &skill);
    assert!(
        denied
            .iter()
            .any(|f| f[0] == 1 && op(f) == 38 && f[16..] == [0, 20, 0])
    );
    assert!(
        !controlled_notice(&denied, 561)
            && !controlled_notice(&denied, 14)
            && snapshot(sql) == after
    );
    if adjacent {
        // Client.exchange removes the C637 barrier; exactly one uncompressed
        // failed C45 reply and no unrelated notices may remain.
        fn require_move_rejection(frames: &[Vec<u8>]) {
            assert!(
                frames.len() == 1
                    && frames[0][0] == 1
                    && op(&frames[0]) == 45
                    && frames[0][15] == 0
                    && frames[0][16..] == [0, 20, 0],
                "exact unsupported movement rejection"
            );
        }
        let next = &source["Adjacent"];
        assert!(
            next["NonadjacentZero"] == 1
                && next["NextCell"] == 76172
                && next["NextEnemies"] == 5
                && next["MoveZero"] == 1
                && next["SecondLoadZero"] == 1
        );
        println!("NATIVE_CONTROLLED_3150_ENTRY_CASE adjacent");
        move_body[0] = 0;
        for malformed in [
            move_body[..63].to_vec(),
            {
                let mut wrong_mode = move_body.clone();
                wrong_mode[10] = 1;
                wrong_mode
            },
            {
                let mut unsupported_length = move_body.clone();
                unsupported_length.resize(100, 0);
                unsupported_length
            },
        ] {
            require_move_rejection(&client.exchange(45, &malformed));
            assert!(snapshot(sql) == after);
        }
        let moved = client.exchange(45, &move_body);
        controlled_reply(&moved, 45, true);
        require_order("adjacent", &moved, &next["MoveOps"]);
        let body = controlled_view(&moved, 29);
        assert!(
            next["Body29Length"] == body.len()
                && body.len() == 133
                && u32::from_le_bytes(body[14..18].try_into().unwrap()) == 76172
                && next["Body29Sha256"] == format!("{:x}", Sha256::digest(&body))
        );
        assert!(snapshot(sql) == after);
        // Repeating C45 before actual second C37 cannot create a new
        // transition or change physical state.
        require_move_rejection(&client.exchange(45, &move_body));
        assert!(snapshot(sql) == after);
        println!("NATIVE_CONTROLLED_3150_ENTRY_CASE second-load");
        let second = client.exchange(37, &[]);
        controlled_reply(&second, 37, true);
        require_order("second-load", &second, &next["SecondLoadOps"]);
        assert!(
            !controlled_notice(&second, 31)
                && !controlled_notice(&second, 34)
                && !controlled_notice(&second, 35)
                && snapshot(sql) == after
        );
        println!("NATIVE_CONTROLLED_3150_ENTRY_CASE second-unrelated-reject");
        require_move_rejection(&client.exchange(45, &move_body));
        let mut unsupported = vec![0; 64];
        require_move_rejection(&client.exchange(45, &unsupported));
        unsupported[0] = 1;
        // Source #531 now admits the adjacent third cell (1,1);
        // the still-unproven nonadjacent fourth (1,2) remains denied.
        unsupported[1] = 2;
        require_move_rejection(&client.exchange(45, &unsupported));
        controlled_reply(&client.exchange(39, &[]), 39, false);
        controlled_reply(&client.exchange(43, &[]), 43, false);
        assert!(snapshot(sql) == after);
        if one_event {
            let one = &source["OneEvent"];
            let effects = &source["Effects"];
            assert!(
                one["ActualEvent"] == 1
                    && one["DuplicateZero"] == 1
                    && one["NoClear"] == true
                    && one["NoPickup"] == true
                    && one["NoSettlement"] == true
                    && effects["ExactCharacterProjection"] == true
                    && effects["GlobalsUnchanged"] == true
                    && effects["DocumentsUnchanged"] == true
                    && effects["AccountsUnchanged"] == true
                    && effects["Provider"]["PureRuleTableEqual"] == true
                    && effects["Provider"]["StaticMaterialTableEqual"] == true
                    && effects["Provider"]["StaticItemMetadataEqual"] == true
                    && effects["Provider"]["ExtraProviderZero"] == true
                    && effects["Provider"]["ModifiersDisabled"] == true
                    && effects["GroundWireExact"] == true
                    && effects["DuplicateGroundWireExact"] == true
                    && effects["AdventureProgressOnly"] == true
            );
            // The actual source current room already returned its original
            // N29; derive this event's only supported actor from that proof.
            let actor =
                u16::try_from(static_maps[1]["Room"]["Monsters"][0][0].as_u64().unwrap()).unwrap();
            assert_eq!(actor, 404);
            let mut event = [0u8; 38];
            event[..4].copy_from_slice(&u32::from(actor).to_le_bytes());
            let mut malformed = event;
            malformed[37] = 1;
            controlled_reply(&client.exchange(39, &malformed), 39, false);
            let mut other = event;
            // 405..408 are now valid current second-room actors (#531).
            // 409 belongs to the next cell, never the current room.
            other[..4].copy_from_slice(&409u32.to_le_bytes());
            controlled_reply(&client.exchange(39, &other), 39, false);
            assert!(snapshot(sql) == after);
            println!("NATIVE_CONTROLLED_3150_ENTRY_CASE one-event");
            let hit = client.exchange(39, &event);
            let after_event = snapshot(sql);
            let updated = story_role(&after_event);
            observed.next_accepted(&updated);
            controlled_unchanged_other(&after, &after_event);
            assert_eq!(after_event["Characters"].as_array().unwrap().len(), 1);
            let total = current.effective_experience().unwrap() + one["ExpDelta"].as_u64().unwrap();
            assert!(
                updated.effective_experience().unwrap() == total
                    && controlled_fatigue(&updated, clock) == controlled_fatigue(&current, clock)
                    && story_assets(&updated) == story_assets(&current)
                    && controlled_wallet(&updated, "gold") == controlled_wallet(&current, "gold")
                    && controlled_wallet(&updated, "cera") == controlled_wallet(&current, "cera")
            );
            let level = dof100_domain::native_level_progression::level_for_experience(total);
            let projected = dof100_native_host::premium_reconcile::grant_growth_experience(
                &current, total, level,
            )
            .unwrap();
            let mut expect = projected.state().unwrap();
            let actual = updated.state().unwrap();
            let old_dur = expect["durability"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            let new_dur = actual["durability"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            let changed = old_dur
                .keys()
                .chain(new_dur.keys())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .filter(|k| old_dur.get(*k) != new_dur.get(*k))
                .collect::<Vec<_>>();
            for key in &changed {
                let part = key.parse::<i32>().unwrap() - 65536;
                assert!(matches!(part, 11 | 12..=16 | 25));
                let value = new_dur[*key].as_i64().unwrap();
                assert!(value > 0);
                if let Some(before) = old_dur.get(*key).and_then(Value::as_i64) {
                    assert_eq!(value, before - 1);
                }
            }
            assert!(
                changed.len() <= 3
                    && changed
                        .iter()
                        .filter(|k| matches!(k.parse::<i32>().unwrap() - 65536, 12..=16))
                        .count()
                        <= 1
            );
            if !changed.is_empty() {
                expect["durability"] = actual["durability"].clone();
            }
            assert!(
                expect == actual
                    && updated.level == level
                    && controlled_revision(&after_event)
                        == controlled_revision(&after)
                            + i64::from(projected != current)
                            + i64::from(!changed.is_empty())
            );
            assert_eq!(
                effects["LevelChanged"],
                json!(current.level != updated.level)
            );
            assert_eq!(
                effects["SkillChanged"],
                json!(current.state().unwrap()["skills"] != actual["skills"])
            );
            assert_eq!(
                effects["SpChanged"],
                json!(current.state().unwrap()["sp_spent"] != actual["sp_spent"])
            );
            assert_eq!(
                effects["ExpertChanged"],
                json!(current.state().unwrap()["expert_job"] != actual["expert_job"])
            );
            // Independent server-owned wear draws may legitimately differ.
            // Compare every other source frame in original order, and
            // account for each actual source-shaped native wear response.
            let core = hit
                .iter()
                .filter(|f| !(f[0] == 0 && op(f) == 14))
                .cloned()
                .collect::<Vec<_>>();
            let mut expected_ops = one["EventOps"].as_array().unwrap().clone();
            expected_ops.retain(|k| k != &json!([0, 14]));
            require_order("one-event", &core, &json!(expected_ops));
            assert_eq!(
                hit.iter().filter(|f| f[0] == 0 && op(f) == 14).count(),
                changed.len()
            );
            let exp = controlled_view(&hit, 37);
            let progress = controlled_view(&hit, 1337);
            assert!(effects["AdventureWireSha256"] == format!("{:x}", Sha256::digest(&progress)));
            assert_eq!(exp[0], updated.level);
            assert_eq!(u64::from_le_bytes(exp[1..9].try_into().unwrap()), total);
            let provider: Value = serde_json::from_str(include_str!(
                "../resources/native-entry/story3150-one-event-provider.json"
            ))
            .unwrap();
            assert_eq!(
                effects["Provider"]["ItemCount"],
                json!(provider["Items"].as_array().unwrap().len())
            );
            let ground = controlled_ground(&hit, actor);
            for (index, (key, item, count)) in ground.iter().enumerate() {
                assert_eq!(*key, 202000 + u32::try_from(index).unwrap());
                if *item == 0 {
                    let base = provider["Rules"]["Gold"][1].as_u64().unwrap();
                    let range = provider["Rules"]["Gold"][2].as_u64().unwrap();
                    assert!(
                        (base * (100 - range) / 100).max(1) <= u64::from(*count)
                            && u64::from(*count) <= (base * (100 + range) / 100).max(1)
                    );
                } else {
                    assert!(
                        *count == 1
                            && provider["Items"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|i| i["Item"] == *item)
                    );
                }
            }
            assert!(
                !controlled_notice(&hit, 31)
                    && !controlled_notice(&hit, 34)
                    && !controlled_notice(&hit, 35)
            );
            println!("NATIVE_CONTROLLED_3150_ENTRY_CASE one-event-duplicate");
            let duplicate = client.exchange(39, &event);
            require_order("one-event-duplicate", &duplicate, &one["DuplicateOps"]);
            assert!(
                controlled_ground(&duplicate, actor).is_empty() && snapshot(sql) == after_event
            );
            controlled_reply(&client.exchange(39, &other), 39, false);
            controlled_reply(&client.exchange(43, &[]), 43, false);
            require_move_rejection(&client.exchange(45, &unsupported));
            assert!(snapshot(sql) == after_event);
            current = updated;
            after = after_event;
            if whole_cell {
                let whole = &source["WholeCell"];
                assert!(
                    whole["SecondActualEvents"] == 5
                        && whole["SecondCellCleared"] == true
                        && whole["SourceFullClearRequired"] == false
                        && whole["NextMap"] == 76173
                        && whole["NextEnemies"] == 6
                        && whole["MoveZero"] == 1
                        && whole["LoadZero"] == 1
                );
                let remaining = whole["RemainingEvents"].as_array().unwrap();
                assert_eq!(remaining.len(), 4);
                let mut ground_count = ground.len();
                for (index, original) in remaining.iter().enumerate() {
                    println!(
                        "NATIVE_CONTROLLED_3150_ENTRY_CASE whole-cell-event-{}",
                        index + 2
                    );
                    let facts = &original["Effects"];
                    assert!(
                        original["Ordinal"] == index + 2
                            && facts["Provider"]["PureRuleTableEqual"] == true
                            && facts["Provider"]["StaticMaterialTableEqual"] == true
                            && facts["Provider"]["StaticItemMetadataEqual"] == true
                            && facts["Provider"]["ExtraProviderZero"] == true
                            && facts["Provider"]["ModifiersDisabled"] == true
                            && facts["ExactCharacterProjection"] == true
                            && facts["AccountsUnchanged"] == true
                            && facts["OtherRowsUnchanged"] == true
                            && facts["DocumentsUnchanged"] == true
                            && facts["GlobalsUnchanged"] == true
                            && facts["DurabilityChanges"] == 0
                            && facts["GroundWireExact"] == true
                            && facts["NoPickup"] == true
                            && facts["NoSettlement"] == true
                    );
                    // This isolated source proves exact ordinary progress-only;
                    // a different profile/challenge suffix must not silently
                    // be implemented through a generic post-dispatch path.
                    assert!(
                        facts["AdventureProgressOnly"] == true,
                        "source profile suffix outside scope"
                    );
                    let actor = u16::try_from(
                        static_maps[1]["Room"]["Enemies"][index + 1]
                            .as_u64()
                            .unwrap(),
                    )
                    .unwrap();
                    let mut body = [0u8; 38];
                    body[..4].copy_from_slice(&u32::from(actor).to_le_bytes());
                    let hit = client.exchange(39, &body);
                    require_order("whole-cell-event", &hit, &original["EventOps"]);
                    let physical = snapshot(sql);
                    let role = story_role(&physical);
                    observed.next_accepted(&role);
                    controlled_unchanged_other(&after, &physical);
                    let total = current.effective_experience().unwrap()
                        + original["ExpDelta"].as_u64().unwrap();
                    let level =
                        dof100_domain::native_level_progression::level_for_experience(total);
                    let projected = dof100_native_host::premium_reconcile::grant_growth_experience(
                        &current, total, level,
                    )
                    .unwrap();
                    assert!(
                        role == projected
                            && controlled_revision(&physical)
                                == controlled_revision(&after)
                                    + original["RevisionDelta"].as_i64().unwrap()
                            && role.effective_experience().unwrap() == total
                            && role.level == level
                            && controlled_fatigue(&role, clock)
                                == controlled_fatigue(&current, clock)
                            && story_assets(&role) == story_assets(&current)
                    );
                    let exp = controlled_view(&hit, 37);
                    assert_eq!(exp[0], role.level);
                    assert_eq!(u64::from_le_bytes(exp[1..9].try_into().unwrap()), total);
                    if facts["AdventureWireSha256"].is_null() {
                        assert!(!controlled_notice(&hit, 1337));
                    } else {
                        assert!(
                            facts["AdventureWireSha256"]
                                == format!("{:x}", Sha256::digest(controlled_view(&hit, 1337)))
                        );
                    }
                    let drops = controlled_ground(&hit, actor);
                    for (ordinal, (key, item, count)) in drops.iter().enumerate() {
                        assert_eq!(
                            *key,
                            202000 + u32::try_from(ground_count + ordinal).unwrap()
                        );
                        if *item == 0 {
                            let base = provider["Rules"]["Gold"][1].as_u64().unwrap();
                            let range = provider["Rules"]["Gold"][2].as_u64().unwrap();
                            assert!(
                                (base * (100 - range) / 100).max(1) <= u64::from(*count)
                                    && u64::from(*count) <= (base * (100 + range) / 100).max(1)
                            );
                        } else {
                            assert!(
                                *count == 1
                                    && provider["Items"]
                                        .as_array()
                                        .unwrap()
                                        .iter()
                                        .any(|i| i["Item"] == *item)
                            );
                        }
                    }
                    ground_count += drops.len();
                    assert!(
                        !controlled_notice(&hit, 14)
                            && !controlled_notice(&hit, 31)
                            && !controlled_notice(&hit, 34)
                            && !controlled_notice(&hit, 35)
                    );
                    // Original first event duplicate shape is the common
                    // source confirmed-actor replay for this same room.
                    let duplicate = client.exchange(39, &body);
                    require_order("whole-cell-duplicate", &duplicate, &one["DuplicateOps"]);
                    assert!(
                        controlled_ground(&duplicate, actor).is_empty()
                            && snapshot(sql) == physical
                    );
                    current = role;
                    after = physical;
                }
                println!("NATIVE_CONTROLLED_3150_ENTRY_CASE third-cell");
                let mut third_body = [0u8; 64];
                third_body[0] = 1;
                third_body[1] = 1;
                let moved = client.exchange(45, &third_body);
                controlled_reply(&moved, 45, true);
                require_order("third-cell", &moved, &whole["MoveOps"]);
                let map = controlled_view(&moved, 29);
                assert!(
                    whole["Body29Length"] == map.len()
                        && map.len() == 155
                        && u32::from_le_bytes(map[14..18].try_into().unwrap()) == 76173
                        && whole["Body29Sha256"] == format!("{:x}", Sha256::digest(&map))
                        && snapshot(sql) == after
                );
                require_move_rejection(&client.exchange(45, &third_body));
                println!("NATIVE_CONTROLLED_3150_ENTRY_CASE third-load");
                let loaded = client.exchange(37, &[]);
                controlled_reply(&loaded, 37, true);
                require_order("third-load", &loaded, &whole["LoadOps"]);
                assert!(
                    !controlled_notice(&loaded, 31)
                        && !controlled_notice(&loaded, 34)
                        && !controlled_notice(&loaded, 35)
                        && snapshot(sql) == after
                );
                // #538 admits third/fourth actors and the next adjacent
                // fourth cell. The fifth actor/nonadjacent cell are still
                // rejected from this actual current third room.
                let mut fifth_actor = event;
                fifth_actor[..4].copy_from_slice(&423u32.to_le_bytes());
                controlled_reply(&client.exchange(39, &fifth_actor), 39, false);
                controlled_reply(&client.exchange(39, &event), 39, false);
                controlled_reply(&client.exchange(43, &[]), 43, false);
                let mut nonadjacent = [0u8; 64];
                nonadjacent[0] = 2;
                nonadjacent[1] = 2;
                require_move_rejection(&client.exchange(45, &nonadjacent));
                assert!(snapshot(sql) == after);
                if middle_cells {
                    let middle = &source["MiddleCells"];
                    assert!(
                        middle["ActualEvents"] == 14
                            && middle["PriorActualEvents"] == 5
                            && middle["NextMap"] == 76175
                            && middle["NoSettlement"] == true
                            && middle["NoPickup"] == true
                    );
                    let cells = middle["Cells"].as_array().unwrap();
                    assert_eq!(cells.len(), 2);
                    for (room_index, cell) in cells.iter().enumerate() {
                        let source_index = room_index + 2;
                        let raw = &static_maps[source_index]["Room"];
                        let next_raw = &static_maps[source_index + 1]["Room"];
                        let sources = cell["Events"].as_array().unwrap();
                        let count = if room_index == 0 { 6 } else { 8 };
                        assert!(
                            cell["Map"] == raw["Id"]
                                && cell["ActualEvents"] == count
                                && sources.len() == count
                                && cell["SourceFullClearRequired"] == false
                                && cell["NextMap"] == next_raw["Id"]
                                && cell["MoveZero"] == 1
                                && cell["LoadZero"] == 1
                        );
                        for (index, original) in sources.iter().enumerate() {
                            println!(
                                "NATIVE_CONTROLLED_3150_ENTRY_CASE middle-cell-{}-{}",
                                source_index + 1,
                                index + 1
                            );
                            let facts = &original["Effects"];
                            assert!(
                                original["Ordinal"] == index + 1
                                    && facts["Provider"]["Map"] == raw["Id"]
                                    && facts["Provider"]["PureRuleTableEqual"] == true
                                    && facts["Provider"]["StaticMaterialTableEqual"] == true
                                    && facts["Provider"]["StaticItemMetadataEqual"] == true
                                    && facts["Provider"]["ExtraProviderZero"] == true
                                    && facts["Provider"]["ModifiersDisabled"] == true
                                    && facts["Provider"]["RulesSha256"]
                                        == effects["Provider"]["RulesSha256"]
                                    && facts["ExactCharacterProjection"] == true
                                    && facts["AccountsUnchanged"] == true
                                    && facts["OtherRowsUnchanged"] == true
                                    && facts["GlobalsUnchanged"] == true
                                    && facts["DocumentsUnchanged"] == true
                                    && facts["GroundWireExact"] == true
                                    && facts["NoPickup"] == true
                                    && facts["NoSettlement"] == true
                                    && (index == 0 || facts["DurabilityChanges"] == 0)
                            );
                            if facts["AdventureProgressOnly"] != true {
                                println!("NATIVE_CONTROLLED_3150_MIDDLE_PROGRESS_UNSUPPORTED");
                            }
                            assert!(
                                facts["AdventureProgressOnly"] == true,
                                "source profile suffix outside current ordinary scope"
                            );
                            let actor =
                                u16::try_from(raw["Enemies"][index].as_u64().unwrap()).unwrap();
                            let mut report = [0u8; 38];
                            report[..4].copy_from_slice(&u32::from(actor).to_le_bytes());
                            let hit = client.exchange(39, &report);
                            let physical = snapshot(sql);
                            let role = story_role(&physical);
                            observed.next_accepted(&role);
                            controlled_unchanged_other(&after, &physical);
                            let total = current.effective_experience().unwrap()
                                + original["ExpDelta"].as_u64().unwrap();
                            let level =
                                dof100_domain::native_level_progression::level_for_experience(
                                    total,
                                );
                            let projected =
                                dof100_native_host::premium_reconcile::grant_growth_experience(
                                    &current, total, level,
                                )
                                .unwrap();
                            let mut expected = projected.state().unwrap();
                            let actual = role.state().unwrap();
                            let old_dur = expected["durability"]
                                .as_object()
                                .cloned()
                                .unwrap_or_default();
                            let new_dur = actual["durability"]
                                .as_object()
                                .cloned()
                                .unwrap_or_default();
                            let changed = old_dur
                                .keys()
                                .chain(new_dur.keys())
                                .collect::<std::collections::BTreeSet<_>>()
                                .into_iter()
                                .filter(|k| old_dur.get(*k) != new_dur.get(*k))
                                .collect::<Vec<_>>();
                            // Independent original/native wear RNG is not
                            // forced equal. Only first actual event per room
                            // may wear: exact legal slot decrement and at most
                            // one armor slot, with actual physical stage delta.
                            assert!(
                                changed.len() <= 3
                                    && (index == 0 || changed.is_empty())
                                    && changed
                                        .iter()
                                        .filter(|k| matches!(
                                            k.parse::<i32>().unwrap() - 65536,
                                            12..=16
                                        ))
                                        .count()
                                        <= 1
                            );
                            for key in &changed {
                                let part = key.parse::<i32>().unwrap() - 65536;
                                assert!(matches!(part, 11 | 12..=16 | 25));
                                let value = new_dur[*key].as_i64().unwrap();
                                assert!(value > 0);
                                if let Some(before) = old_dur.get(*key).and_then(Value::as_i64) {
                                    assert_eq!(value, before - 1);
                                }
                            }
                            if !changed.is_empty() {
                                expected["durability"] = actual["durability"].clone();
                            }
                            let mut identity = projected.clone();
                            identity.state_json = role.state_json.clone();
                            assert!(
                                identity == role
                                    && expected == actual
                                    && controlled_revision(&physical)
                                        == controlled_revision(&after)
                                            + i64::from(projected != current)
                                            + i64::from(!changed.is_empty())
                                    && (index == 0
                                        || controlled_revision(&physical)
                                            == controlled_revision(&after)
                                                + original["RevisionDelta"].as_i64().unwrap())
                                    && role.effective_experience().unwrap() == total
                                    && role.level == level
                                    && controlled_fatigue(&role, clock)
                                        == controlled_fatigue(&current, clock)
                                    && story_assets(&role) == story_assets(&current)
                                    && controlled_wallet(&role, "gold")
                                        == controlled_wallet(&current, "gold")
                                    && controlled_wallet(&role, "cera")
                                        == controlled_wallet(&current, "cera")
                            );
                            assert_eq!(facts["LevelChanged"], json!(role.level != current.level));
                            assert_eq!(
                                facts["SkillChanged"],
                                json!(current.state().unwrap()["skills"] != actual["skills"])
                            );
                            assert_eq!(
                                facts["SpChanged"],
                                json!(current.state().unwrap()["sp_spent"] != actual["sp_spent"])
                            );
                            assert_eq!(
                                facts["ExpertChanged"],
                                json!(
                                    current.state().unwrap()["expert_job"] != actual["expert_job"]
                                )
                            );
                            let core = hit
                                .iter()
                                .filter(|f| !(f[0] == 0 && op(f) == 14))
                                .cloned()
                                .collect::<Vec<_>>();
                            let mut expected_ops = original["EventOps"].as_array().unwrap().clone();
                            expected_ops.retain(|k| k != &json!([0, 14]));
                            require_order("middle-cell-event", &core, &json!(expected_ops));
                            assert_eq!(
                                hit.iter().filter(|f| f[0] == 0 && op(f) == 14).count(),
                                changed.len()
                            );
                            let exp = controlled_view(&hit, 37);
                            assert_eq!(exp[0], role.level);
                            assert_eq!(u64::from_le_bytes(exp[1..9].try_into().unwrap()), total);
                            if facts["AdventureWireSha256"].is_null() {
                                assert!(!controlled_notice(&hit, 1337));
                            } else {
                                assert!(
                                    facts["AdventureWireSha256"]
                                        == format!(
                                            "{:x}",
                                            Sha256::digest(controlled_view(&hit, 1337))
                                        )
                                );
                            }
                            let drops = controlled_ground(&hit, actor);
                            for (ordinal, (key, item, count)) in drops.iter().enumerate() {
                                assert_eq!(
                                    *key,
                                    202000 + u32::try_from(ground_count + ordinal).unwrap()
                                );
                                if *item == 0 {
                                    let base = provider["Rules"]["Gold"][1].as_u64().unwrap();
                                    let range = provider["Rules"]["Gold"][2].as_u64().unwrap();
                                    assert!(
                                        (base * (100 - range) / 100).max(1) <= u64::from(*count)
                                            && u64::from(*count)
                                                <= (base * (100 + range) / 100).max(1)
                                    );
                                } else {
                                    assert!(
                                        *count == 1
                                            && provider["Items"]
                                                .as_array()
                                                .unwrap()
                                                .iter()
                                                .any(|r| r["Item"] == *item)
                                    );
                                }
                            }
                            ground_count += drops.len();
                            assert!(
                                !controlled_notice(&hit, 31)
                                    && !controlled_notice(&hit, 34)
                                    && !controlled_notice(&hit, 35)
                            );
                            if index + 1 == count {
                                let duplicate = client.exchange(39, &report);
                                require_order(
                                    "middle-cell-duplicate",
                                    &duplicate,
                                    &one["DuplicateOps"],
                                );
                                assert!(
                                    controlled_ground(&duplicate, actor).is_empty()
                                        && snapshot(sql) == physical
                                );
                            }
                            current = role;
                            after = physical;
                        }
                        println!(
                            "NATIVE_CONTROLLED_3150_ENTRY_CASE middle-move-{}",
                            source_index + 2
                        );
                        let mut move_next = [0u8; 64];
                        move_next[0] = u8::try_from(next_raw["X"].as_u64().unwrap()).unwrap();
                        move_next[1] = u8::try_from(next_raw["Y"].as_u64().unwrap()).unwrap();
                        let moved = client.exchange(45, &move_next);
                        controlled_reply(&moved, 45, true);
                        require_order("middle-move", &moved, &cell["MoveOps"]);
                        let map = controlled_view(&moved, 29);
                        assert!(
                            cell["Body29Length"] == map.len()
                                && map.len()
                                    == 23 + 22 * next_raw["Monsters"].as_array().unwrap().len()
                                && u32::from_le_bytes(map[14..18].try_into().unwrap())
                                    == u32::try_from(next_raw["Id"].as_u64().unwrap()).unwrap()
                                && cell["Body29Sha256"] == format!("{:x}", Sha256::digest(&map))
                                && snapshot(sql) == after
                        );
                        require_move_rejection(&client.exchange(45, &move_next));
                        println!(
                            "NATIVE_CONTROLLED_3150_ENTRY_CASE middle-load-{}",
                            source_index + 2
                        );
                        let loaded = client.exchange(37, &[]);
                        controlled_reply(&loaded, 37, true);
                        require_order("middle-load", &loaded, &cell["LoadOps"]);
                        assert!(
                            !controlled_notice(&loaded, 31)
                                && !controlled_notice(&loaded, 34)
                                && !controlled_notice(&loaded, 35)
                                && snapshot(sql) == after
                        );
                    }
                    if terminal {
                        observe3150_terminal_recovery(
                            client,
                            sql,
                            TerminalEvidence {
                                source,
                                clock,
                                after,
                                current,
                                ground_count,
                                origin: &origin,
                                static_maps,
                                provider: &provider,
                                require_order,
                            },
                        );
                        return;
                    }
                    // This historical source case ends at fifth presentation;
                    // preserve invalid cross-room actor and nonadjacent checks,
                    // not the former intentionally unsupported valid next edge.
                    controlled_reply(&client.exchange(39, &event), 39, false);
                    controlled_reply(&client.exchange(43, &[]), 43, false);
                    let reverse = [0u8; 64];
                    require_move_rejection(&client.exchange(45, &reverse));
                    assert!(snapshot(sql) == after);
                }
            }
        }
    }
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE incomplete-return");
    let returned = client.exchange(42, &[]);
    controlled_reply(&returned, 42, true);
    require_order("incomplete-return", &returned, &first_return["ReturnOps"]);
    assert!(controlled_view(&returned, 23) == origin);
    assert!(
        !controlled_notice(&returned, 31)
            && !controlled_notice(&returned, 34)
            && !controlled_notice(&returned, 35)
    );
    let returned_snapshot = snapshot(sql);
    let returned_row = story_role(&returned_snapshot);
    observed.next_accepted(&returned_row);
    let mut expected_rest = current.state().unwrap();
    expected_rest["town_rest_seconds"] = json!(600);
    assert!(
        returned_row.state().unwrap() == expected_rest
            && controlled_revision(&returned_snapshot) == controlled_revision(&after) + 1
            && controlled_fatigue(&returned_row, clock) == controlled_fatigue(&current, clock)
    );
    controlled_unchanged_other(&after, &returned_snapshot);
    // Source C7/C4 already proved safe after the ordinary incomplete return.
    // Paid fatigue and recovery state are retained; no rewards.

    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE roster-return");
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
    );
    let listed = story_role(&snapshot(sql));
    observed.next_accepted(&listed);
    assert!(
        controlled_fatigue(&listed, clock) == controlled_fatigue(&current, clock)
            && dof100_native_host::town_rest::rest_seconds(&listed).unwrap() == 600
    );
    println!("NATIVE_CONTROLLED_3150_ENTRY_CASE cleanup-reselect");
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    let restored = story_role(&snapshot(sql));
    observed.next_accepted(&restored);
    assert!(
        controlled_fatigue(&restored, clock) == controlled_fatigue(&current, clock)
            && dof100_native_host::town_rest::rest_seconds(&restored).unwrap() == 600
            && restored.effective_experience().unwrap() == current.effective_experience().unwrap()
            && story_assets(&restored) == story_assets(&current)
            && controlled_wallet(&restored, "gold") == controlled_wallet(&current, "gold")
            && controlled_wallet(&restored, "cera") == controlled_wallet(&current, "cera")
    );
    if middle_cells {
        println!(
            "NATIVE_CONTROLLED_3150_MIDDLE_CELLS_PASS middle-events=14 prior-events=5 next-map=76175 physical-exact=1 move-zero=2 load-zero=2 no-settlement=1 incomplete-return=1 rest=600"
        );
    }
    if one_event {
        // A genuine prior event has already completed and returned. Its
        // original report cannot establish another event in the reselected
        // town phase, nor resurrect a cleared connection-local observation.
        let phase_snapshot = snapshot(sql);
        let mut prior_event = [0u8; 38];
        prior_event[..4].copy_from_slice(&404u32.to_le_bytes());
        let stale = client.exchange(39, &prior_event);
        assert!(
            !controlled_notice(&stale, 37)
                && !controlled_notice(&stale, 38)
                && snapshot(sql) == phase_snapshot
        );
        if whole_cell {
            println!(
                "NATIVE_CONTROLLED_3150_WHOLE_CELL_PASS second-events=5 next-map=76173 physical-exact=1 move-zero=1 load-zero=1 no-settlement=1 incomplete-return=1 rest=600"
            );
        }
        println!(
            "NATIVE_CONTROLLED_3150_ONE_EVENT_PASS provider-equal=1 physical-exact=1 duplicate-zero=1 no-clear=1 no-pickup=1 no-settlement=1 incomplete-return=1 rest=600"
        );
    } else if adjacent {
        println!(
            "NATIVE_CONTROLLED_3150_ADJACENT_PASS first-load-zero=1 nonadjacent-zero=1 next-cell=76172 next-enemies=5 move-zero=1 second-load-zero=1 incomplete-return=1 rest=600 no-reward=1"
        );
    } else {
        println!(
            "NATIVE_CONTROLLED_3150_ENTRY_PASS prior3149=actual accepted=1 wrong-gate-zero=1 fresh-entry=1 first-map=76171 first-actors=2 first-enemies=0 first-load-zero=1 incomplete-return=1 rest=600 roster-return=1 reselect=1 no-reward=1"
        );
    }
}

struct TerminalEvidence<'a> {
    source: &'a Value,
    clock: &'a SystemHostClock,
    after: Value,
    current: CharacterRecord,
    ground_count: usize,
    origin: &'a [u8],
    static_maps: &'a [Value],
    provider: &'a Value,
    require_order: fn(&str, &[Vec<u8>], &Value),
}

fn observe3150_terminal_recovery(
    client: &mut Client,
    sql: &mut Conn,
    evidence: TerminalEvidence<'_>,
) {
    use sha2::{Digest, Sha256};
    let TerminalEvidence {
        source,
        clock,
        mut after,
        mut current,
        mut ground_count,
        origin,
        static_maps,
        provider,
        require_order,
    } = evidence;
    let terminal = &source["Terminal"];
    assert!(
        terminal["PriorActualEvents"] == 19
            && terminal["ActualEvents"] == 7
            && terminal["CurrentMap"] == 76176
            && terminal["Ready"] == 1
            && terminal["Clear"] == 1
            && terminal["SettlementPublished"] == false
            && terminal["NoPickup"] == true
            && terminal["NoCard"] == true
    );
    let initial = current.state().unwrap();
    let history = initial["dungeon_reward_receipts"].clone();
    let previous = initial["story_clear_entry"].as_i64().unwrap();
    let providers: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/story3150-terminal-providers.json"
    ))
    .unwrap();
    let cells = terminal["Cells"].as_array().unwrap();
    assert_eq!(cells.len(), 2);
    for (room_index, cell) in cells.iter().enumerate() {
        let source_index = room_index + 4;
        let raw = &static_maps[source_index]["Room"];
        let boss = room_index == 1;
        let records = cell["Events"].as_array().unwrap();
        let count = if boss { 1 } else { 6 };
        assert!(
            cell["Map"] == raw["Id"] && cell["ActualEvents"] == count && records.len() == count
        );
        for (index, original) in records.iter().enumerate() {
            println!(
                "NATIVE_CONTROLLED_3150_TERMINAL_CASE event-{}-{}",
                source_index + 1,
                index + 1
            );
            let actor = u16::try_from(raw["Enemies"][index].as_u64().unwrap()).unwrap();
            let placement = raw["Monsters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m[0] == actor)
                .unwrap();
            let code = placement[1].as_u64().unwrap();
            let level = placement[2].as_u64().unwrap();
            let kind = placement[3].as_u64().unwrap();
            let facts = &original["Effects"];
            let observed = &facts["Provider"];
            let (metadata, hash, book, independent) = match (actor, code, level, kind) {
                (426, 12, 14, 0) => (
                    &providers["Levels"][0],
                    "df12b7165dc1c0789672906b8062331a30b6e20d936d2ddd510525a80d99760b",
                    1,
                    0,
                ),
                (429, 62523, 15, 3) => (
                    &providers["Levels"][1],
                    "060b10c06cb303a0f9f2b7a419db20c2f608842583dfce4b4381abed45819ad6",
                    1,
                    1,
                ),
                _ => (
                    provider,
                    "060b10c06cb303a0f9f2b7a419db20c2f608842583dfce4b4381abed45819ad6",
                    0,
                    0,
                ),
            };
            assert!(
                original["Ordinal"] == index + 1
                    && observed["Map"] == raw["Id"]
                    && observed["Level"] == level
                    && observed["Grade"] == kind
                    && observed["RulesSha256"] == hash
                    && observed["PureRuleTableEqual"] == true
                    && observed["StaticMaterialTableEqual"] == true
                    && observed["StaticItemMetadataEqual"] == true
                    && observed["ItemCount"] == metadata["Items"].as_array().unwrap().len()
                    && observed["BookSources"] == book
                    && observed["IndependentSources"] == independent
                    && observed["ExtraProviderZero"] == (book == 0 && independent == 0)
                    && observed["ModifiersDisabled"] == true
                    && facts["TerminalReady"] == boss
                    && facts["ExactCharacterProjection"] == true
                    && facts["AccountsUnchanged"] == true
                    && facts["OtherRowsUnchanged"] == true
                    && facts["GlobalsUnchanged"] == true
                    && facts["DocumentsUnchanged"] == true
                    && facts["GroundWireExact"] == true
                    && facts["NoPickup"] == true
                    && facts["NoSettlement"] == true
                    && facts["AdventureProgressOnly"] == true
                    && (index == 0 || facts["DurabilityChanges"] == 0)
            );
            let mut report = [0u8; 38];
            report[..4].copy_from_slice(&u32::from(actor).to_le_bytes());
            let hit = client.exchange(39, &report);
            let physical = snapshot(sql);
            let role = story_role(&physical);
            controlled_unchanged_other(&after, &physical);
            let total =
                current.effective_experience().unwrap() + original["ExpDelta"].as_u64().unwrap();
            let new_level = dof100_domain::native_level_progression::level_for_experience(total);
            let projected = dof100_native_host::premium_reconcile::grant_growth_experience(
                &current, total, new_level,
            )
            .unwrap();
            let mut expected = projected.state().unwrap();
            let actual = role.state().unwrap();
            let old_dur = expected["durability"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            let new_dur = actual["durability"]
                .as_object()
                .cloned()
                .unwrap_or_default();
            let changed = old_dur
                .keys()
                .chain(new_dur.keys())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .filter(|k| old_dur.get(*k) != new_dur.get(*k))
                .collect::<Vec<_>>();
            assert!(
                changed.len() <= 3
                    && (index == 0 || changed.is_empty())
                    && changed
                        .iter()
                        .filter(|k| matches!(k.parse::<i32>().unwrap() - 65536, 12..=16))
                        .count()
                        <= 1
            );
            for key in &changed {
                let part = key.parse::<i32>().unwrap() - 65536;
                assert!(matches!(part, 11 | 12..=16 | 25));
                let value = new_dur[*key].as_i64().unwrap();
                assert!(value > 0);
                if let Some(before) = old_dur.get(*key).and_then(Value::as_i64) {
                    assert_eq!(value, before - 1);
                }
            }
            if !changed.is_empty() {
                expected["durability"] = actual["durability"].clone();
            }
            if boss {
                expected["wisdom_map_ready"] = json!({"3150":true});
            }
            let mut identity = projected.clone();
            identity.state_json = role.state_json.clone();
            assert!(
                identity == role
                    && expected == actual
                    && controlled_revision(&physical)
                        == controlled_revision(&after)
                            + i64::from(projected != current)
                            + i64::from(!changed.is_empty())
                            + i64::from(boss)
                    && role.effective_experience().unwrap() == total
                    && role.level == new_level
                    && controlled_fatigue(&role, clock) == controlled_fatigue(&current, clock)
                    && story_assets(&role) == story_assets(&current)
                    && controlled_wallet(&role, "gold") == controlled_wallet(&current, "gold")
                    && controlled_wallet(&role, "cera") == controlled_wallet(&current, "cera")
                    && actual["story_clear_entry"] == previous
                    && actual["dungeon_reward_receipts"] == history
            );
            assert_eq!(facts["LevelChanged"], json!(role.level != current.level));
            assert_eq!(
                facts["SkillChanged"],
                json!(current.state().unwrap()["skills"] != actual["skills"])
            );
            assert_eq!(
                facts["SpChanged"],
                json!(current.state().unwrap()["sp_spent"] != actual["sp_spent"])
            );
            assert_eq!(
                facts["ExpertChanged"],
                json!(current.state().unwrap()["expert_job"] != actual["expert_job"])
            );
            let core = hit
                .iter()
                .filter(|f| !(f[0] == 0 && op(f) == 14))
                .cloned()
                .collect::<Vec<_>>();
            let mut expected_ops = original["EventOps"].as_array().unwrap().clone();
            expected_ops.retain(|k| k != &json!([0, 14]));
            require_order("terminal-event", &core, &json!(expected_ops));
            assert_eq!(
                hit.iter().filter(|f| f[0] == 0 && op(f) == 14).count(),
                changed.len()
            );
            let exp = controlled_view(&hit, 37);
            assert_eq!(exp[0], role.level);
            assert_eq!(u64::from_le_bytes(exp[1..9].try_into().unwrap()), total);
            if facts["AdventureWireSha256"].is_null() {
                assert!(!controlled_notice(&hit, 1337));
            } else {
                assert!(
                    facts["AdventureWireSha256"]
                        == format!("{:x}", Sha256::digest(controlled_view(&hit, 1337)))
                );
            }
            let drops = controlled_ground(&hit, actor);
            for (ordinal, (key, item, count)) in drops.iter().enumerate() {
                assert_eq!(
                    *key,
                    202000 + u32::try_from(ground_count + ordinal).unwrap()
                );
                if *item == 0 {
                    let base = metadata["Rules"]["Gold"][1].as_u64().unwrap();
                    let range = metadata["Rules"]["Gold"][2].as_u64().unwrap();
                    assert!(
                        (base * (100 - range) / 100).max(1) <= u64::from(*count)
                            && u64::from(*count) <= (base * (100 + range) / 100).max(1)
                    );
                } else {
                    assert!(
                        *count == 1
                            && metadata["Items"]
                                .as_array()
                                .unwrap()
                                .iter()
                                .any(|r| r["Item"] == *item)
                    );
                }
            }
            ground_count += drops.len();
            assert!(!controlled_notice(&hit, 34) && !controlled_notice(&hit, 35));
            if boss {
                assert!(
                    controlled_view(&hit, 31) == [0]
                        && original["ReadyWireSha256"]
                            == format!("{:x}", Sha256::digest(controlled_view(&hit, 561)))
                );
            } else {
                assert!(!controlled_notice(&hit, 31) && !controlled_notice(&hit, 561));
            }
            current = role;
            after = physical;
        }
        if !boss {
            let next_raw = &static_maps[source_index + 1]["Room"];
            let mut movement = [0u8; 64];
            movement[0] = u8::try_from(next_raw["X"].as_u64().unwrap()).unwrap();
            movement[1] = u8::try_from(next_raw["Y"].as_u64().unwrap()).unwrap();
            let moved = client.exchange(45, &movement);
            controlled_reply(&moved, 45, true);
            require_order("terminal-move", &moved, &cell["MoveOps"]);
            let body = controlled_view(&moved, 29);
            assert!(
                cell["Body29Length"] == body.len()
                    && cell["Body29Sha256"] == format!("{:x}", Sha256::digest(body))
                    && snapshot(sql) == after
            );
            let loaded = client.exchange(37, &[]);
            controlled_reply(&loaded, 37, true);
            require_order("terminal-load", &loaded, &cell["LoadOps"]);
            assert!(
                !controlled_notice(&loaded, 31)
                    && !controlled_notice(&loaded, 34)
                    && !controlled_notice(&loaded, 35)
                    && snapshot(sql) == after
            );
        }
    }
    observe3150_completion(
        client,
        sql,
        CompletionEvidence {
            source,
            clock,
            after,
            current,
            origin,
            require_order,
        },
    );
}

struct CompletionEvidence<'a> {
    source: &'a Value,
    clock: &'a SystemHostClock,
    after: Value,
    current: CharacterRecord,
    origin: &'a [u8],
    require_order: fn(&str, &[Vec<u8>], &Value),
}

fn source3150_globals(before: &Value, row: &CharacterRecord, now: i64, gold: Option<i32>) -> Value {
    let mut globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    let old = globals["AdventureAccounts"].get(&row.account_id);
    let account = dof100_native_host::adventure_account::normalized_account(old, now).unwrap();
    let updated = if let Some(amount) = gold {
        dof100_native_host::challenges::ChallengeCatalog::pinned()
            .unwrap()
            .gain_gold(&account, amount, now)
            .unwrap()
    } else {
        account
    };
    let next =
        dof100_native_host::adventure_account::account_challenges(old, &updated, now).unwrap();
    globals["AdventureAccounts"][&row.account_id] = next;
    globals
}
fn source3150_compare_globals(
    before: &Value,
    after: &Value,
    row: &CharacterRecord,
    start: i64,
    end: i64,
    gold: Option<i32>,
) {
    for key in ["Accounts", "Documents"] {
        assert!(
            before[key] == after[key],
            "other physical owner state unchanged"
        );
    }
    let actual: Value = serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
    assert!(end >= start && end - start <= 30);
    assert!(
        (start..=end).any(|now| source3150_globals(before, row, now, gold) == actual),
        "exact source account effects at actual command time"
    );
}

fn source3150_max_durability(item: u32) -> u16 {
    let data = include_bytes!("../resources/native-entry/DurabilityCatalog.bin");
    assert_eq!(&data[..4], b"NDR1");
    data[12..]
        .chunks_exact(6)
        .find(|r| u32::from_le_bytes(r[..4].try_into().unwrap()) == item)
        .map_or(0, |r| u16::from_le_bytes(r[4..6].try_into().unwrap()))
}

/// Verify exactly the new original free-card or fixed quest copies, in
/// legal first-free bag slots. Other raw physical inventory and durability
/// survive; the source never chooses a random replacement for these items.
fn source3150_add_items(before: &Value, actual: &Value, expected: &mut Value, items: &[u32]) {
    use std::collections::BTreeSet;
    let old = before["inventory"].as_array().unwrap();
    let new = actual["inventory"].as_array().unwrap();
    assert!(old.iter().all(|row| new.contains(row)));
    let added = new
        .iter()
        .filter(|row| !old.contains(row))
        .collect::<Vec<_>>();
    assert_eq!(added.len(), items.len());
    let mut occupied = old
        .iter()
        .map(|row| row[0].as_i64().unwrap())
        .collect::<BTreeSet<_>>();
    for (row, item) in added.iter().zip(items) {
        let unlocked = |slot: i64| {
            ["equipment_lock", "inventory_locks", "sort_lock"]
                .iter()
                .all(|key| {
                    before
                        .get(key)
                        .filter(|value| !value.is_null())
                        .is_none_or(|value| {
                            value
                                .as_object()
                                .is_some_and(|m| !m.contains_key(&slot.to_string()))
                        })
                })
        };
        let slot = (9..=64)
            .find(|slot| !occupied.contains(slot) && unlocked(*slot))
            .unwrap();
        assert!(row[0] == slot && row[1] == *item && row[2] == 1);
        occupied.insert(slot);
        let maximum = source3150_max_durability(*item);
        if maximum > 0 {
            if !expected["durability"].is_object() {
                expected["durability"] = json!({});
            }
            expected["durability"][slot.to_string()] = json!(maximum);
        }
    }
    assert!(
        new.windows(2)
            .all(|pair| pair[0][0].as_i64().unwrap() < pair[1][0].as_i64().unwrap())
    );
    expected["inventory"] = actual["inventory"].clone();
}

fn observe3150_completion(client: &mut Client, sql: &mut Conn, evidence: CompletionEvidence<'_>) {
    use sha2::{Digest, Sha256};
    let CompletionEvidence {
        source,
        clock,
        mut after,
        mut current,
        origin,
        require_order,
    } = evidence;
    let ready_recovery = source["ReadyRecovery"].is_object();
    let settlement = &source["Settlement"];
    let pending_recovery = settlement["RecoveredOnSelect"] == true;
    let hand_source = if ready_recovery {
        &source["ReadyRecovery"]
    } else {
        settlement
    };
    let state = current.state().unwrap();
    let previous = state["story_clear_entry"].as_i64().unwrap();
    let mut receipts = state["dungeon_reward_receipts"].clone();
    assert!(
        state["wisdom_map_ready"] == json!({"3150":true})
            && state["accepted_quests"] == json!([3150])
    );
    let mut current_marker = previous;
    if ready_recovery {
        assert!(
            source["ReadyRecovery"]["Reselect"] == 1
                && source["ReadyRecovery"]["HandIn"] == 1
                && source["ReadyRecovery"]["NoCurrentCard"] == 1
        );
        println!("NATIVE_CONTROLLED_3150_TERMINAL_CASE ready-recovery");
        assert!(
            client
                .exchange(7, &[])
                .iter()
                .any(|f| f[0] == 1 && op(f) == 7)
        );
        assert!(snapshot(sql) == after);
        let selected = client.exchange(4, &[0, 0]);
        controlled_reply(&selected, 4, true);
        assert!(
            !controlled_notice(&selected, 34)
                && !controlled_notice(&selected, 35)
                && snapshot(sql) == after
        );
    } else {
        assert!(
            settlement["ActualTerminal"] == 1
                && settlement["Settled"] == 1
                && settlement["Card"] == 1
                && settlement["HandIn"] == 1
                && settlement["ExactSettlementProjection"] == true
                && settlement["ExactCardProjection"] == true
                && settlement["ExactHandInProjection"] == true
        );
        // Isolated rollback: only the actual current ready role's new clear
        // receipt save fails. No real database or external account exists.
        if !pending_recovery {
            println!("NATIVE_CONTROLLED_3150_TERMINAL_CASE clear-rollback");
            sql.query_drop("CREATE TRIGGER story3150_clear_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF JSON_UNQUOTE(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.wisdom_map_ready.\"3150\"'))='true' AND NOT (JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.story_clear_entry') <=> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.story_clear_entry')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated 3150 clear rollback'; END IF; END").unwrap();
            let failed = client.exchange(46, &[0; 16]);
            assert!(
                !controlled_notice(&failed, 34)
                    && !controlled_notice(&failed, 35)
                    && snapshot(sql) == after
            );
            sql.query_drop("DROP TRIGGER story3150_clear_fault")
                .unwrap();
        }
        println!("NATIVE_CONTROLLED_3150_TERMINAL_CASE settlement");
        let start = (clock.unix_millis().unwrap() / 1000) as i64;
        let settled_frames = client.exchange(46, &[0; 16]);
        let end = (clock.unix_millis().unwrap() / 1000) as i64;
        require_order(
            "terminal-settlement",
            &settled_frames,
            &settlement["SettlementOps"],
        );
        let physical = snapshot(sql);
        let settled = story_role(&physical);
        let exact = settled.state().unwrap();
        current_marker = exact["story_clear_entry"].as_i64().unwrap();
        assert!(
            current_marker > previous
                && exact["dungeon_reward_receipts"] == receipts
                && controlled_revision(&physical) == controlled_revision(&after) + 1
        );
        let key = format!("card:{current_marker}");
        let draw = &exact["pending_story_cards"][&key];
        let item = u32::try_from(draw["item"].as_u64().unwrap()).unwrap();
        let gold = u32::try_from(draw["gold"].as_u64().unwrap()).unwrap();
        assert!(
            exact["pending_story_cards"] == json!({(key.clone()):{"item":item,"gold":gold}})
                && gold >= u32::from(current.level) * 170
                && gold <= u32::from(current.level) * 230
        );
        let n35 = controlled_view(&settled_frames, 35);
        let paid = u32::from_le_bytes(n35[188..192].try_into().unwrap());
        let clear_xp = u32::try_from(settlement["ClearExperience"].as_u64().unwrap()).unwrap();
        assert_eq!(
            n35,
            dof100_native_host::ordinary3_settlement::clear_reward(
                clear_xp,
                dof100_native_host::ordinary3_settlement::CardDraw {
                    free: item,
                    paid,
                    gold
                }
            )
            .unwrap()
        );
        let card_catalog = dof100_native_host::ordinary3_settlement::metadata().unwrap();
        let pool = card_catalog["CardPools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["Level"] == current.level)
            .unwrap();
        assert!(
            pool["Items"].as_array().unwrap().iter().any(|v| v == item)
                && pool["Items"].as_array().unwrap().iter().any(|v| v == paid)
        );
        assert!(
            settlement["PreClearLevel"] == current.level
                && settlement["CardPoolSha256"]
                    == format!(
                        "{:x}",
                        Sha256::digest(serde_json::to_vec(&pool["Items"]).unwrap())
                    )
        );
        let total = current.effective_experience().unwrap() + u64::from(clear_xp);
        let level = dof100_domain::native_level_progression::level_for_experience(total);
        let projected =
            dof100_native_host::premium_reconcile::grant_growth_experience(&current, total, level)
                .unwrap();
        let mut expected = projected.state().unwrap();
        expected["pending_story_cards"] = exact["pending_story_cards"].clone();
        expected["story_clear_entry"] = json!(current_marker);
        let mut identity = projected.clone();
        identity.state_json = settled.state_json.clone();
        assert!(
            identity == settled
                && expected == exact
                && controlled_fatigue(&settled, clock) == controlled_fatigue(&current, clock)
        );
        source3150_compare_globals(&after, &physical, &current, start, end, None);
        let repeat = client.exchange(46, &[0; 16]);
        assert!(
            !controlled_notice(&repeat, 34)
                && !controlled_notice(&repeat, 35)
                && snapshot(sql) == physical
        );
        current = settled;
        after = physical;
        println!("NATIVE_CONTROLLED_3150_TERMINAL_CASE current-card");
        let card_before = after.clone();
        let action_start = (clock.unix_millis().unwrap() / 1000) as i64;
        if pending_recovery {
            // A distinct actual original pending C46 -> C4 reservation. The
            // failed isolated asset CAS retains it for the same owner's retry.
            assert!(
                client
                    .exchange(7, &[])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 7)
                    && snapshot(sql) == after
            );
            sql.query_drop("CREATE TRIGGER story3150_pending_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.pending_story_cards') IS NOT NULL AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.pending_story_cards') IS NULL THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated 3150 pending rollback'; END IF; END").unwrap();
            controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
            assert!(snapshot(sql) == after);
            sql.query_drop("DROP TRIGGER story3150_pending_fault")
                .unwrap();
            assert!(
                client
                    .exchange(7, &[])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 7)
                    && snapshot(sql) == after
            );
            let recovered = client.exchange(4, &[0, 0]);
            controlled_reply(&recovered, 4, true);
            assert!(
                !controlled_notice(&recovered, 34)
                    && !controlled_notice(&recovered, 35)
                    && !recovered.iter().any(|f| f[0] == 1 && op(f) == 71)
            );
        } else {
            let returned = client.exchange(42, &[]);
            controlled_reply(&returned, 42, true);
            require_order("terminal-return", &returned, &settlement["ReturnOps"]);
            assert!(
                controlled_view(&returned, 23) == origin
                    && !controlled_notice(&returned, 34)
                    && !controlled_notice(&returned, 35)
            );
        }
        let action_end = (clock.unix_millis().unwrap() / 1000) as i64;
        let card_after = snapshot(sql);
        let claimed = story_role(&card_after);
        let actual = claimed.state().unwrap();
        let before_state = current.state().unwrap();
        let mut expected = before_state.clone();
        source3150_add_items(&before_state, &actual, &mut expected, &[item]);
        expected["talisman_inventory"] = before_state
            .get("talisman_inventory")
            .cloned()
            .unwrap_or(json!([]));
        expected
            .as_object_mut()
            .unwrap()
            .remove("pending_story_cards");
        receipts[&key] = json!(true);
        expected["dungeon_reward_receipts"] = receipts.clone();
        expected["gold"] = json!(controlled_wallet(&current, "gold") + i64::from(gold));
        let mut identity = current.clone();
        identity.state_json = claimed.state_json.clone();
        assert!(
            identity == claimed
                && expected == actual
                && controlled_revision(&card_after) == controlled_revision(&card_before) + 1
        );
        source3150_compare_globals(
            &card_before,
            &card_after,
            &current,
            action_start,
            action_end,
            Some(i32::try_from(gold).unwrap()),
        );
        current = claimed;
        after = card_after;
        assert!(
            client
                .exchange(7, &[])
                .iter()
                .any(|f| f[0] == 1 && op(f) == 7)
                && snapshot(sql) == after
        );
        controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
        assert!(snapshot(sql) == after);
    }
    // This actual pre-hand-in C31 is observed only in the new source mode.
    // The selected role is still the same current 3150-ready role.
    let next_acceptance = &settlement["NextAcceptance"];
    let observe_3151 = next_acceptance.is_object();
    let next_entry = &settlement["NextEntry"];
    let observe_3151_entry = next_entry.is_object();
    let mut next_request = controlled_quest(31);
    next_request[2..4].copy_from_slice(&3151u16.to_le_bytes());
    if observe_3151 {
        assert!(
            !ready_recovery
                && !pending_recovery
                && next_acceptance["PredecessorDenied"] == 1
                && next_acceptance["NoEntry"] == !observe_3151_entry
        );
        println!("NATIVE_CONTROLLED_3151_CASE prerequisite-denied");
        let rejected = client.exchange(31, &next_request);
        controlled_reply(&rejected, 31, false);
        assert!(
            rejected.iter().filter(|f| f[0] == 1 && op(f) == 31).count() == 1
                && rejected
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 31 && f[15] == 0 && f[16..] == [0, 20, 0])
                && !controlled_notice(&rejected, 561)
                && !controlled_notice(&rejected, 21)
                && snapshot(sql) == after
        );
    }
    println!("NATIVE_CONTROLLED_3150_TERMINAL_CASE hand-in");
    let mut request = controlled_quest(34);
    request[2..4].copy_from_slice(&3150u16.to_le_bytes());
    let finished_frames = client.exchange(34, &request);
    controlled_reply(&finished_frames, 34, true);
    require_order(
        "terminal-hand-in",
        &finished_frames,
        &hand_source["HandInOps"],
    );
    if let Some(hash) = hand_source["HandInProgressSha256"].as_str() {
        assert_eq!(
            hash,
            format!(
                "{:x}",
                Sha256::digest(controlled_view(&finished_frames, 1337))
            )
        );
    } else {
        assert!(!controlled_notice(&finished_frames, 1337));
    }
    let physical = snapshot(sql);
    let done = story_role(&physical);
    let actual = done.state().unwrap();
    let before_state = current.state().unwrap();
    let mut expected = before_state.clone();
    source3150_add_items(
        &before_state,
        &actual,
        &mut expected,
        &[20008, 24007, 22006],
    );
    expected["accepted_quests"] = json!([]);
    expected["completed_quests"]
        .as_array_mut()
        .unwrap()
        .push(json!(3150));
    for field in [
        "npc_quest_ready",
        "epic_hunt_counts",
        "quest_hunt_ready",
        "wisdom_map_ready",
        "quest_clear_counts",
        "quest_last_clear_day",
    ] {
        if let Some(map) = expected.get_mut(field).and_then(Value::as_object_mut) {
            map.remove("3150");
        }
    }
    let mut candidate = current.clone();
    candidate.state_json = expected.to_string();
    let total =
        current.effective_experience().unwrap() + hand_source["QuestExperience"].as_u64().unwrap();
    let level = dof100_domain::native_level_progression::level_for_experience(total);
    let projected =
        dof100_native_host::premium_reconcile::grant_growth_experience(&candidate, total, level)
            .unwrap();
    assert!(
        projected.state().unwrap() == actual
            && done.level == level
            && done.effective_experience().unwrap() == total
            && actual["dungeon_reward_receipts"] == receipts
            && actual["story_clear_entry"] == current_marker
            && controlled_revision(&physical) == controlled_revision(&after) + 1
            && hand_source["RewardCount"] == 3
    );
    controlled_unchanged_other(&after, &physical);
    let repeat_hand = client.exchange(34, &request);
    controlled_reply(&repeat_hand, 34, false);
    assert!(!controlled_notice(&repeat_hand, 1337) && snapshot(sql) == physical);
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
            && snapshot(sql) == physical
    );
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    assert!(snapshot(sql) == physical);
    assert!(
        dof100_native_host::quests::NativeQuestCatalog::pinned()
            .unwrap()
            .available(
                &done,
                &dof100_native_host::quests::QuestEnvironment {
                    visible_events: &std::collections::BTreeSet::new(),
                    sanctuary_week: -1
                }
            )
            .unwrap()
            .contains(&3151)
    );
    if observe_3151 {
        println!("NATIVE_CONTROLLED_3151_CASE actual-accept");
        let accepted_frames = client.exchange(31, &next_request);
        controlled_reply(&accepted_frames, 31, true);
        let accepted_physical = snapshot(sql);
        let accepted = story_role(&accepted_physical);
        let mut expected = actual.clone();
        expected["accepted_quests"] = json!([3151]);
        let mut identity = done.clone();
        identity.state_json = accepted.state_json.clone();
        assert!(
            accepted.state().unwrap() == expected
                && identity == accepted
                && controlled_revision(&accepted_physical) == controlled_revision(&physical) + 1
        );
        controlled_unchanged_other(&physical, &accepted_physical);
        println!("NATIVE_CONTROLLED_3151_CASE repeat-accept");
        let repeated = client.exchange(31, &next_request);
        controlled_reply(&repeated, 31, true);
        assert!(snapshot(sql) == accepted_physical);
        println!("NATIVE_CONTROLLED_3151_CASE reselect-list");
        assert!(
            client
                .exchange(7, &[])
                .iter()
                .any(|f| f[0] == 1 && op(f) == 7)
                && snapshot(sql) == accepted_physical
        );
        println!("NATIVE_CONTROLLED_3151_CASE reselect-role");
        let reselected = client.exchange(4, &[0, 0]);
        controlled_reply(&reselected, 4, true);
        assert!(snapshot(sql) == accepted_physical);
        // Preserve current source packet order as a strict comparison.
        // No historical frame normalization or runtime change in this probe.
        require_order(
            "3151-accept",
            &accepted_frames,
            &next_acceptance["AcceptOps"],
        );
        require_order(
            "3151-repeat-accept",
            &repeated,
            &next_acceptance["RepeatOps"],
        );
        require_order(
            "3151-reselect",
            &reselected,
            &next_acceptance["ReselectOps"],
        );
        if observe_3151_entry {
            println!("NATIVE_CONTROLLED_3151_ACCEPT_BEFORE_ENTRY_PASS");
            observe3151_first_room(next_entry, client, sql, clock, &accepted, require_order);
        } else {
            println!(
                "NATIVE_CONTROLLED_3151_ACCEPT_PASS prerequisite-denied=1 prior3150=1 accepted=1 repeat-zero=1 reselect=1 exact-physical=1 no-entry=1"
            );
        }
    }
    if ready_recovery {
        println!(
            "NATIVE_CONTROLLED_3150_READY_RECOVERY_PASS actual-terminal=1 reselect=1 handin=1 no-current-card=1 repeat-zero=1 next3151=1"
        );
    } else if pending_recovery {
        println!(
            "NATIVE_CONTROLLED_3150_PENDING_RECOVERY_PASS actual-terminal=1 settled=1 card=1 recovered-on-select=1 rollback=1 handin=1 repeat-zero=2 next3151=1"
        );
    } else {
        println!(
            "NATIVE_CONTROLLED_3150_SETTLEMENT_PASS actual-terminal=1 settled=1 card=1 returned=1 rollback=1 handin=1 repeat-zero=2 next3151=1"
        );
    }
}

fn observe3151_first_room(
    source: &Value,
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    accepted: &CharacterRecord,
    require_order: fn(&str, &[Vec<u8>], &Value),
) {
    use sha2::{Digest, Sha256};
    assert!(
        source["Quest"] == 3151
            && source["Dungeon"] == 1000
            && source["Rooms"] == 7
            && source["LayeredTarget"] == 76187
            && source["First"] == 76181
            && source["WrongGateZero"] == 1
            && source["EntryDebit"] == 1
            && source["FirstLoadZero"] == 1
            && source["IncompleteReturn"] == 1
            && source["RestSeconds"] == 600
            && source["NoReward"] == true
            && source["ExactPhysical"] == true
            && source["FirstRoomActors"] == 9
            && source["FirstRoomEnemies"] == 8
            && source["Body29Length"] == 221
    );
    let mut selection = [0; 25];
    selection[..4].copy_from_slice(&1000u32.to_le_bytes());
    println!("NATIVE_CONTROLLED_3151_ENTRY_CASE wrong-gate");
    assert!(controlled_notice(
        &client.exchange(36, &controlled_area(0)),
        23
    ));
    let before_wrong = snapshot(sql);
    let rejected = client.exchange(16, &selection);
    controlled_reply(&rejected, 16, false);
    assert!(
        !controlled_notice(&rejected, 28)
            && !controlled_notice(&rejected, 29)
            && snapshot(sql) == before_wrong
            && story_role(&before_wrong) == *accepted
    );
    println!("NATIVE_CONTROLLED_3151_ENTRY_CASE original-gate");
    let gate = client.exchange(36, &controlled_area(2));
    let origin = controlled_view(&gate, 23);
    controlled_reply(&client.exchange(15, &[]), 15, true);
    let before = snapshot(sql);
    let prior = story_role(&before);
    assert!(prior == *accepted);
    let now = (clock.unix_millis().unwrap() / 1000) as i64;
    let fatigue = controlled_fatigue(&prior, clock);
    assert!(fatigue > 0);
    let mut expected =
        dof100_native_host::daily_fatigue::normalize_fatigue(&prior.state().unwrap(), now).unwrap();
    expected["fatigue"] = json!(fatigue - 1);
    println!("NATIVE_CONTROLLED_3151_ENTRY_CASE fresh-entry");
    let entry = client.exchange(16, &selection);
    controlled_reply(&entry, 16, true);
    let after = snapshot(sql);
    let paid = story_role(&after);
    let mut identity = prior.clone();
    identity.state_json = paid.state_json.clone();
    assert!(
        identity == paid
            && paid.state().unwrap() == expected
            && controlled_revision(&after) == controlled_revision(&before) + 1
            && controlled_fatigue(&paid, clock) == fatigue - 1
    );
    controlled_unchanged_other(&before, &after);
    let info = controlled_view(&entry, 28);
    let map = controlled_view(&entry, 29);
    assert!(
        source["Body28Length"] == info.len()
            && info[7..10] == [1, 3, 1]
            && source["Body28Sha256"] == format!("{:x}", Sha256::digest(&info))
            && source["Body29Length"] == map.len()
            && map.len() == 221
            && map[..2] == [0, 1]
            && map[13] == 1
            && u32::from_le_bytes(map[14..18].try_into().unwrap()) == 76181
            && map[18] == 9
            && source["Body29Sha256"] == format!("{:x}", Sha256::digest(&map))
    );
    println!("NATIVE_CONTROLLED_3151_ENTRY_CASE first-load");
    let load = client.exchange(37, &[]);
    controlled_reply(&load, 37, true);
    assert!(
        !controlled_notice(&load, 31)
            && !controlled_notice(&load, 34)
            && !controlled_notice(&load, 35)
            && snapshot(sql) == after
    );
    let adjacent = &source["Adjacent"];
    if !adjacent.is_null() {
        assert!(
            adjacent.is_object()
                && adjacent["WrongDoorZero"] == 1
                && adjacent["MoveZero"] == 1
                && adjacent["SecondLoadZero"] == 1
                && adjacent["NextCell"] == 76182
                && adjacent["Actors"] == 7
                && adjacent["Enemies"] == 7
                && adjacent["NoCombat"] == true
                && adjacent["NoLayer"] == true
        );
        println!("NATIVE_CONTROLLED_3151_ADJACENT_CASE wrong-door");
        let mut wrong_door = [0u8; 64];
        wrong_door[..2].copy_from_slice(&[1, 1]);
        let denied = client.exchange(45, &wrong_door);
        controlled_reply(&denied, 45, false);
        assert!(
            denied.len() == 1
                && denied[0][0] == 1
                && op(&denied[0]) == 45
                && denied[0][15] == 0
                && denied[0][16..] == [0, 20, 0]
                && !controlled_notice(&denied, 29)
                && snapshot(sql) == after
        );
        require_order("3151-wrong-door", &denied, &adjacent["RejectOps"]);
        // Native-only supported-slice boundaries, not claims about later
        // original route behavior. No malformed request can establish a
        // new room stage or change the physical current owner.
        let require_unsupported = |frames: &[Vec<u8>]| {
            assert!(
                frames.len() == 1
                    && frames[0][0] == 1
                    && op(&frames[0]) == 45
                    && frames[0][15] == 0
                    && frames[0][16..] == [0, 20, 0]
            );
        };
        for malformed in [vec![0; 63], vec![0; 100], {
            let mut invalid_mode = vec![0; 64];
            invalid_mode[10] = 1;
            invalid_mode
        }] {
            require_unsupported(&client.exchange(45, &malformed));
            assert!(snapshot(sql) == after);
        }
        println!("NATIVE_CONTROLLED_3151_ADJACENT_CASE north");
        let moved = client.exchange(45, &[0u8; 64]);
        controlled_reply(&moved, 45, true);
        let second_map = controlled_view(&moved, 29);
        assert!(
            adjacent["Body29Length"] == second_map.len()
                && second_map[..2] == [0, 0]
                && u32::from_le_bytes(second_map[14..18].try_into().unwrap()) == 76182
                && second_map[18] == 7
                && adjacent["Body29Sha256"] == format!("{:x}", Sha256::digest(second_map))
                && snapshot(sql) == after
        );
        require_order("3151-north", &moved, &adjacent["MoveOps"]);
        require_unsupported(&client.exchange(45, &[0u8; 64]));
        assert!(snapshot(sql) == after);
        println!("NATIVE_CONTROLLED_3151_ADJACENT_CASE second-load");
        let second_load = client.exchange(37, &[]);
        controlled_reply(&second_load, 37, true);
        assert!(
            !controlled_notice(&second_load, 31)
                && !controlled_notice(&second_load, 34)
                && !controlled_notice(&second_load, 35)
                && snapshot(sql) == after
        );
        require_order("3151-second-load", &second_load, &adjacent["SecondLoadOps"]);
        // No second movement (including reverse or next cell) is supported
        // by this verified native slice, even after actual second C37.
        for target in [[0, 0], [0, 1], [1, 0]] {
            let mut unsupported = [0u8; 64];
            unsupported[..2].copy_from_slice(&target);
            require_unsupported(&client.exchange(45, &unsupported));
            assert!(snapshot(sql) == after);
        }
    }
    println!("NATIVE_CONTROLLED_3151_ENTRY_CASE incomplete-return");
    let returned = client.exchange(42, &[]);
    controlled_reply(&returned, 42, true);
    let home = snapshot(sql);
    let restored = story_role(&home);
    expected["town_rest_seconds"] = json!(600);
    identity.state_json = restored.state_json.clone();
    assert!(
        identity == restored
            && restored.state().unwrap() == expected
            && controlled_revision(&home) == controlled_revision(&after) + 1
            && controlled_fatigue(&restored, clock) == fatigue - 1
            && controlled_view(&returned, 23) == origin
            && !controlled_notice(&returned, 31)
            && !controlled_notice(&returned, 34)
            && !controlled_notice(&returned, 35)
    );
    controlled_unchanged_other(&after, &home);
    require_order("3151-wrong-gate", &rejected, &source["RejectOps"]);
    require_order("3151-entry", &entry, &source["EntryOps"]);
    require_order("3151-first-load", &load, &source["LoadOps"]);
    require_order("3151-incomplete-return", &returned, &source["ReturnOps"]);
    if adjacent.is_object() {
        println!(
            "NATIVE_CONTROLLED_3151_ADJACENT_PASS first-room=1 wrong-door-zero=1 move-zero=1 second-load-zero=1 map=76182 no-combat=1 rest=600 no-reward=1"
        );
    } else {
        println!(
            "NATIVE_CONTROLLED_3151_FIRST_ROOM_PASS accepted=1 wrong-gate-zero=1 entry-debit=1 layered=1 first-load-zero=1 incomplete-return=1 rest=600 no-reward=1"
        );
    }
}
