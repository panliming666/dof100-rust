//! Actual ordinary same-owner earned coat continuation after the genuine
//! original tutorial, 3145 combat/hand-in, and ready 4873 meeting.
//! No inventory/level/role eligibility is seeded or modified by the fixture.
include!("natural_3145_hand_in.rs");

const EARNED_COAT: u32 = 400080187;
const STARTER_COAT: u32 = 400080184;
const COAT_INTERNAL: u16 = 13;
const COAT_ACTOR: u16 = 14;

fn coat_signals(frames: &[Vec<u8>]) -> Vec<Value> {
    frames
        .iter()
        .filter(|frame| {
            frame.len() > 16
                && (frame[0] == 0 && [2, 13, 14, 19, 1880, 1879].contains(&op(frame))
                    || frame[0] == 1 && [4, 7, 19].contains(&op(frame)))
        })
        .map(|frame| {
            json!({"Class":frame[0],"Opcode":op(frame),
            "Success":(frame[0]==1).then_some(frame[16])})
        })
        .collect()
}

fn coat_body(slot: u16) -> Vec<u8> {
    let mut body = vec![0; 28];
    body[1..3].copy_from_slice(&slot.to_le_bytes());
    body[3..7].copy_from_slice(&EARNED_COAT.to_le_bytes());
    body[7..11].copy_from_slice(&1u32.to_le_bytes());
    body[11] = 3;
    body[12..14].copy_from_slice(&COAT_ACTOR.to_le_bytes());
    body[14..18].copy_from_slice(&STARTER_COAT.to_le_bytes());
    body
}

fn coat_ack(slot: u16) -> Vec<u8> {
    let mut body = vec![1, 0];
    body.extend(slot.to_le_bytes());
    body.extend(1u32.to_le_bytes());
    body.push(3);
    body.extend(COAT_ACTOR.to_le_bytes());
    body
}

fn coat_failure() -> Vec<u8> {
    let mut body = vec![0, 2, 0, 0, 3];
    body.extend(EARNED_COAT.to_le_bytes());
    body
}

fn coat_globals(value: &Value) -> Value {
    serde_json::from_str(value["Globals"].as_str().unwrap()).unwrap()
}

fn expect_coat_hero(before: &Value, owner: &str, role: u16) -> Value {
    let world = coat_globals(before);
    let mut arad: Value = serde_json::from_str(
        world["AdventureAccounts"][owner]["AradState"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    let heroes = arad["Roster"]["Heroes"].as_array_mut().unwrap();
    assert_eq!(heroes.len(), 1);
    let hero = &mut heroes[0];
    assert!(hero["Id"] == role && hero["Job"] == 9 && hero["Grow"] == 1 && hero["Grade"] == 5);
    let old = hero["BasePower"].as_i64().unwrap();
    assert!(old >= 2);
    hero["BasePower"] = json!(old.checked_add(22).unwrap());
    arad
}

// Read-only diagnosis of the already-observed isolated physical snapshots.
// The new cache below is a mathematical observation, not a session binding.
fn coat_observed_snapshot(value: &Value) -> dof100_native_host::store::NativeAccountSnapshot {
    let accounts = value["Accounts"].as_array().unwrap();
    assert_eq!(accounts.len(), 1);
    let characters = value["Characters"].as_array().unwrap();
    assert_eq!(characters.len(), 1);
    dof100_native_host::store::NativeAccountSnapshot {
        revision: value["Revision"].as_i64().unwrap(),
        globals: coat_globals(value),
        account: serde_json::from_str(accounts[0].as_str().unwrap()).unwrap(),
        characters: characters
            .iter()
            .map(|row| serde_json::from_str(row.as_str().unwrap()).unwrap())
            .collect(),
    }
}

fn diagnose_coat_hero(before: &Value, after: &Value, expected_hero: &Value, now: i64) {
    use dof100_native_host::{adventure_day, adventure_session::AdventureSession};
    use dof100_native_host::{
        arad_catalog::AradCatalog, arad_roster, arad_state::AradAccountState,
    };
    let old = coat_observed_snapshot(before);
    let new = coat_observed_snapshot(after);
    let current = &old.characters[0];
    let revision = match new.revision.checked_sub(old.revision) {
        Some(0) => "hero-revision-zero",
        Some(1) => "hero-revision-one",
        Some(2) => "hero-revision-two",
        _ => "hero-revision-other",
    };
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE {revision}");
    let prior_data = &old.globals["AdventureAccounts"][&old.account.id]["AradState"];
    let original = AradAccountState::read_native(prior_data.as_str()).unwrap();
    let catalog = AradCatalog::pinned().unwrap();
    let synced = arad_roster::synchronize_owned(&original, &new.characters, catalog, now)
        .and_then(|state| state.write_native())
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    println!(
        "NATIVE_NATURAL_3145_EARNED_COAT_STAGE {}",
        if synced.as_ref() == Some(expected_hero) {
            "hero-expected-sync"
        } else {
            "hero-other-sync"
        }
    );
    let campaign_day = i32::try_from(now.checked_add(7200).unwrap() / 86400).unwrap();
    let inactive_same_day = original.campaign.day == campaign_day
        && original.campaign.week == campaign_day / 7
        && original.campaign.runs.is_empty()
        && original.campaign.rest_until.values().all(|&end| end <= 0);
    if inactive_same_day {
        let normalized = adventure_day::arad_globals(&old, now, None)
            .is_ok_and(|globals| globals == old.globals);
        println!(
            "NATIVE_NATURAL_3145_EARNED_COAT_STAGE {}",
            if normalized {
                "hero-prior-normalized"
            } else {
                "hero-prior-not-normalized"
            }
        );
    } else {
        println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE hero-prior-campaign-other");
    }
    let Ok(cache) = AdventureSession::from_snapshot(&old, current.id, now) else {
        println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE hero-observation-unavailable");
        return;
    };
    let overview = adventure_day::warm_owner_overview(&old, current, &cache, now)
        .is_ok_and(|projection| projection.is_some());
    println!(
        "NATIVE_NATURAL_3145_EARNED_COAT_STAGE {}",
        if overview {
            "hero-prior-warm"
        } else {
            "hero-prior-not-warm"
        }
    );
    let projected = adventure_day::warm_owned_hero_power_change(&old, &new, &cache, now)
        .is_ok_and(|projection| projection.is_some());
    println!(
        "NATIVE_NATURAL_3145_EARNED_COAT_STAGE {}",
        if projected {
            "hero-pure-projection"
        } else {
            "hero-pure-no-projection"
        }
    );
}

// A read of the already-created test database, never an initialization,
// fixture seed, or secondary gameplay session. The original authenticated
// test owns the ordinary selected character and has just passed its barrier.
fn observed_actual_coat_fame(sql: &mut Conn, physical: &Value, expected: i32, source: &Value) {
    let own = story_role(physical);
    let required = |key| std::env::var(key).expect("isolated configuration");
    let database = required("NATURAL_PREFLIGHT_RUST_DATABASE");
    let user = required("NATURAL_PREFLIGHT_SQL_USER");
    let password = required("NATURAL_PREFLIGHT_SQL_PASSWORD");
    assert!(
        database
            .strip_prefix("dnf100_natural_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(
        temporary(&user, "cn100_audit_", 12)
            && temporary(&password, "", 48)
            && own.account_id == required("NATURAL_PREFLIGHT_OWNER")
            && temporary(&own.account_id, "natural_", 8)
    );
    let store = NativeMysqlStore::open(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password,
        )
        .unwrap(),
    )
    .unwrap();
    let view = store.account_snapshot(&own.account_id).unwrap();
    assert_eq!(Some(view.revision), physical["Revision"].as_i64());
    let actual = dof100_native_host::observe_existing_natural_coat_fame(&view, &own, Some(true))
        .unwrap()
        .expect("complete exact real plain fame");
    assert!(
        dof100_native_host::observe_existing_natural_coat_fame(&view, &own, None)
            .unwrap()
            .is_none()
    );
    assert!(
        actual.equipment_fame == expected
            && actual.collection_fame == 0
            && actual.total_fame == expected
            && actual.total_fame < 9500
            && actual.total_fame < 10600
    );
    assert!(
        source
            == &json!({"Equipped":expected==38,"Equipment":expected,
        "Collection":0,"Total":expected,"Missing":false,"NoWrite":true})
    );
    assert!(snapshot(sql) == *physical);
}

fn actual_earned_coat(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE story");
    actual_story(client, sql, clock, source);
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE hand-in");
    actual_hand_in(client, sql, clock, source);
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE prior");
    let summary = &source["EarnedCoat"];
    assert!(
        summary["Level"].as_u64().unwrap() >= 5
            && summary["Equipped"] == 1
            && summary["ReplayZero"] == 1
            && summary["Reselect"] == 1
    );
    let cases = source["CoatCases"].as_array().unwrap();
    let replies = source["CoatReplies"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    assert_eq!(replies.len(), 2);
    for (case, (name, opcode, zero)) in cases.iter().zip([
        ("earned-coat-current-move", 19, false),
        ("earned-coat-replay", 19, true),
        ("earned-coat-reselect-list", 7, false),
        ("earned-coat-reselect-role", 4, false),
    ]) {
        assert!(case["Name"] == name && case["Opcode"] == opcode && case["Zero"] == zero);
    }

    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE pre-image");
    let before = snapshot(sql);
    let fame = source
        .get("CoatFame")
        .map(|v| v.as_array().expect("actual original fame evidence"));
    if let Some(fame) = fame {
        assert_eq!(fame.len(), 2);
        println!("NATIVE_CAP_STG02_NATURAL_COAT_FAME_STAGE before");
        observed_actual_coat_fame(sql, &before, 16, &fame[0]);
    }
    let own = story_role(&before);
    assert!(own.job == 9 && own.level >= 5 && summary["Level"] == own.level);
    let mut expected = own.state().unwrap();
    assert!(
        expected["tutorial_finished"] == true
            && expected["completed_quests"] == json!([3145])
            && expected["accepted_quests"] == json!([4873])
            && expected["npc_quest_ready"] == json!({"4873":true})
    );
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE held");
    let inventory = expected["inventory"].as_array_mut().unwrap();
    let held = inventory
        .iter()
        .filter(|r| r[1] == EARNED_COAT)
        .collect::<Vec<_>>();
    assert_eq!(held.len(), 1);
    assert!(held[0].as_array().unwrap().len() == 3 && held[0][2] == 1);
    let slot = u16::try_from(held[0][0].as_u64().unwrap()).unwrap();
    assert!((9..=64).contains(&slot));
    assert_eq!(inventory.iter().filter(|r| r[0] == slot).count(), 1);
    let position = inventory.iter().position(|r| r[0] == slot).unwrap();
    inventory[position] = json!([slot, STARTER_COAT, 1]);
    inventory.sort_unstable_by_key(|r| r[0].as_i64().unwrap());

    let worn = expected["equipment"].as_array_mut().unwrap();
    assert_eq!(worn.iter().filter(|r| r[0] == COAT_INTERNAL).count(), 1);
    let position = worn.iter().position(|r| r[0] == COAT_INTERNAL).unwrap();
    assert!(worn[position] == json!([COAT_INTERNAL, STARTER_COAT]));
    worn[position] = json!([COAT_INTERNAL, EARNED_COAT]);
    worn.sort_unstable_by_key(|r| r[0].as_i64().unwrap());

    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE sidecars");
    let bag_key = slot.to_string();
    let worn_key = (65536 + u32::from(COAT_INTERNAL)).to_string();
    for name in ["equipment_craft", "unsealed", "change_ability"] {
        if let Some(map) = expected.get(name).filter(|v| !v.is_null()) {
            assert!(map.is_object() && map[&bag_key].is_null() && map[&worn_key].is_null());
        }
    }
    assert!(expected.get("skill_switch_cn").is_none());
    let durability = expected["durability"].as_object_mut().unwrap();
    let earned = durability
        .shift_remove(&bag_key)
        .expect("actual earned coat durability");
    assert!(earned == 40);
    let starter = durability.shift_remove(&worn_key);
    durability.insert(worn_key.clone(), earned);
    if let Some(starter) = starter {
        assert!(starter.as_i64().is_some_and(|d| d >= 0));
        durability.insert(bag_key, starter);
    }
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE prior-hero");
    let expected_hero = expect_coat_hero(&before, &own.account_id, own.id);

    // Source case-used bag position is observed from actual source request;
    // native chooses its own independently earned physical position.
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE source-replies");
    let source_request = decode(&cases[0]["Body"]);
    let source_slot = u16::from_le_bytes(source_request[1..3].try_into().unwrap());
    assert!((9..=64).contains(&source_slot) && source_request == coat_body(source_slot));
    let source_before = &cases[0]["Before"];
    let source_after = &cases[0]["After"];
    assert!(
        source_before["Inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == &json!([source_slot, EARNED_COAT, 1]))
            && source_before["Equipment"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r == &json!([COAT_INTERNAL, STARTER_COAT]))
    );
    assert!(
        source_after["Inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r == &json!([source_slot, STARTER_COAT, 1]))
            && source_after["Equipment"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r == &json!([COAT_INTERNAL, EARNED_COAT]))
    );
    assert!(replies[0]["Name"] == cases[0]["Name"] && replies[1]["Name"] == cases[1]["Name"]);
    assert!(decode(&replies[0]["Ack"]) == coat_ack(source_slot));
    assert!(decode(&replies[1]["Ack"]) == coat_failure() && replies[1]["Worn"].is_null());
    let source_worn = decode(&replies[0]["Worn"]);
    assert_eq!(source_worn.len(), 156);
    assert!(
        source_worn[..3] == [3, 1, 0]
            && u16::from_le_bytes(source_worn[3..5].try_into().unwrap()) == COAT_ACTOR
            && u32::from_le_bytes(source_worn[5..9].try_into().unwrap()) == EARNED_COAT
            && u32::from_le_bytes(source_worn[9..13].try_into().unwrap()) == 1
            && u16::from_le_bytes(source_worn[14..16].try_into().unwrap()) == 40
    );

    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE equip");
    let request = coat_body(slot);
    let frames = client.exchange(19, &request);
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE equip-exchanged");
    let native_signals = json!(coat_signals(&frames));
    let original_signals = &cases[0]["Signals"];
    let ack_status = frames
        .iter()
        .find(|f| f[0] == 1 && op(f) == 19)
        .and_then(|f| f.get(16).copied());
    let ack_phase = match ack_status {
        Some(1) => "equip-ack-success",
        Some(0) => "equip-ack-rejected",
        Some(_) => "equip-ack-other",
        None => "equip-ack-absent",
    };
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE {ack_phase}");
    for (opcode, mismatch) in [
        (2, "equip-actor-count"),
        (13, "equip-bag-count"),
        (14, "equip-worn-count"),
        (19, "equip-skill-count"),
        (1880, "equip-hero-count"),
        (1879, "equip-hero-profile-count"),
    ] {
        let count = |value: &Value| {
            value
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| f["Class"] == 0 && f["Opcode"] == opcode)
                .count()
        };
        if count(&native_signals) != count(original_signals) {
            println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE {mismatch}");
        }
    }
    println!(
        "NATIVE_NATURAL_3145_EARNED_COAT_STAGE {}",
        if &native_signals == original_signals {
            "equip-signals-match"
        } else {
            "equip-signals-mismatch"
        }
    );
    if ack_status == Some(1) && &native_signals != original_signals {
        println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE hero-observation");
        diagnose_coat_hero(
            &before,
            &snapshot(sql),
            &expected_hero,
            (clock.unix_millis().unwrap() / 1000) as i64,
        );
    }
    assert!(json!(coat_signals(&frames)) == cases[0]["Signals"]);
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE equip-ack");
    let ack = frames.iter().find(|f| f[0] == 1 && op(f) == 19).unwrap();
    assert!(ack[16..] == coat_ack(slot));
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE equip-worn");
    let delta = frames.iter().find(|f| f[0] == 0 && op(f) == 14).unwrap();
    assert!(delta[16..] == source_worn);
    let after = snapshot(sql);
    if let Some(fame) = fame {
        println!("NATIVE_CAP_STG02_NATURAL_COAT_FAME_STAGE after");
        observed_actual_coat_fame(sql, &after, 38, &fame[1]);
    }
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE physical");
    assert_eq!(
        after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        2
    );
    assert_eq!(
        cases[0]["AfterRevision"].as_i64().unwrap() - cases[0]["BeforeRevision"].as_i64().unwrap(),
        2
    );
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE physical-other");
    for field in ["Accounts", "Documents"] {
        assert!(before[field] == after[field]);
    }
    let equipped = story_role(&after);
    assert!(
        equipped.id == own.id
            && equipped.account_id == own.account_id
            && equipped.level == own.level
            && equipped.job == own.job
    );
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE physical-state");
    assert!(equipped.state().unwrap() == expected);

    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE hero");
    let before_world = coat_globals(&before);
    let mut after_world = coat_globals(&after);
    let actual_arad: Value = serde_json::from_str(
        after_world["AdventureAccounts"][&own.account_id]["AradState"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert!(actual_arad == expected_hero);
    after_world["AdventureAccounts"][&own.account_id]["AradState"] =
        before_world["AdventureAccounts"][&own.account_id]["AradState"].clone();
    assert!(before_world == after_world);

    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE replay");
    let reject = client.exchange(19, &request);
    assert!(json!(coat_signals(&reject)) == cases[1]["Signals"]);
    let ack = reject.iter().find(|f| f[0] == 1 && op(f) == 19).unwrap();
    assert!(ack[16..] == coat_failure() && snapshot(sql) == after);
    println!("NATIVE_NATURAL_3145_EARNED_COAT_STAGE reselect");
    let list = client.exchange(7, &[]);
    assert!(list.iter().any(|f| f[0] == 1 && op(f) == 7));
    let after_list = snapshot(sql);
    let selected = client.exchange(4, &[0, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f.get(16) == Some(&1))
    );
    let retained = snapshot(sql);
    let role = story_role(&retained);
    assert!(
        role.id == own.id && role.account_id == own.account_id && role.state().unwrap() == expected
    );
    for field in ["Accounts", "Documents", "Globals"] {
        assert!(retained[field] == after[field]);
    }
    for (case, (prior, next)) in cases[2..]
        .iter()
        .zip([(&after, &after_list), (&after_list, &retained)])
    {
        assert_eq!(
            next["Revision"].as_i64().unwrap() - prior["Revision"].as_i64().unwrap(),
            case["AfterRevision"].as_i64().unwrap() - case["BeforeRevision"].as_i64().unwrap()
        );
    }
    println!(
        "NATIVE_NATURAL_3145_EARNED_COAT_PASS actual_3145=1 earned_coat=1 level_minimum=5 equipped=1 hero_delta=22 replay_zero=1 reselect=1"
    );
    if fame.is_some() {
        println!(
            "NATIVE_CAP_STG02_NATURAL_COAT_FAME_PASS before=16 after=38 missing=0 read-only=2 threshold-attained=0"
        );
    }
}

#[test]
#[ignore = "actual fixed source and genuine ordinary earned coat only"]
fn actual_source_natural_3145_earned_coat() {
    run_precondition_with_pin(
        false,
        Some(actual_earned_coat),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}

fn actual_earned_coat_fame(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    assert_eq!(source["CoatFame"].as_array().unwrap().len(), 2);
    actual_earned_coat(client, sql, clock, source);
}

#[test]
#[ignore = "actual fixed source and genuine same-owner read-only equipment fame only"]
fn actual_source_natural_3145_earned_coat_fame() {
    run_precondition_with_pin(
        false,
        Some(actual_earned_coat_fame),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
