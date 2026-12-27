use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
    town_rest::{TownRestCache, TownRestClock, TownRestContext, update},
    town_rest_session::{profile, retreat_cache},
};
use serde_json::Value;

fn cache(value: &Value) -> Option<TownRestCache> {
    (!value.is_null()).then(|| serde_json::from_value(value.clone()).unwrap())
}
#[test]
#[ignore = "actual original profile hooks and ordinary C42 published rest cache; GitHub Actions only"]
fn actual_csharp_town_rest_session_profile_and_retreat_publish_once() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut profiles = 0;
    for case in source["Game"]["TownRest"]["Cases"].as_array().unwrap() {
        if case["Action"] != "profile" {
            continue;
        }
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let before = cache(&case["CacheBefore"]);
        let wanted = cache(&case["CacheAfter"]);
        let begin = case["TickBefore"].as_i64().unwrap();
        let end = case["TickAfter"].as_i64().unwrap();
        let matched = (begin..=end).any(|tick| {
            let actual = profile(
                (case["Selected"] == true).then_some(&row),
                case["Phase"].as_str().unwrap(),
                before.as_ref(),
                tick,
                case["Nonempty"].as_bool().unwrap(),
            )
            .unwrap();
            match (&actual, &wanted) {
                (None, None) => true,
                (Some(a), Some(e)) => {
                    a.character == e.character
                        && a.left_ms == e.left_ms
                        && a.running == e.running
                        && a.display == e.display
                        && ((a.tick == e.tick)
                            || (begin..=end).contains(&a.tick) && (begin..=end).contains(&e.tick))
                }
                _ => false,
            }
        });
        assert!(matched, "actual full-profile hook {}", case["Name"]);
        assert!(case["Frames"].as_array().unwrap().is_empty());
        profiles += 1;
    }
    assert_eq!(profiles, 4);
    let account: dof100_native_host::store::AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut retreats = 0;
    for case in source["Game"]["OrdinaryThreeExit"]["Cases"]
        .as_array()
        .unwrap()
    {
        // This is the original private timer after real DispatchAsync. It
        // independently witnesses the wrapper's N4, including raw legacy 9999.
        let expected = &case["RestAfter"];
        if expected["LeftMs"] != 600000 || expected["Running"] != true || expected["Display"] != 50
        {
            continue;
        }
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let published = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| STANDARD.decode(frame.as_str().unwrap()).unwrap())
            .filter(|frame| frame[0] == 0 && u16::from_le_bytes([frame[1], frame[2]]) == 4)
            .map(|frame| EntryPacket {
                class: 0,
                opcode: 4,
                body: frame[16..].to_vec(),
                compressed: false,
            })
            .collect::<Vec<_>>();
        assert_eq!(published.len(), 1);
        let actual = retreat_cache(&row, None, Some(600), &published, 700000)
            .unwrap()
            .unwrap();
        assert_eq!(
            actual.character,
            expected["Character"].as_u64().unwrap() as u16
        );
        assert_eq!(actual.left_ms, expected["LeftMs"].as_i64().unwrap());
        assert_eq!(actual.running, expected["Running"].as_bool().unwrap());
        assert_eq!(actual.display, expected["Display"].as_i64().unwrap() as i32);
        let snapshot = dof100_native_host::store::NativeAccountSnapshot {
            revision: 0,
            account: account.clone(),
            characters: vec![row.clone()],
            globals: case["AfterWorld"].clone(),
        };
        let context = TownRestContext {
            phase: "Town",
            current_owner: true,
            clock: TownRestClock {
                current_tick: 700000,
                reset_tick: 700000,
            },
            now: case["Now"].as_i64().unwrap(),
            store_ok: true,
        };
        let post = update(&snapshot, Some(&row), Some(&actual), &context).unwrap();
        assert!(
            post.packets.is_empty(),
            "C42 already published its actual N4 exactly once"
        );
        assert_eq!(post.cache, Some(actual));
        assert!(post.candidate.is_none());
        let pending = retreat_cache(&row, None, Some(600), &[], 700000).unwrap();
        let generated = update(&snapshot, Some(&row), pending.as_ref(), &context).unwrap();
        assert_eq!(generated.packets.len(), 1);
        assert_eq!(generated.packets[0].body, [50]);
        // Invalid assembly is rejected rather than erasing an unrelated N4.
        let invalid = [EntryPacket {
            class: 0,
            opcode: 4,
            body: vec![100],
            compressed: false,
        }];
        assert!(matches!(
            retreat_cache(&row, None, Some(600), &invalid, 700000),
            Err(StoreError::InvalidRecord)
        ));
        assert!(matches!(
            retreat_cache(&row, None, Some(599), &published, 700000),
            Err(StoreError::InvalidRecord)
        ));
        retreats += 1;
    }
    assert!(retreats >= 3);
    println!(
        "NATIVE_TOWN_REST_PROFILE_RETREAT_CSHARP_PASS profiles=4 actual-c42-retreats={retreats} published-N4=source only-once=exact omitted-N4=global-update raw-stored-seconds=preserved"
    );
}

#[test]
#[ignore = "actual ordinary C42 to readiness appearance and next heartbeat; GitHub Actions only"]
fn actual_csharp_town_rest_exit_readiness_profile_then_next_heartbeat() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownRestExitReadiness"];
    let account: dof100_native_host::store::AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let chains = data["Chains"].as_array().unwrap();
    assert_eq!(chains.len(), 2);
    let stamina_frames = |frames: &Value| -> Vec<Vec<u8>> {
        frames
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| STANDARD.decode(frame.as_str().unwrap()).unwrap())
            .filter(|frame| frame[0] == 0 && u16::from_le_bytes([frame[1], frame[2]]) == 4)
            .map(|frame| frame[16..].to_vec())
            .collect()
    };
    for chain in chains {
        let steps = chain["Steps"].as_array().unwrap();
        assert_eq!(steps.len(), 7);
        assert_eq!(steps[3]["Opcode"], 42);
        assert_eq!(steps[3]["CacheAfter"]["Display"], 50);
        assert_eq!(steps[3]["PendingAfter"], true);
        assert_eq!(stamina_frames(&steps[3]["CoreFrames"]), [vec![50]]);
        let readiness = &steps[4];
        assert_eq!(readiness["PendingBefore"], true);
        assert_eq!(readiness["PendingAfter"], false);
        assert_eq!(readiness["CoreCache"]["Display"], 50);
        assert_eq!(readiness["CacheAfter"]["Display"], -1);
        assert!(stamina_frames(&readiness["CoreFrames"]).is_empty());
        assert!(stamina_frames(&readiness["AppearanceFrames"]).is_empty());
        assert!(
            readiness["AppearanceFrames"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|f| {
                    let b = STANDARD.decode(f.as_str().unwrap()).unwrap();
                    b[0] == 0 && u16::from_le_bytes([b[1], b[2]]) == 2
                })
                .count()
                >= 2
        );
        let row: CharacterRecord = serde_json::from_value(readiness["Final"].clone()).unwrap();
        let core_cache = cache(&readiness["CoreCache"]);
        let refreshed = profile(
            Some(&row),
            "Town",
            core_cache.as_ref(),
            readiness["CoreTickAfter"].as_i64().unwrap(),
            true,
        )
        .unwrap();
        assert_eq!(refreshed, cache(&readiness["CacheAfter"]));
        for (offset, step) in steps[5..].iter().enumerate() {
            assert_eq!(step["Opcode"], 1715);
            let row: CharacterRecord = serde_json::from_value(step["Input"].clone()).unwrap();
            let before = cache(&step["CacheBefore"]);
            let snapshot = dof100_native_host::store::NativeAccountSnapshot {
                revision: 0,
                account: account.clone(),
                characters: vec![row.clone()],
                globals: data["Worlds"][step["WorldIndex"].as_u64().unwrap() as usize].clone(),
            };
            let begin = step["TickBefore"].as_i64().unwrap();
            let end = step["CoreTickAfter"].as_i64().unwrap();
            let source_frames = stamina_frames(&step["CoreFrames"]);
            assert!((begin..=end).any(|tick| {
                let actual = update(
                    &snapshot,
                    Some(&row),
                    before.as_ref(),
                    &TownRestContext {
                        phase: "Town",
                        current_owner: true,
                        clock: TownRestClock {
                            current_tick: tick,
                            reset_tick: end,
                        },
                        now: step["Now"].as_i64().unwrap(),
                        store_ok: true,
                    },
                )
                .unwrap();
                actual
                    .packets
                    .iter()
                    .map(|packet| packet.body.clone())
                    .collect::<Vec<_>>()
                    == source_frames
                    && actual.cache == cache(&step["CoreCache"])
            }));
            assert_eq!(step["CoreCache"], step["CacheAfter"]);
            assert_eq!(
                source_frames,
                if offset == 0 { vec![vec![50]] } else { vec![] }
            );
            assert!(step["AppearanceFrames"].as_array().unwrap().is_empty());
        }
    }
    println!(
        "NATIVE_TOWN_REST_EXIT_READINESS_CSHARP_PASS chains=2 ready=143-or-short1715 order=core-update-then-appearance display-after-appearance=-1 next-heartbeat-N4=once repeat-N4=zero actual-profile-fields=preserved"
    );
}
