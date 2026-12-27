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
