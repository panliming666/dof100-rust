//! Isolated ordinary fourth-story regression after an explicitly controlled
//! initial prior archive. No prior natural progression is claimed.
include!("natural_3145_story.rs");
#[path = "support/controlled_3148_observation.rs"]
mod controlled_3148_observation;

use controlled_3148_observation::Controlled3148Observation;
use dof100_wire::{InventoryRow153, ROW_LENGTH};
const CONTROLLED_QUEST: u16 = 3148;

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
        "NATIVE_CONTROLLED_3148_CASE response-code-{code} expected={expected} responses={responses}"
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
    let name = b"StoryEight";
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
fn controlled_map(frames: &[Vec<u8>], original: &Value) {
    // Exact original first-display body obtained from the pinned producer,
    // so actor IDs below are only used after the actual map is observed.
    assert!(
        controlled_view(frames, 29) == decode(&original["Body29"]),
        "actual native original room display"
    );
}
fn controlled_reselect(client: &mut Client, sql: &mut Conn, observer: &Controlled3148Observation) {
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
#[ignore = "actual source and native controlled ordinary fourth visit in an isolated database only"]
fn actual_source_controlled_3148_story() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("NATURAL_PREFLIGHT_SOURCE_JSON")
                .expect("private aggregate source fixture"),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(source["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
    assert!(source["RustCommit"] == std::env::var("RUST_COMMIT").unwrap());
    assert!(source["ControlledPriorInitial"] == true && source["ArchivePreserved"] == true);
    for (name, value) in [
        ("InitialLevel", 8),
        ("InitialFatigue", 156),
        ("PriorReceiptCount", 5),
        ("Rooms", 6),
        ("Kills", 25),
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
        ("Next4875Accepted", 1),
        ("Next4875Meeting", 1),
        ("Next4875ReadyReselect", 1),
        ("Next4875HandIn", 1),
        ("Next4875FinalReselect", 1),
        ("ClearBasis", 9369),
        ("QuestRewardStacks", 0),
        ("QuestRewardCount", 0),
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
    println!("NATIVE_CONTROLLED_3148_CASE controlled-create");
    controlled_reply(&client.exchange(5, &controlled_create()), 5, true);
    let fresh = story_role(&snapshot(&mut sql));
    assert!(
        fresh.job == 9 && fresh.level == 1 && fresh.state().unwrap()["tutorial_finished"] != true
    );
    let prior = store.account_snapshot(&fresh.account_id).unwrap();
    assert!(prior.characters.as_slice() == [fresh.clone()]);
    // This is the only controlled test setup write. It happens before any
    // selection/admission and contains only the prior source-shaped archive.
    let initial_xp = dof100_domain::native_level_progression::experience_for_level(8).unwrap();
    assert!(source["InitialExperience"] == initial_xp);
    let mut initialized =
        dof100_native_host::premium_reconcile::grant_growth_experience(&fresh, initial_xp, 8)
            .unwrap();
    let mut state = initialized.state().unwrap();
    state["tutorial_finished"] = json!(true);
    state["accepted_quests"] = json!([]);
    state["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147]);
    state["wisdom_map_ready"] = json!({});
    state["npc_quest_ready"] = json!({});
    state["story_clear_entry"] = json!(30);
    state["dungeon_reward_receipts"] =
        json!({"card:10":true,"card:20":true,"pickup:20:7":true,"card:30":true,"pickup:30:8":true});
    initialized.state_json = state.to_string();
    // Match the actual source's CommitCharacterState preparation: the
    // first zero-Cera role creates no wallet delta; the next normal save
    // reconciles its absent owner mirror into the durable zero ledger.
    // Use the production Cera-preserving normalizer, not an invented
    // account write or the lower-level Preserve-only stage.
    println!("NATIVE_CONTROLLED_3148_CASE controlled-prior-normalized-cera");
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
            && initial.level == 8
            && initial.effective_experience().unwrap() == initial_xp
    );
    assert!(controlled_fatigue(&initial, clock.as_ref()) == 156);
    let mut observed = Controlled3148Observation::controlled_initial(&initial);

    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept");
    let before = snapshot(&mut sql);
    let accepted_frames = client.exchange(31, &controlled_quest(31));
    let mut accepted_replies = accepted_frames.iter().filter(|f| f[0] == 1 && op(f) == 31);
    println!(
        "NATIVE_CONTROLLED_3148_ACCEPT_ACK count={} ok={} fail={}",
        accepted_replies.clone().count(),
        accepted_replies.clone().any(|f| f.get(16) == Some(&1)),
        accepted_replies.any(|f| f.get(16) == Some(&0))
    );
    controlled_reply(&accepted_frames, 31, true);
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-revision");
    let after = snapshot(&mut sql);
    assert!(controlled_revision(&after) == controlled_revision(&before) + 1);
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-other");
    println!(
        "NATIVE_CONTROLLED_3148_ACCEPT_OTHER accounts={} globals={} documents={}",
        before["Accounts"] == after["Accounts"],
        before["Globals"] == after["Globals"],
        before["Documents"] == after["Documents"]
    );
    controlled_unchanged_other(&before, &after);
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-observer");
    observed.accepted(&story_role(&after));
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-repeat");
    controlled_reply(&client.exchange(31, &controlled_quest(31)), 31, true);
    assert!(snapshot(&mut sql) == after);
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-early-handin");
    controlled_reply(&client.exchange(34, &controlled_quest(34)), 34, false);
    assert!(snapshot(&mut sql) == after);
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-reselect-list");
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
    );
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-reselect-role");
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    println!("NATIVE_CONTROLLED_3148_CASE controlled-accept-reselect-observer");
    observed.rejected_or_duplicate(&story_role(&snapshot(&mut sql)));
    println!("NATIVE_CONTROLLED_3148_CASE controlled-wrong-gate");

    let wrong = client.exchange(36, &controlled_area(0));
    assert!(controlled_notice(&wrong, 23));
    let mut selection = vec![0; 25];
    selection[..4].copy_from_slice(&9u32.to_le_bytes());
    let before = snapshot(&mut sql);
    controlled_reply(&client.exchange(16, &selection), 16, false);
    assert!(snapshot(&mut sql) == before);
    let gate = client.exchange(36, &controlled_area(2));
    let origin = controlled_view(&gate, 23);
    controlled_reply(&client.exchange(15, &[]), 15, true);

    let directory: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/story3148-room-resource.json"
    ))
    .unwrap();
    let catalog: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/story3148-combat-catalog.json"
    ))
    .unwrap();
    dof100_native_host::story3148_catalog::validate_story3148_source_catalog().unwrap();
    dof100_native_host::story3148_room::validate_story3148_room_resource().unwrap();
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
    let entered = client.exchange(16, &selection);
    controlled_reply(&entered, 16, true);
    controlled_map(&entered, room_data(&rooms[0]["Id"]));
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
    for (index, room) in rooms.iter().enumerate() {
        let map = room["Id"].as_u64().unwrap() as u32;
        println!("NATIVE_CONTROLLED_3148_CASE room-{index}");
        println!("NATIVE_CONTROLLED_3148_CASE room-{index}-load");
        let before_load = snapshot(&mut sql);
        let load = client.exchange(37, &[]);
        controlled_reply(&load, 37, true);
        assert!(controlled_notice(&load, 30));
        assert!(snapshot(&mut sql) == before_load);
        let placements = catalog["Placements"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|actor| actor["Map"] == map)
            .collect::<Vec<_>>();
        // The source first room is passive only. Never report it as an enemy.
        let fixed = catalog["RoomObservations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["Map"] == map)
            .unwrap();
        assert!(fixed["EnemyCount"].as_u64().unwrap() as usize == placements.len());
        assert!(placements.is_empty() == (index == 0));
        if index == 0 {
            assert!(room_data(&room["Id"])["Actors"].as_array().unwrap().len() == 1);
            assert!(!controlled_notice(&load, 31));
            assert!(
                story_role(&snapshot(&mut sql))
                    .effective_experience()
                    .unwrap()
                    == paid.effective_experience().unwrap()
            );
        }
        for (index_in_room, placement) in placements.iter().enumerate() {
            let actor = u16::try_from(placement["Actor"].as_u64().unwrap()).unwrap();
            let level = u8::try_from(placement["Level"].as_u64().unwrap()).unwrap();
            let last = room["Id"] == directory["Layout"]["Target"]
                && index_in_room + 1 == placements.len();
            let before = snapshot(&mut sql);
            let role = story_role(&before);
            let expected = 2 * u64::from(
                dof100_native_host::tutorial_combat::monster_experience(level, role.level, 0)
                    .unwrap(),
            );
            let mut action = vec![0; 38];
            action[..4].copy_from_slice(&u32::from(actor).to_le_bytes());
            println!("NATIVE_CONTROLLED_3148_CASE room-{index}-kill-{index_in_room}");
            let response = client.exchange(39, &action);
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
                    ready < clear && actual.state().unwrap()["wisdom_map_ready"]["3148"] == true
                );
            } else {
                assert!(
                    !controlled_notice(&response, 31)
                        && actual.state().unwrap()["wisdom_map_ready"]["3148"] != true
                );
            }
            if kills == 1 || last {
                println!("NATIVE_CONTROLLED_3148_CASE room-{index}-duplicate-begin");
                let repeat = client.exchange(39, &action);
                assert!(controlled_ground(&repeat, actor).is_empty());
                assert!(!controlled_notice(&repeat, 37) && !controlled_notice(&repeat, 561));
                assert!(!controlled_notice(&repeat, 31) && snapshot(&mut sql) == after);
                observed.rejected_or_duplicate(&story_role(&after));
                println!("NATIVE_CONTROLLED_3148_CASE room-{index}-duplicate-end");
            }
            for (key, item, count) in ground {
                assert!(all_ground.insert(key));
                if (item == 0 && gold_picked) || (item != 0 && item_picked) {
                    continue;
                }
                let before = snapshot(&mut sql);
                let prior = story_role(&before);
                println!("NATIVE_CONTROLLED_3148_CASE room-{index}-pickup");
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
        if let Some(next) = rooms.get(index + 1) {
            assert!(fixed["Neighbors"].as_array().unwrap().contains(&next["Id"]));
            let mut move_body = vec![0; 64];
            move_body[0] = u8::try_from(next["X"].as_u64().unwrap()).unwrap();
            move_body[1] = u8::try_from(next["Y"].as_u64().unwrap()).unwrap();
            println!("NATIVE_CONTROLLED_3148_CASE room-{index}-move");
            let moved = client.exchange(45, &move_body);
            controlled_reply(&moved, 45, true);
            controlled_map(&moved, room_data(&next["Id"]));
            assert!(controlled_fatigue(&story_role(&snapshot(&mut sql)), clock.as_ref()) == 155);
        }
    }
    assert!(kills == 25 && clears == 1 && pickups >= 1);
    println!("NATIVE_CONTROLLED_3148_CASE controlled-settlement");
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
    println!("NATIVE_CONTROLLED_3148_CASE controlled-hand-in");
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
    let fixed = reward["Quests"]["3148"]["Fix"]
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
    assert!(stacks == 0 && count == 0 && story_assets(&finished) == expected_bag);
    let gold_reward = reward["GoldTable"][8].as_i64().unwrap();
    assert!(
        gold_reward > 0
            && controlled_wallet(&finished, "gold")
                == controlled_wallet(&role, "gold") + gold_reward
    );
    observed.handed_in(&finished);
    controlled_reply(&client.exchange(34, &controlled_quest(34)), 34, false);
    assert!(snapshot(&mut sql) == after);
    controlled_reselect(&mut client, &mut sql, &observed);
    let last = story_role(&snapshot(&mut sql));
    assert!(last.level == source["After3148Level"].as_u64().unwrap() as u8);
    assert!(
        last.effective_experience().unwrap() == source["After3148Experience"].as_u64().unwrap()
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
            .contains(&4875)
    );
    println!("NATIVE_CONTROLLED_3148_CASE next4875-accept");
    let next = |code| {
        let mut request = controlled_quest(code);
        request[2..4].copy_from_slice(&4875u16.to_le_bytes());
        request
    };
    let _ = client.exchange(36, &controlled_area(0));
    let before = snapshot(&mut sql);
    controlled_reply(&client.exchange(31, &next(31)), 31, true);
    let accepted = snapshot(&mut sql);
    let initial = story_role(&accepted);
    let old_state = last.state().unwrap();
    assert!(controlled_revision(&accepted) == controlled_revision(&before) + 1);
    assert!(initial.state().unwrap()["accepted_quests"] == json!([4875]));
    assert!(initial.state().unwrap()["completed_quests"] == old_state["completed_quests"]);
    assert!(
        initial.state().unwrap()["dungeon_reward_receipts"] == old_state["dungeon_reward_receipts"]
    );
    controlled_reply(&client.exchange(34, &next(34)), 34, false);
    assert!(snapshot(&mut sql) == accepted);
    println!("NATIVE_CONTROLLED_3148_CASE next4875-meeting");
    let _ = client.exchange(36, &controlled_area(2));
    let wrong = snapshot(&mut sql);
    controlled_reply(&client.exchange(33, &next(33)), 33, false);
    assert!(snapshot(&mut sql) == wrong);
    let _ = client.exchange(36, &controlled_area(0));
    let before = snapshot(&mut sql);
    let reply = client.exchange(33, &next(33));
    controlled_reply(&reply, 33, true);
    assert!(controlled_notice(&reply, 561));
    let ready = snapshot(&mut sql);
    let ready_role = story_role(&ready);
    assert!(controlled_revision(&ready) == controlled_revision(&before) + 1);
    assert!(ready_role.state().unwrap()["npc_quest_ready"] == json!({"4875":true}));
    assert!(
        ready_role.state().unwrap()["dungeon_reward_receipts"]
            == old_state["dungeon_reward_receipts"]
    );
    controlled_reply(&client.exchange(33, &next(33)), 33, true);
    assert!(snapshot(&mut sql) == ready);
    println!("NATIVE_CONTROLLED_3148_CASE next4875-ready-reselect");
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
    );
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    let before = snapshot(&mut sql);
    let before_role = story_role(&before);
    assert!(before_role.id == ready_role.id && before_role.account_id == ready_role.account_id);
    assert!(before_role.state().unwrap()["npc_quest_ready"] == json!({"4875":true}));
    assert!(
        before_role.state().unwrap()["dungeon_reward_receipts"]
            == old_state["dungeon_reward_receipts"]
    );
    println!("NATIVE_CONTROLLED_3148_CASE next4875-hand-in");
    controlled_reply(&client.exchange(34, &next(34)), 34, true);
    let after = snapshot(&mut sql);
    let final_role = story_role(&after);
    let final_state = final_role.state().unwrap();
    assert!(controlled_revision(&after) == controlled_revision(&before) + 1);
    assert!(
        final_role.effective_experience().unwrap()
            == before_role.effective_experience().unwrap()
                + source["Next4875HandInExperience"].as_u64().unwrap()
    );
    assert!(final_role.level == source["FinalLevel"].as_u64().unwrap() as u8);
    assert!(
        final_state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875])
    );
    assert!(
        final_state["accepted_quests"] == json!([]) && final_state["npc_quest_ready"] == json!({})
    );
    assert!(
        final_state["dungeon_reward_receipts"] == old_state["dungeon_reward_receipts"]
            && final_state["story_clear_entry"] == old_state["story_clear_entry"]
    );
    assert!(
        story_assets(&final_role) == story_assets(&before_role)
            && controlled_wallet(&final_role, "gold")
                == controlled_wallet(&before_role, "gold") + gold_reward
    );
    controlled_reply(&client.exchange(34, &next(34)), 34, false);
    assert!(snapshot(&mut sql) == after);
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
    );
    controlled_reply(&client.exchange(4, &[0, 0]), 4, true);
    let reselected = story_role(&snapshot(&mut sql));
    assert!(reselected.id == final_role.id && reselected.account_id == final_role.account_id);
    assert!(
        reselected.state().unwrap()["dungeon_reward_receipts"]
            == final_state["dungeon_reward_receipts"]
            && reselected.state().unwrap()["completed_quests"] == final_state["completed_quests"]
            && reselected.state().unwrap()["accepted_quests"] == json!([])
    );
    assert!(
        story_assets(&reselected) == story_assets(&final_role)
            && controlled_wallet(&reselected, "gold") == controlled_wallet(&final_role, "gold")
    );
    assert!(
        reselected.effective_experience().unwrap() == source["FinalExperience"].as_u64().unwrap()
            && controlled_fatigue(&reselected, clock.as_ref()) == 155
    );
    let available = dof100_native_host::quests::NativeQuestCatalog::pinned()
        .unwrap()
        .available(
            &reselected,
            &dof100_native_host::quests::QuestEnvironment {
                visible_events: &std::collections::BTreeSet::new(),
                sanctuary_week: -1,
            },
        )
        .unwrap()
        .contains(&3149);
    assert!(available == source["NextStoryAvailable"].as_bool().unwrap());
    drop(client);
    game.stop();
    println!(
        "NATIVE_CONTROLLED_3148_PASS rooms=6 kills=25 pickups={pickups} clear=1 ready=1 settled=1 card=1 handin=1 next4875=1 controlled-prior=true"
    );
}
