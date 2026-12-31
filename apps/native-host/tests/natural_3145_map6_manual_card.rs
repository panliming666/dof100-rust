// Same-run fixed-source comparison of the successful ordinary map6 manual card.
// The genuine natural predecessor and actual map6 clear are replayed; each
// side uses its own frozen reward. No transport failure or full F042 claim.
include!("natural_3145_hand_in.rs");

fn map6_notice(frames: &[Vec<u8>], code: u16) -> Vec<u8> {
    let mut matching = frames.iter().filter(|f| f[0] == 0 && op(f) == code);
    let frame = matching.next().expect("actual normal notice");
    assert!(matching.next().is_none());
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

fn map6_has(frames: &[Vec<u8>], code: u16) -> bool {
    frames.iter().any(|f| f[0] == 0 && op(f) == code)
}

fn map6_ok(frames: &[Vec<u8>], code: u16) -> bool {
    frames
        .iter()
        .any(|f| f.len() > 16 && f[0] == 1 && op(f) == code && f[16] == 1)
}

fn card_reply(frames: &[Vec<u8>], code: u16) -> Vec<u8> {
    let mut matches = frames
        .iter()
        .filter(|f| f.len() > 16 && f[0] == 1 && op(f) == code);
    let body = matches.next().expect("actual manual card reply")[16..].to_vec();
    assert!(matches.next().is_none());
    body
}

fn card_owners(index: Option<usize>) -> Vec<u8> {
    let mut expected = vec![1];
    for i in 0..8 {
        expected.extend([if index == Some(i) { 0 } else { 255 }, 255, 0, 0]);
    }
    expected
}

fn expected_card_globals(before: &Value, own: &CharacterRecord, gold: u32, now: i64) -> Value {
    let mut globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    let previous = globals["AdventureAccounts"].get(&own.account_id);
    let account = dof100_native_host::adventure_account::normalized_account(previous, now).unwrap();
    let credited = dof100_native_host::challenges::ChallengeCatalog::pinned()
        .unwrap()
        .gain_gold(&account, i32::try_from(gold).unwrap(), now)
        .unwrap();
    let credited =
        dof100_native_host::adventure_account::account_challenges(previous, &credited, now)
            .unwrap();
    if !globals["AdventureAccounts"].is_object() {
        globals["AdventureAccounts"] = json!({});
    }
    globals["AdventureAccounts"][&own.account_id] = credited;
    globals
}

fn assert_manual_card_physical(
    before: &Value,
    after: &Value,
    settled: &CharacterRecord,
    claimed: &CharacterRecord,
    reward: (u32, u32),
    entry_bounds: (u64, u64),
    claim_bounds: (i64, i64),
) {
    let (item, gold) = reward;
    assert_eq!(
        after["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + 1
    );
    for key in ["Accounts", "Documents"] {
        assert!(before[key] == after[key], "account and document custody");
    }
    assert_eq!(before["Characters"].as_array().unwrap().len(), 1);
    assert_eq!(after["Characters"].as_array().unwrap().len(), 1);
    let prior_globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
    let actual_globals: Value = serde_json::from_str(after["Globals"].as_str().unwrap()).unwrap();
    let challenge = |globals: &Value| -> Value {
        let text = globals["AdventureAccounts"][&settled.account_id]["ChallengeState"]
            .as_str()
            .unwrap();
        if text.is_empty() {
            json!({})
        } else {
            serde_json::from_str(text).unwrap()
        }
    };
    let previous = challenge(&prior_globals);
    let observed = challenge(&actual_globals);
    let mut new_gold_completion = None;
    for rule in ["58", "59", "60"] {
        if previous["Finished"][rule].is_null()
            && let Some(at) = observed["Finished"][rule].as_i64()
        {
            assert!((claim_bounds.0..=claim_bounds.1).contains(&at));
            assert!(new_gold_completion.is_none_or(|saved| saved == at));
            new_gold_completion = Some(at);
        }
    }
    let expected = expected_card_globals(
        before,
        settled,
        gold,
        new_gold_completion.unwrap_or(claim_bounds.0),
    );
    if new_gold_completion.is_none() {
        assert!(expected == expected_card_globals(before, settled, gold, claim_bounds.1));
    }
    assert!(
        actual_globals == expected,
        "exact ordinary account gold fact"
    );

    let mut expected = settled.state().unwrap();
    let actual = claimed.state().unwrap();
    let prior_receipts = expected["dungeon_reward_receipts"].as_object_mut().unwrap();
    let observed = actual["dungeon_reward_receipts"].as_object().unwrap();
    let mut added = observed
        .iter()
        .filter(|(key, _)| !prior_receipts.contains_key(*key));
    let (key, value) = added.next().expect("one actual new card receipt");
    assert!(added.next().is_none() && value == true);
    let ticks: u64 = key.strip_prefix("card:").unwrap().parse().unwrap();
    let ticks_at = |ms: u64| 621_355_968_000_000_000u64 + ms * 10_000;
    assert!((ticks_at(entry_bounds.0)..=ticks_at(entry_bounds.1)).contains(&ticks));
    prior_receipts.insert(key.clone(), json!(true));

    let bag = expected["inventory"].as_array_mut().unwrap();
    let slot = (9..=64)
        .find(|slot| !bag.iter().any(|v| v[0].as_i64() == Some(*slot)))
        .expect("actual previously empty gear slot");
    assert!(
        bag.iter()
            .all(|v| v.as_array().is_some_and(|row| row.len() == 3))
    );
    bag.push(json!([slot, item, 1]));
    bag.sort_by_key(|v| v[0].as_i64().unwrap());
    let slot_key = slot.to_string();
    // This narrow actual natural image must have no conflicting legacy
    // sidecar in the new slot. Do not silently normalize any unrelated field.
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        assert!(expected[name].get(&slot_key).is_none_or(Value::is_null));
    }
    let catalog = dof100_native_host::ordinary3_cards::metadata().unwrap();
    let row = catalog["Items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Item"] == json!(item))
        .expect("actual frozen ordinary card item in original catalog");
    let maximum = row["Durability"].as_u64().unwrap();
    if maximum > 0 {
        if !expected["durability"].is_object() {
            expected["durability"] = json!({});
        }
        expected["durability"][slot_key] = json!(maximum);
    }
    if expected["talisman_inventory"].is_null() {
        expected["talisman_inventory"] = json!([]);
    }
    expected["gold"] = json!(expected["gold"].as_i64().unwrap() + i64::from(gold));
    assert!(actual == expected, "exact own gear gold receipt state");

    let mut same_role = settled.clone();
    same_role.state_json = claimed.state_json.clone();
    assert!(same_role == *claimed, "no other role field mutated");
}

fn map6_progress(sql: &mut Conn, clock: &SystemHostClock) -> (Value, CharacterRecord, Value) {
    let physical = snapshot(sql);
    let row = story_role(&physical);
    let view = progress(&physical, (clock.unix_millis().unwrap() / 1000) as i64);
    (physical, row, view)
}

fn actual_map6_after_hand_in(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_story(client, sql, clock, source);
    let position = actual_hand_in_mode(client, sql, clock, source, true)
        .expect("genuine natural hand-in return location");
    let expected_source = &source["Map6"];
    assert!(
        [
            "ActualNatural3145HandIn",
            "NoAcceptedQuest",
            "ActualMap6",
            "OneSettlement",
            "RealFreeCard",
            "SameOwnerReselect"
        ]
        .into_iter()
        .all(|key| expected_source[key] == true)
    );
    let manual = &source["F042"];
    assert!(
        [
            "ActualManualScroll",
            "ActualManualLayout",
            "ActualManualFreeCard",
            "ActualViewerPostPublication",
            "ActualDuplicateNoWrite",
            "SameOwnerReselect",
        ]
        .into_iter()
        .all(|key| manual[key] == true)
    );
    assert_eq!(manual["PreAckOrderingObserved"], false);
    assert_eq!(manual["FullF042Proved"], false);
    assert_eq!(expected_source["ActualRooms"], 7);
    assert_eq!(expected_source["ActualKills"], 63);
    println!("NATIVE_NATURAL_3145_MAP6_STAGE prior");
    let (_, own, original) = map6_progress(sql, clock);
    assert!(own.job == 9 && own.level >= 5 && original["Tutorial"] == true);
    assert!(original["Accepted"] == json!([]) && original["Completed"] == json!([3145]));
    assert_eq!(original["Level"], expected_source["PriorLevel"]);
    assert_eq!(original["Exp"], expected_source["PriorExp"]);
    assert_eq!(original["Fatigue"], expected_source["PriorFatigue"]);
    assert!(original["Fatigue"].as_i64().unwrap() > 0);
    let archive = own.state().unwrap()["dungeon_reward_receipts"].clone();
    assert!(archive.is_object());
    assert_eq!(position.town, 38);
    if position.area != 2 {
        let mut area = 38u32.to_le_bytes().to_vec();
        area.push(2);
        area.extend(1677u16.to_le_bytes());
        area.extend(222u16.to_le_bytes());
        area.push(5);
        let moved = client.exchange(36, &area);
        let selected = private_quest_isolation::actual_position(&moved, own.id);
        assert_eq!((selected.town, selected.area), (38, 2));
    }
    println!("NATIVE_NATURAL_3145_MAP6_STAGE selector");
    let selector = client.exchange(15, &[]);
    assert!(map6_ok(&selector, 15) && map6_has(&selector, 27));
    let (before_entry, before, before_view) = map6_progress(sql, clock);
    assert!(before.account_id == own.account_id);
    assert_eq!(before.id, own.id);
    assert!(
        before_view == original,
        "ordinary gate selection preserves prior role"
    );
    let mut selection = 6u32.to_le_bytes().to_vec();
    selection.push(0);
    println!("NATIVE_NATURAL_3145_MAP6_STAGE entry");
    let entry_start = clock.unix_millis().unwrap();
    let entered = client.exchange(16, &selection);
    let entry_end = clock.unix_millis().unwrap();
    assert!(map6_ok(&entered, 16) && map6_has(&entered, 29));
    let (paid_physical, paid, paid_view) = map6_progress(sql, clock);
    let fatigue = original["Fatigue"].as_i64().unwrap() - 1;
    assert_eq!(paid_view["Fatigue"], json!(fatigue));
    assert_eq!(paid_view["Fatigue"], expected_source["FinalFatigue"]);
    let mut expected_paid_view = original.clone();
    expected_paid_view["Fatigue"] = json!(fatigue);
    assert!(
        paid_view == expected_paid_view,
        "actual fee only in role projection"
    );
    assert!(paid.account_id == own.account_id);
    assert_eq!(paid.id, own.id);
    assert_eq!(
        paid_physical["Revision"].as_i64().unwrap(),
        before_entry["Revision"].as_i64().unwrap() + 1
    );
    // Only published, already-existing ordinary source metadata is used here.
    // Each actual N29 actor row is checked before that actor is used.
    let catalog: Value = serde_json::from_slice(dof100_native_host::ordinary_catalog::DUNGEON6)
        .expect("existing fixed ordinary source");
    let maps = [58562u32, 58563, 58564, 58565, 58566, 58567, 58568];
    let xs = [3u8, 2, 1, 2, 1, 0, 0];
    let ys = [2u8, 2, 2, 1, 1, 1, 0];
    let counts = [5usize, 7, 7, 9, 10, 10, 15];
    let visits = [0usize, 1, 2, 1, 3, 4, 5, 6];
    let records = catalog["Maps"].as_array().unwrap();
    assert_eq!(records.len(), maps.len());
    let mut seen = std::collections::BTreeSet::new();
    let mut kills = 0usize;
    let mut clear_notices = 0usize;
    for (visit, &index) in visits.iter().enumerate() {
        println!("NATIVE_NATURAL_3145_MAP6_STAGE room-{visit}");
        let map = maps[index];
        let record = records.iter().find(|r| r["Map"] == map).unwrap();
        let revisit = !seen.insert(map);
        let stable = snapshot(sql);
        let moved = if visit == 0 {
            entered.clone()
        } else {
            let mut move_body = [0u8; 64];
            move_body[0] = xs[index];
            move_body[1] = ys[index];
            let frames = client.exchange(45, &move_body);
            assert!(map6_ok(&frames, 45));
            frames
        };
        let panel = map6_notice(&moved, 29);
        let actors = record["Actors"].as_array().unwrap();
        assert_eq!(actors.len(), counts[index]);
        assert_eq!((panel[0], panel[1]), (xs[index], ys[index]));
        if revisit {
            let source_panel = decode(&record["Body29"]);
            let mut expected = vec![0u8; 16];
            expected[..13].copy_from_slice(&source_panel[..13]);
            expected[15] = 255;
            assert!(panel == expected, "exact cached map6 body");
        } else {
            assert!(panel.len() >= 23 + 22 * actors.len());
            assert_eq!(u32::from_le_bytes(panel[14..18].try_into().unwrap()), map);
            assert_eq!(usize::from(panel[18]), actors.len());
            for (i, actor) in actors.iter().enumerate() {
                let offset = 19 + 22 * i;
                assert_eq!(
                    u64::from(u16::from_le_bytes(
                        panel[offset + 6..offset + 8].try_into().unwrap()
                    )),
                    actor["Id"].as_u64().unwrap()
                );
                assert_eq!(
                    u64::from(u32::from_le_bytes(
                        panel[offset + 8..offset + 12].try_into().unwrap()
                    )),
                    actor["Code"].as_u64().unwrap()
                );
                assert_eq!(
                    u64::from(panel[offset + 12]),
                    actor["Level"].as_u64().unwrap()
                );
                assert_eq!(
                    u64::from(panel[offset + 13]),
                    actor["Kind"].as_u64().unwrap()
                );
                assert!(actor["Friend"] == false && actor["Special"] != 1);
            }
        }
        let loaded = client.exchange(37, &[]);
        assert!(map6_ok(&loaded, 37) && map6_has(&loaded, 30));
        assert!(
            snapshot(sql) == stable,
            "room load does not change physical records"
        );
        if revisit {
            continue;
        }
        for (i, actor) in actors.iter().enumerate() {
            let offset = 19 + 22 * i;
            let current_actor =
                u16::from_le_bytes(panel[offset + 6..offset + 8].try_into().unwrap());
            assert_eq!(u64::from(current_actor), actor["Id"].as_u64().unwrap());
            let (_, prior, prev) = map6_progress(sql, clock);
            let mut death = [0u8; 38];
            death[..4].copy_from_slice(&u32::from(current_actor).to_le_bytes());
            let died = client.exchange(39, &death);
            let ground = map6_notice(&died, 38);
            assert!(ground.len() >= 2);
            assert_eq!(
                u16::from_le_bytes(ground[..2].try_into().unwrap()),
                current_actor
            );
            let n37 = map6_notice(&died, 37);
            let (_, after, view) = map6_progress(sql, clock);
            assert_eq!(after.id, own.id);
            assert!(after.account_id == own.account_id);
            assert!(after.level < 100);
            assert!(n37.len() >= 9);
            assert_eq!(n37[0], after.level);
            assert_eq!(
                u64::from_le_bytes(n37[1..9].try_into().unwrap()),
                view["Exp"].as_u64().unwrap()
            );
            assert!(view["Exp"].as_u64().unwrap() > prev["Exp"].as_u64().unwrap());
            assert_eq!(view["Fatigue"], json!(fatigue));
            for key in ["Gold", "Cera", "Accepted", "Completed"] {
                assert_eq!(view[key], prev[key]);
            }
            assert!(
                story_assets(&after) == story_assets(&prior),
                "no unrequested pickup"
            );
            kills += 1;
            let terminal = kills == 63;
            let notices = died.iter().filter(|f| f[0] == 0 && op(f) == 31).count();
            assert_eq!(notices, usize::from(terminal));
            clear_notices += notices;
            if kills == 1 || terminal {
                let unchanged = snapshot(sql);
                let repeat = client.exchange(39, &death);
                assert!(
                    !repeat
                        .iter()
                        .any(|f| f[0] == 0 && matches!(op(f), 31 | 34 | 35))
                );
                assert!(snapshot(sql) == unchanged, "duplicate death zero write");
            }
        }
    }
    assert_eq!((seen.len(), kills, clear_notices), (7, 63, 1));
    println!("NATIVE_NATURAL_3145_MAP6_STAGE settlement");
    let (_, before_clear, clear_prior) = map6_progress(sql, clock);
    let result = client.exchange(46, &[0; 16]);
    assert!(map6_has(&result, 34) && map6_has(&result, 35) && !map6_ok(&result, 46));
    let reward = map6_notice(&result, 35);
    assert!(reward.len() >= 176 && reward[159] == 2);
    assert_eq!(u32::from_le_bytes(reward[160..164].try_into().unwrap()), 0);
    let clear_xp = u32::from_le_bytes(reward[..4].try_into().unwrap());
    let gold = u32::from_le_bytes(reward[164..168].try_into().unwrap());
    let item = u32::from_le_bytes(reward[168..172].try_into().unwrap());
    let count = u32::from_le_bytes(reward[172..176].try_into().unwrap());
    assert_eq!(
        u64::from(clear_xp),
        expected_source["ClearExperience"].as_u64().unwrap()
    );
    assert!(clear_xp > 0 && gold > 0 && item > 0 && count == 1);
    let (settled_physical, settled, settled_view) = map6_progress(sql, clock);
    assert_eq!(
        settled_view["Exp"].as_u64().unwrap(),
        clear_prior["Exp"].as_u64().unwrap() + u64::from(clear_xp)
    );
    for key in ["Gold", "Cera", "Fatigue", "Accepted", "Completed"] {
        assert_eq!(settled_view[key], clear_prior[key]);
    }
    assert!(
        story_assets(&settled) == story_assets(&before_clear),
        "settlement card not yet claimed"
    );
    let repeat = client.exchange(46, &[0; 16]);
    assert!(!map6_has(&repeat, 34) && !map6_has(&repeat, 35));
    assert!(
        snapshot(sql) == settled_physical,
        "duplicate settlement zero write"
    );
    println!("NATIVE_F042_MAP6_STAGE manual-scroll");
    let scroll = client.exchange(69, &[]);
    assert!(card_reply(&scroll, 69) == [1]);
    assert!(!map6_has(&scroll, 261) && snapshot(sql) == settled_physical);

    println!("NATIVE_F042_MAP6_STAGE manual-layout");
    let layout_started = std::time::Instant::now();
    let layout = client.exchange(70, &[]);
    let mut expected_layout = vec![1];
    expected_layout.extend(u16::try_from(fatigue).unwrap().to_le_bytes());
    expected_layout.extend([255; 14]);
    assert!(card_reply(&layout, 70) == expected_layout);
    assert!(map6_notice(&layout, 261) == [9] && snapshot(sql) == settled_physical);
    assert!(layout_started.elapsed() < Duration::from_millis(7500));

    println!("NATIVE_F042_MAP6_STAGE manual-free");
    let start_claim = (clock.unix_millis().unwrap() / 1000) as i64;
    let chosen = client.exchange(71, &[0]);
    let end_claim = (clock.unix_millis().unwrap() / 1000) as i64;
    assert!(layout_started.elapsed() < Duration::from_millis(7500));
    assert!(card_reply(&chosen, 71) == card_owners(Some(0)));
    // The ordinary success must include the actual gear and wallet updates
    // before its single owners ACK. This does not observe in-flight sets.
    let relevant = chosen
        .iter()
        .filter(|f| matches!((f[0], op(f)), (0, 14) | (1, 71)))
        .map(|f| (f[0], op(f)))
        .collect::<Vec<_>>();
    assert_eq!(relevant, [(0, 14), (0, 14), (1, 71)]);
    let (claimed_physical, claimed, claimed_view) = map6_progress(sql, clock);
    let updates = chosen
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 14)
        .collect::<Vec<_>>();
    assert_eq!(updates.len(), 2);
    let body = |frame: &[u8]| {
        if frame[15] == 1 {
            let mut bytes = Vec::new();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .read_to_end(&mut bytes)
                .unwrap();
            bytes
        } else {
            frame[16..].to_vec()
        }
    };
    let gear_update = body(updates[0]);
    assert_eq!(gear_update.len(), 156);
    assert!(gear_update[..3] == [0, 1, 0]);
    let gear_slot = u16::from_le_bytes(gear_update[3..5].try_into().unwrap());
    assert!(gear_update[5..9] == item.to_le_bytes());
    assert!(gear_update[9..13] == 1u32.to_le_bytes());
    assert!(
        claimed.state().unwrap()["inventory"]
            .as_array()
            .unwrap()
            .contains(&json!([gear_slot, item, 1]))
    );
    let mut expected_wallet = vec![0; 156];
    expected_wallet[1] = 1;
    expected_wallet[9..13].copy_from_slice(
        &u32::try_from(claimed_view["Gold"].as_i64().unwrap())
            .unwrap()
            .to_le_bytes(),
    );
    assert!(body(updates[1]) == expected_wallet);
    assert_manual_card_physical(
        &settled_physical,
        &claimed_physical,
        &settled,
        &claimed,
        (item, gold),
        (entry_start, entry_end),
        (start_claim, end_claim),
    );
    println!("NATIVE_F042_MAP6_STAGE manual-replay");
    let replay = client.exchange(71, &[0]);
    assert!(card_reply(&replay, 71) == card_owners(None));
    assert!(!map6_has(&replay, 14) && snapshot(sql) == claimed_physical);

    println!("NATIVE_NATURAL_3145_MAP6_STAGE return");
    let returned = client.exchange(42, &[]);
    assert!(map6_ok(&returned, 42));
    let home = private_quest_isolation::actual_position(&returned, own.id);
    assert_eq!((home.town, home.area), (38, 2));
    let (saved_physical, saved, saved_view) = map6_progress(sql, clock);
    assert!(
        saved_physical == claimed_physical,
        "return does not repeat manual reward"
    );
    assert_eq!(saved.id, own.id);
    assert!(saved.account_id == own.account_id);
    assert_eq!(saved_view["Level"], expected_source["FinalLevel"]);
    assert_eq!(saved_view["Exp"], expected_source["FinalExp"]);
    assert_eq!(saved_view["Exp"], settled_view["Exp"]);
    assert_eq!(
        saved_view["Exp"].as_u64().unwrap() - original["Exp"].as_u64().unwrap(),
        expected_source["ExperienceDelta"].as_u64().unwrap()
    );
    assert_eq!(
        saved_view["Gold"].as_i64().unwrap(),
        settled_view["Gold"].as_i64().unwrap() + i64::from(gold)
    );
    assert_eq!(saved_view["Cera"], settled_view["Cera"]);
    assert_eq!(saved_view["Fatigue"], json!(fatigue));
    assert!(saved_view["Accepted"] == json!([]) && saved_view["Completed"] == json!([3145]));
    let mut assets = story_assets(&settled);
    *assets.entry(u64::from(item)).or_default() += 1;
    assert!(story_assets(&saved) == assets, "own actual free card once");
    let saved_state = saved.state().unwrap();
    for (key, value) in archive.as_object().unwrap() {
        assert!(
            &saved_state["dungeon_reward_receipts"][key] == value,
            "prior receipt retained"
        );
    }
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7)
    );
    assert!(map6_ok(&client.exchange(4, &[0, 0]), 4));
    assert!(
        snapshot(sql) == saved_physical,
        "same owner reselect physical retention"
    );
    println!(
        "NATIVE_F042_ORDINARY_MAP6_POST_PUBLICATION_PASS actual-map6=1 real-manual-scroll=1 real-manual-layout=1 real-manual-free-card=1 viewer-post-publication=1 duplicate-zero=1 return-reselect-retained=1 pre-ack-ordering-observed=false full-f042=false no-acceleration=true"
    );
}

#[test]
#[ignore = "actual same-run fixed original and native natural ordinary map6 manual-card success only"]
fn actual_source_natural_3145_map6_manual_card() {
    run_precondition_with_pin(
        false,
        Some(actual_map6_after_hand_in),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
