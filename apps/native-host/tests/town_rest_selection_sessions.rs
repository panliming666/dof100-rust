use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_rest::{TownRestCache, TownRestClock, TownRestContext, leave, rest_seconds, stamina},
};
use serde_json::Value;

fn rows(value: &Value) -> Vec<CharacterRecord> {
    serde_json::from_value(value.clone()).unwrap()
}
fn cache(value: &Value) -> Option<TownRestCache> {
    (!value.is_null()).then(|| serde_json::from_value(value.clone()).unwrap())
}
fn row(rows: &[CharacterRecord], id: u16) -> &CharacterRecord {
    rows.iter().find(|row| row.id == id).unwrap()
}
fn has_frame(value: &Value, class: u8, opcode: u16, body: &[u8]) -> bool {
    value.as_array().unwrap().iter().any(|frame| {
        let bytes = STANDARD.decode(frame.as_str().unwrap()).unwrap();
        bytes[0] == class
            && u16::from_le_bytes([bytes[1], bytes[2]]) == opcode
            && bytes[16..] == *body
    })
}

#[test]
#[ignore = "actual two-character C4/Register/Unregister/C7/close source lifecycle; GitHub Actions only"]
fn actual_csharp_town_rest_two_role_reselection_repeats_and_online_ids() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownRestSelectionSessions"];
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let chains = data["Chains"].as_array().unwrap();
    assert_eq!(chains.len(), 6);
    let mut independent = 0;
    let (
        mut selections,
        mut replacements,
        mut repeats,
        mut c7,
        mut disconnects,
        mut duplicate,
        mut faults,
        mut injections,
    ) = (0, 0, 0, 0, 0, 0, 0, 0);
    for chain in chains {
        let first = chain["First"].as_u64().unwrap() as u16;
        let second = chain["Second"].as_u64().unwrap() as u16;
        assert_ne!(first, second);
        for step in chain["Steps"].as_array().unwrap() {
            let action = step["Action"].as_str().unwrap();
            if action == "external-store-commit" {
                let before = rows(&step["RowsBefore"]);
                let after = rows(&step["RowsAfter"]);
                let selected_before: CharacterRecord =
                    serde_json::from_value(step["SelectedBefore"].clone()).unwrap();
                let selected_after: CharacterRecord =
                    serde_json::from_value(step["SelectedAfter"].clone()).unwrap();
                assert_eq!(selected_before, selected_after);
                assert_eq!(selected_before.id, first);
                assert_eq!(row(&after, first).state().unwrap()["gold"], 123456);
                assert_ne!(row(&before, first).state().unwrap()["gold"], 123456);
                assert_ne!(selected_after.state().unwrap()["gold"], 123456);
                independent += 1;
                continue;
            }
            if action == "trusted-elapsed" {
                let before = cache(&step["CacheBefore"]).unwrap();
                let after = cache(&step["CacheAfter"]).unwrap();
                assert_eq!(
                    (
                        before.character,
                        before.left_ms,
                        before.running,
                        before.display
                    ),
                    (after.character, after.left_ms, after.running, after.display)
                );
                assert_eq!(after.character, step["Selected"].as_u64().unwrap() as u16);
                assert_eq!(step["Millis"], 12001);
                injections += 1;
                continue;
            }
            let before = rows(&step["RowsBefore"]);
            let after = rows(&step["RowsAfter"]);
            assert_eq!(before.len(), 2);
            assert_eq!(after.len(), 2);
            let owned_before = step["OwnedBefore"].as_array().unwrap();
            let owned_after = step["OwnedAfter"].as_array().unwrap();
            assert!(
                owned_before.len() <= 1 && owned_after.len() <= 1,
                "normal source C4 explicitly unregisters before register"
            );
            let initial = cache(&step["CacheBefore"]);
            let final_cache = cache(&step["CacheAfter"]);
            if action == "duplicate-c4" {
                duplicate += 1;
                assert_eq!(step["Target"], "duplicate");
                assert_eq!(step["Error"]["Type"], "InvalidOperationException");
                assert!(
                    step["Error"]["Message"]
                        .as_str()
                        .unwrap()
                        .contains("active session")
                );
                assert!(owned_before.is_empty() && owned_after.is_empty());
                assert_eq!(step["MainOwnedBefore"], step["MainOwnedAfter"]);
                assert_eq!(step["MainOwnedAfter"], serde_json::json!([first]));
                assert_eq!(before, after);
                assert!(initial.is_none() && final_cache.is_none());
                assert!(step["Frames"].as_array().unwrap().is_empty());
                continue;
            }
            assert!(step["Error"].is_null());
            let is_selection = step["Opcode"] == 4;
            if is_selection {
                selections += 1;
                let requested = step["Requested"].as_u64().unwrap() as u16;
                assert_eq!(step["SelectedAfter"], requested);
                assert_eq!(owned_after, &vec![Value::from(requested)]);
                assert!(step["RosterIndex"].as_u64().is_some());
                let selected = row(&after, requested);
                let timer = final_cache.as_ref().unwrap();
                assert_eq!(timer.character, requested);
                assert_eq!(
                    timer.left_ms,
                    i64::from(rest_seconds(selected).unwrap()) * 1000
                );
                assert!(timer.running);
                assert_eq!(
                    timer.display,
                    i32::from(stamina(rest_seconds(selected).unwrap()))
                );
                assert!(step["Frames"].as_array().unwrap().iter().any(|frame| {
                    let bytes = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                    bytes[0] == 1 && u16::from_le_bytes([bytes[1], bytes[2]]) == 4 && bytes[16] == 1
                }));
                if owned_before.is_empty() {
                    continue;
                }
                if owned_before[0] == requested {
                    repeats += 1;
                } else {
                    replacements += 1;
                }
            } else if action == "c7" {
                c7 += 1;
                assert!(step["SelectedAfter"].is_null());
                assert!(owned_after.is_empty() && final_cache.is_none());
                assert!(has_frame(&step["Frames"], 1, 7, &[1, 0, 0, 0, 0]));
            } else if action == "disconnect" {
                disconnects += 1;
                assert_eq!(step["ReturnedRemoved"], step["OwnedBefore"]);
                assert_eq!(step["SelectedBefore"], step["SelectedAfter"]);
                assert!(owned_after.is_empty());
                assert!(step["Frames"].as_array().unwrap().is_empty());
                if owned_before.is_empty() {
                    assert_eq!(before, after);
                    assert!(initial.is_none() && final_cache.is_none());
                    assert_eq!(step["MainOwnedBefore"], step["MainOwnedAfter"]);
                    continue;
                }
                assert!(final_cache.is_none());
            } else {
                panic!("unknown original lifecycle step {action}");
            }
            let old = owned_before[0].as_u64().unwrap() as u16;
            let old_row = row(&before, old);
            let saved = row(&after, old);
            assert_eq!(initial.as_ref().unwrap().character, old);
            let begin = step["TickBefore"].as_i64().unwrap();
            let end = step["TickAfter"].as_i64().unwrap();
            let fault = step["Fault"].as_bool().unwrap();
            if fault {
                faults += 1;
                assert_eq!(before, after);
            } else {
                assert!(
                    rest_seconds(saved).unwrap() < rest_seconds(old_row).unwrap(),
                    "elapsed source timer is saved before replacing its online ID"
                );
            }
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                account: account.clone(),
                characters: before.clone(),
                globals: data["Worlds"][step["WorldIndex"].as_u64().unwrap() as usize].clone(),
            };
            assert!(
                (begin..=end).any(|tick| {
                    let plan = leave(
                        &snapshot,
                        Some(old_row),
                        &old_row.account_id,
                        old,
                        initial.as_ref(),
                        &TownRestContext {
                            phase: if action == "c7" {
                                "CharacterList"
                            } else {
                                "Town"
                            },
                            current_owner: action != "c7",
                            clock: TownRestClock {
                                current_tick: tick,
                                reset_tick: end,
                            },
                            now: step["Now"].as_i64().unwrap(),
                            store_ok: !fault,
                        },
                    )
                    .unwrap();
                    plan.cache.is_none()
                        && plan.packets.is_empty()
                        && rest_seconds(plan.character.as_ref().unwrap()).unwrap()
                            == rest_seconds(saved).unwrap()
                }),
                "source unregister/rest target {} {action}",
                chain["Name"]
            );
            if is_selection && old != step["Requested"].as_u64().unwrap() as u16 {
                assert_eq!(step["SelectedBefore"], old);
            }
        }
    }
    assert_eq!(
        (
            selections,
            replacements,
            repeats,
            c7,
            disconnects,
            duplicate,
            faults,
            injections
        ),
        (13, 5, 2, 2, 5, 1, 2, 13)
    );
    assert_eq!(independent, 1);
    println!(
        "NATIVE_TOWN_REST_SELECTION_SESSION_CSHARP_PASS chains=6 c4=13 selected-before-unregister=source direct-switch=5 repeat=2 c7=2 close=5 duplicate-login=actual-error failed-save=2 trusted-elapsed=13 owned-IDs=exact no-assumed-dual-login=verified"
    );
}
