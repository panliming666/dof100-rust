//! Actual single-owner natural story, extending the already verified local
//! source/host precondition. No new credential, network or replay helper.
include!("natural_3145_precondition.rs");
#[path = "support/story3145_ground.rs"]
mod story3145_ground;

fn story_role(snapshot: &Value) -> CharacterRecord {
    let rows = snapshot["Characters"].as_array().unwrap();
    assert_eq!(rows.len(), 1, "one actual selected role");
    serde_json::from_str(rows[0].as_str().unwrap()).unwrap()
}

fn story_ready(row: &CharacterRecord) -> bool {
    row.state().unwrap()["wisdom_map_ready"]["3145"] == true
}

fn story_assets(row: &CharacterRecord) -> std::collections::BTreeMap<u64, u64> {
    let state = row.state().unwrap();
    let mut assets = std::collections::BTreeMap::new();
    if let Some(rows) = state["inventory"].as_array() {
        for row in rows {
            let row = row.as_array().unwrap();
            assert_eq!(row.len(), 3);
            let item = row[1].as_u64().unwrap();
            let count = row[2].as_u64().unwrap();
            if item > 0 && count > 0 {
                *assets.entry(item).or_default() += count;
            }
        }
    }
    assets
}

fn story_projection(actual: &Value, expected: &Value, after_card: bool) {
    for key in [
        "Id",
        "Job",
        "Level",
        "Exp",
        "Fatigue",
        "Tutorial",
        "Accepted",
        "Completed",
        "Cera",
        "Equipment",
    ] {
        assert!(
            actual[key] == expected[key],
            "deterministic story projection"
        );
    }
    if !after_card {
        assert!(
            actual["Gold"] == expected["Gold"],
            "ordinary gold preserved"
        );
        assert!(
            actual["Inventory"] == expected["Inventory"],
            "ordinary non-pickup inventory preserved"
        );
    }
}

// The maximums are observed from the fixed source for the actually worn
// equipment, not a guessed or newly created item. The native roll is its own.
fn story_wear(
    before: &CharacterRecord,
    after: &CharacterRecord,
    first: bool,
    limits: &[Value],
) -> usize {
    let old = before.state().unwrap();
    let new = after.state().unwrap();
    assert!(old["equipment"] == new["equipment"]);
    let empty = serde_json::Map::new();
    let a = old["durability"].as_object().unwrap_or(&empty);
    let b = new["durability"].as_object().unwrap_or(&empty);
    let keys: std::collections::BTreeSet<_> = a.keys().chain(b.keys()).collect();
    let mut changes = 0;
    let mut armor = 0;
    for key in keys {
        if a.get(key) == b.get(key) {
            continue;
        }
        assert!(first, "only actual first room kill can wear equipment");
        let bound = limits
            .iter()
            .find(|limit| {
                let part = limit["Part"].as_i64().unwrap();
                (65536 + part).to_string() == key.as_str()
            })
            .expect("wear belongs to an actual equipped slot");
        let part = bound["Part"].as_i64().unwrap();
        assert!(matches!(part, 11 | 25 | 12..=16));
        let max = bound["Max"].as_i64().unwrap();
        let previous = a.get(key).and_then(Value::as_i64).unwrap_or(max).min(max);
        assert!(max > 0 && previous > 0);
        assert_eq!(
            b.get(key).and_then(Value::as_i64),
            Some(previous - 1),
            "one original durability step"
        );
        changes += 1;
        armor += usize::from((12..=16).contains(&part));
    }
    assert!(armor <= 1);
    changes
}

// The private same-run source cases are not an open-ended command script.
// Check all labels and command types first, with exactly six original rooms,
// 28 original legitimate enemy observations and no other operation.
fn story_fixture(cases: &[Value]) {
    fn take(cases: &[Value], at: &mut usize, name: &str, opcode: u16, body_len: usize) {
        let step = cases.get(*at).expect("fixed story case");
        assert!(step["Name"] == name && step["Opcode"] == opcode);
        assert_eq!(decode(&step["Body"]).len(), body_len);
        *at += 1;
    }
    let mut at = 0;
    let mut kills = 0;
    for room in 0..6 {
        take(cases, &mut at, &format!("story-load-{room}"), 37, 0);
        let mut room_kills = 0;
        loop {
            let expected = format!("story-fight-{kills}");
            if !cases.get(at).is_some_and(|step| step["Name"] == expected) {
                break;
            }
            take(cases, &mut at, &expected, 39, 38);
            kills += 1;
            room_kills += 1;
            assert!(kills <= 28);
            if kills == 1 || kills == 28 {
                take(cases, &mut at, &format!("story-repeat-{kills}"), 39, 38);
            }
        }
        assert!(room_kills > 0);
        if room < 5 {
            take(cases, &mut at, &format!("story-next-{room}"), 45, 64);
        }
    }
    assert_eq!(kills, 28);
    take(cases, &mut at, "story-settlement", 46, 16);
    take(cases, &mut at, "story-repeat-settlement", 46, 16);
    take(cases, &mut at, "story-return", 42, 0);
    take(cases, &mut at, "story-reselect-list", 7, 0);
    take(cases, &mut at, "story-reselect-role", 4, 2);
    assert_eq!(at, cases.len());
}

fn fixed_signal_labels(values: &[Value]) -> String {
    if values.is_empty() {
        return "empty".to_owned();
    }
    if values.len() > 32 {
        return "overflow".to_owned();
    }
    values
        .iter()
        .map(|value| {
            let opcode = value["Opcode"].as_u64().unwrap_or(0);
            match value["Class"].as_u64() {
                Some(0)
                    if [21, 23, 24, 27, 28, 29, 30, 31, 34, 35, 37, 38, 561].contains(&opcode) =>
                {
                    format!("n{opcode}")
                }
                Some(1)
                    if [4, 5, 15, 16, 31, 34, 37, 39, 42, 45, 46, 120, 475].contains(&opcode) =>
                {
                    let status = match value["Success"].as_u64() {
                        Some(1) => "ok",
                        Some(0) => "fail",
                        _ => "other",
                    };
                    format!("a{opcode}{status}")
                }
                _ => "other".to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn story_diagnostics(
    reselecting: bool,
    source: &[Value],
    native: &[Value],
    snapshot: &Value,
    own_id: u16,
    receipt_key: Option<&str>,
) {
    let scope = if reselecting { "RESELECT" } else { "RETURN" };
    let mismatch =
        if source == native {
            "none"
        } else if source.len() != native.len() {
            "count"
        } else if source.iter().zip(native).any(|(left, right)| {
            left["Class"] != right["Class"] || left["Opcode"] != right["Opcode"]
        }) {
            "kind-order"
        } else {
            "reply-status"
        };
    println!(
        "NATURAL_3145_{scope}_SIGNALS source={} native={} mismatch={mismatch}",
        fixed_signal_labels(source),
        fixed_signal_labels(native)
    );
    let current = snapshot["Characters"].as_array().and_then(|rows| {
        if rows.len() == 1 {
            serde_json::from_str::<CharacterRecord>(rows[0].as_str()?).ok()
        } else {
            None
        }
    });
    let same_role = current.as_ref().is_some_and(|row| row.id == own_id);
    let state = current.and_then(|row| row.state().ok());
    let same_entry = state.as_ref().zip(receipt_key).is_some_and(|(state, key)| {
        state["story_clear_entry"]
            .as_i64()
            .is_some_and(|entry| format!("card:{entry}") == key)
    });
    let receipt = state
        .as_ref()
        .zip(receipt_key)
        .is_some_and(|(state, key)| state["dungeon_reward_receipts"][key] == true);
    let no_pending = state.as_ref().is_some_and(|state| {
        state.get("pending_story_cards").is_none_or(|pending| {
            pending.is_null() || pending.as_object().is_some_and(|cards| cards.is_empty())
        })
    });
    println!(
        "NATURAL_3145_{scope}_PERSIST current={same_role} entry={same_entry} receipt={receipt} no-pending={no_pending}"
    );
}

fn verify_story_return_location(frames: &[Vec<u8>], source: &Value, own_id: u16) {
    assert!(
        source["Role"].as_u64() == Some(u64::from(own_id)),
        "actual own source role"
    );
    let town = u32::try_from(source["Town"].as_u64().unwrap()).unwrap();
    let area = u8::try_from(source["Area"].as_u64().unwrap()).unwrap();
    let x = u16::try_from(source["X"].as_i64().unwrap()).unwrap();
    let y = u16::try_from(source["Y"].as_i64().unwrap()).unwrap();
    let dir = u8::try_from(source["Dir"].as_u64().unwrap()).unwrap();
    assert!(town == 38 && area == 2 && x > 0 && y > 0 && dir <= 7);

    // Existing original UserArea and AreaUsersSelf are distinct layouts.
    // Compare only this private same-run current role's real return position.
    let mut area_payload = own_id.to_le_bytes().to_vec();
    area_payload.extend(town.to_le_bytes());
    area_payload.push(area);
    area_payload.extend(x.to_le_bytes());
    area_payload.extend(y.to_le_bytes());
    area_payload.extend([dir, 0]);
    let mut own_users = town.to_le_bytes().to_vec();
    own_users.push(area);
    own_users.extend(1u16.to_le_bytes());
    own_users.extend(own_id.to_le_bytes());
    own_users.extend(x.to_le_bytes());
    own_users.extend(y.to_le_bytes());
    own_users.extend([dir, 0, 1]);
    for (code, expected) in [(23, area_payload), (24, own_users)] {
        let mut matching = frames
            .iter()
            .filter(|frame| frame[0] == 0 && op(frame) == code);
        let frame = matching.next().expect("actual own return location");
        assert!(matching.next().is_none());
        assert!(
            frame.len() == 16 + expected.len() && frame[15] == 0 && frame[16..] == expected,
            "actual original own return location projection"
        );
    }
}

fn actual_story(client: &mut Client, sql: &mut Conn, clock: &SystemHostClock, source: &Value) {
    assert!(
        source["Rooms"] == 6
            && source["Kills"] == 28
            && source["Clear"] == 1
            && source["Ready"] == 1
            && source["Settled"] == 1
            && source["Card"] == 1
            && source["Reselect"] == 1,
        "same-run original successful source story"
    );
    let cases = source["StoryCases"].as_array().unwrap();
    let ready = source["StoryReadiness"].as_array().unwrap();
    let limits = source["WearLimits"].as_array().unwrap();
    assert_eq!(cases.len(), 46);
    assert_eq!(ready.len(), cases.len());
    story_fixture(cases);
    let admitted = source["Cases"].as_array().unwrap().last().unwrap();
    assert!(admitted["Name"] == "actual-story-entry");
    assert_eq!(
        decode(&admitted["Body"])[4],
        0,
        "actual original normal difficulty"
    );
    let mut kills = 0;
    let mut loads = 0;
    let mut clears = 0;
    let mut became_ready = 0;
    let mut wear = 0;
    let mut first = false;
    let mut claimed = false;
    let mut settled: Option<(String, u64, u64)> = None;
    let mut ground = story3145_ground::GroundObservation::new();
    let initial = story_role(&snapshot(sql));
    let original_id = initial.id;
    for (step, readiness) in cases.iter().zip(ready) {
        let name = step["Name"].as_str().unwrap();
        assert!(readiness["Name"] == name);
        println!("NATURAL_3145_STORY_CASE {name}");
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let before = snapshot(sql);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        story_projection(&progress(&before, now), &step["Before"], claimed);
        let prior = story_role(&before);
        assert_eq!(prior.id, original_id);
        assert_eq!(story_ready(&prior), readiness["Before"].as_bool().unwrap());

        let frames = client.exchange(opcode, &decode(&step["Body"]));
        let returning = name == "story-return";
        let reselecting = name == "story-reselect-role";
        let diagnosed = returning || reselecting;
        let observed = signals(&frames);
        if diagnosed {
            story_diagnostics(
                reselecting,
                step["Signals"].as_array().unwrap(),
                &observed,
                &snapshot(sql),
                original_id,
                settled.as_ref().map(|(key, _, _)| key.as_str()),
            );
        }
        println!("NATURAL_3145_STORY_CHECK {name} signals");
        assert!(
            json!(observed) == step["Signals"],
            "ordered source story signals"
        );
        if diagnosed {
            println!("NATURAL_3145_STORY_CHECK {name} map");
        }
        verify_map(&frames, step);
        if diagnosed {
            println!("NATURAL_3145_STORY_CHECK {name} capture");
        }
        let after = snapshot(sql);
        let role = story_role(&after);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        if returning {
            println!("NATURAL_3145_STORY_CHECK {name} location");
            assert!(step["Runtime"]["Phase"] == "Town");
            assert!(step["Runtime"]["Town"] == 38 && step["Runtime"]["Area"] == 2);
            verify_story_return_location(&frames, &source["StoryReturnLocation"], original_id);
        }
        if diagnosed {
            println!("NATURAL_3145_STORY_CHECK {name} projection");
        }
        story_projection(&progress(&after, now), &step["After"], claimed || returning);
        assert_eq!(role.id, original_id);
        if diagnosed {
            println!("NATURAL_3145_STORY_CHECK {name} ready");
        }
        assert_eq!(story_ready(&role), readiness["After"].as_bool().unwrap());

        if name.starts_with("story-load-") {
            loads += 1;
            first = true;
        }
        if name.starts_with("story-fight-") {
            println!("NATURAL_3145_STORY_CHECK {name} ground");
            ground.observe(step, &frames, false);
            kills += 1;
            wear += story_wear(&prior, &role, first, limits);
            first = false;
            let notices = signals(&frames);
            assert!(notices.iter().any(|s| s["Class"] == 0 && s["Opcode"] == 38));
            assert!(notices.iter().any(|s| s["Class"] == 0 && s["Opcode"] == 37));
            clears += notices
                .iter()
                .filter(|s| s["Class"] == 0 && s["Opcode"] == 31)
                .count();
            if kills == 28 {
                let ready_at = notices
                    .iter()
                    .position(|s| s["Class"] == 0 && s["Opcode"] == 561)
                    .unwrap();
                let clear_at = notices
                    .iter()
                    .position(|s| s["Class"] == 0 && s["Opcode"] == 31)
                    .unwrap();
                assert!(ready_at < clear_at && story_ready(&role));
                assert!(!story_ready(&prior));
                became_ready += 1;
            } else {
                assert!(!story_ready(&role));
            }
        }
        if name.starts_with("story-repeat-") && name != "story-repeat-settlement" {
            println!("NATURAL_3145_STORY_CHECK {name} ground");
            ground.observe(step, &frames, true);
        }
        if step["Zero"] == true {
            assert!(
                before == after,
                "native story duplicate altered physical state"
            );
        }
        let prior_state = prior.state().unwrap();
        let state = role.state().unwrap();
        if name == "story-settlement" {
            println!("NATURAL_3145_STORY_CHECK {name} reservation");
            assert!(story_ready(&role));
            let xp = state["exp"]
                .as_u64()
                .unwrap()
                .checked_sub(prior_state["exp"].as_u64().unwrap())
                .unwrap();
            assert_eq!(xp, source["ClearExperience"].as_u64().unwrap());
            let entry = state["story_clear_entry"].as_i64().unwrap();
            assert!(entry > 0 && prior_state["story_clear_entry"] != entry);
            let key = format!("card:{entry}");
            let reserved = state["pending_story_cards"].as_object().unwrap();
            assert_eq!(reserved.len(), 1);
            let card = reserved.get(&key).unwrap();
            let item = card["item"].as_u64().unwrap();
            let gold = card["gold"].as_u64().unwrap();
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
            assert!(state["dungeon_reward_receipts"].get(&key).is_none());
            settled = Some((key, item, gold));
        }
        if returning {
            println!("NATURAL_3145_STORY_CHECK {name} conservation");
            let (key, item, gold) = settled.as_ref().expect("actual own reserved card");
            let mut wanted = story_assets(&prior);
            *wanted.entry(*item).or_default() += 1;
            assert!(story_assets(&role) == wanted, "own free card exactly once");
            assert_eq!(
                state["gold"].as_u64().unwrap_or(0),
                prior_state["gold"].as_u64().unwrap_or(0) + gold
            );
            assert!(state["pending_story_cards"].get(key).is_none());
            assert!(state["dungeon_reward_receipts"][key] == true);
            claimed = true;
        } else {
            if reselecting {
                println!("NATURAL_3145_STORY_CHECK {name} conservation");
            }
            assert!(
                story_assets(&prior) == story_assets(&role),
                "no pickup or second card"
            );
            assert_eq!(
                state["gold"].as_u64().unwrap_or(0),
                prior_state["gold"].as_u64().unwrap_or(0),
                "no unrelated gold"
            );
        }
        if claimed {
            if reselecting {
                println!("NATURAL_3145_STORY_CHECK {name} receipt");
            }
            let (key, _, _) = settled.as_ref().unwrap();
            assert!(state["pending_story_cards"].get(key).is_none());
            assert!(state["dungeon_reward_receipts"][key] == true);
        }
    }
    assert!(loads == 6 && kills == 28 && clears == 1 && became_ready == 1 && claimed);
    assert!(story_ready(&story_role(&snapshot(sql))));
    let drops = ground.finish();
    println!(
        "NATIVE_NATURAL_3145_STORY_PASS rooms=6 kills=28 clear=1 ready=1 settled=1 card=1 reselect=1 drops={drops} wear={wear}"
    );
}

#[test]
#[ignore = "same-run exact source and own isolated native natural story only"]
fn actual_source_natural_3145_story() {
    run_precondition_with(false, Some(actual_story));
}
