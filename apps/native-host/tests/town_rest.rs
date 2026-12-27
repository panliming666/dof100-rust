use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_rest::{
        TownRestCache, TownRestClock, TownRestContext, TownRestPlan, leave, on_profile, plan9,
        prices, rest_seconds, stamina, update,
    },
};
use serde_json::Value;

#[test]
#[ignore = "original private TownRest.Current/Reset, stamina and durable reader; GitHub Actions only"]
fn actual_csharp_town_rest_clock_rounding_reset_stamina_and_raw_reader() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownRestClock"];
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 154);
    for case in cases {
        let input: TownRestCache = serde_json::from_value(case["Input"].clone()).unwrap();
        let start = case["TickBefore"].as_i64().unwrap();
        let end = case["TickAfter"].as_i64().unwrap();
        assert!((start..=start + 30_000).contains(&end));
        assert!(
            (start..=end)
                .any(|tick| input.current(tick) == case["Seconds"].as_i64().unwrap() as i32),
            "original Current input={} window={start}..{end} expected={}",
            case["Input"],
            case["Seconds"]
        );
    }
    let resets = data["Resets"].as_array().unwrap();
    assert_eq!(resets.len(), 14);
    for case in resets {
        let expected: TownRestCache = serde_json::from_value(case["Final"].clone()).unwrap();
        let start = case["TickBefore"].as_i64().unwrap();
        let end = case["TickAfter"].as_i64().unwrap();
        assert!((start..=end).contains(&expected.tick));
        let mut actual = TownRestCache {
            character: expected.character,
            left_ms: 7,
            tick: -1,
            running: true,
            display: 5,
        };
        actual.reset(
            case["Seconds"].as_i64().unwrap() as i32,
            case["Running"].as_bool().unwrap(),
            expected.tick,
        );
        assert_eq!(actual, expected);
    }
    let readings = data["Readings"].as_array().unwrap();
    assert_eq!(readings.len(), 15);
    for case in readings {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        assert_eq!(
            i64::from(rest_seconds(&row).unwrap()),
            case["Seconds"].as_i64().unwrap(),
            "source raw reader {}",
            row.state_json
        );
    }
    let display = data["Metadata"]["Stamina"].as_array().unwrap();
    assert_eq!(display.len(), 616);
    for case in display {
        assert_eq!(
            u64::from(stamina(case["Seconds"].as_i64().unwrap() as i32)),
            case["Value"].as_u64().unwrap()
        );
    }
    assert_eq!(
        data["Metadata"]["Prices"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap())
            .collect::<Vec<_>>(),
        prices()
            .iter()
            .map(|&value| i64::from(value))
            .collect::<Vec<_>>()
    );
    println!(
        "NATIVE_TOWN_REST_CLOCK_CSHARP_PASS current=154 resets=14 readings=15 stamina=616 paused=exact ceil=source future-tick=source raw-string-and-float=source"
    );
}

fn cache(value: &Value) -> Option<TownRestCache> {
    if value.is_null() {
        None
    } else {
        Some(serde_json::from_value(value.clone()).unwrap())
    }
}
fn same_cache(
    actual: Option<&TownRestCache>,
    expected: &Value,
    input: Option<&TownRestCache>,
    source_input: Option<&TownRestCache>,
    start: i64,
    end: i64,
) -> bool {
    let expected = cache(expected);
    match (actual, expected) {
        (None, None) => true,
        (Some(actual), Some(expected)) => {
            actual.character == expected.character
                && actual.left_ms == expected.left_ms
                && actual.running == expected.running
                && actual.display == expected.display
                && ((Some(actual.tick) == input.map(|input| input.tick)
                    && Some(expected.tick) == source_input.map(|input| input.tick))
                    || (start..=end).contains(&actual.tick)
                        && (start..=end).contains(&expected.tick))
        }
        _ => false,
    }
}
fn frames(value: &Value) -> Vec<(u8, u16, Vec<u8>)> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|value| {
            let bytes = STANDARD.decode(value.as_str().unwrap()).unwrap();
            (
                bytes[0],
                u16::from_le_bytes([bytes[1], bytes[2]]),
                bytes[16..].to_vec(),
            )
        })
        .collect()
}
fn packets(plan: &TownRestPlan) -> Vec<(u8, u16, Vec<u8>)> {
    plan.packets
        .iter()
        .map(|packet| (packet.class, packet.opcode, packet.body.clone()))
        .collect()
}
fn snapshot(
    account: &AccountRecord,
    row: &CharacterRecord,
    globals: &Value,
) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: 0,
        account: account.clone(),
        globals: globals.clone(),
        characters: vec![row.clone()],
    }
}

#[test]
#[ignore = "real original UpdateTownRest, LeaveRest and ApplyTownRest, including failed storage; GitHub Actions only"]
fn actual_csharp_town_rest_pause_zero_leave_profile_and_failed_saves() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownRest"];
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 34);
    let mut saves = 0;
    let mut failed = 0;
    let mut profiles = 0;
    let mut left = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let before = cache(&case["CacheBefore"]);
        let globals = &data["Worlds"][case["WorldIndex"].as_u64().unwrap() as usize];
        let snap = snapshot(&account, &row, globals);
        let selected = case["Selected"].as_bool().unwrap();
        let owner = case["CurrentOwner"].as_bool().unwrap();
        let phase = case["Phase"].as_str().unwrap();
        let store_ok = case["StoreOk"].as_bool().unwrap();
        let now = case["Now"].as_i64().unwrap();
        let start = case["TickBefore"].as_i64().unwrap();
        let end = case["TickAfter"].as_i64().unwrap();
        assert!((start..=start + 30_000).contains(&end));
        let wanted = frames(&case["Frames"]);
        let mut failure = None;
        let matched=(start..=end).any(|tick|{
            let ctx=TownRestContext{phase,current_owner:owner,clock:TownRestClock{current_tick:tick,reset_tick:end},now,store_ok};
            let plan=match case["Action"].as_str().unwrap(){
                "update"=>update(&snap,selected.then_some(&row),before.as_ref(),&ctx).unwrap(),
                "leave"=>leave(&snap,Some(&row),case["Owner"].as_str().unwrap(),case["Character"].as_u64().unwrap() as u16,before.as_ref(),&ctx).unwrap(),
                "profile"=>TownRestPlan{character:selected.then(||row.clone()),cache:on_profile(selected.then_some(&row),phase,before.as_ref(),tick,case["Nonempty"].as_bool().unwrap()).unwrap(),packets:Vec::new(),candidate:None},
                _=>panic!("unknown source action"),
            };
            let same=plan.character.as_ref().is_none_or(|actual|actual.state().unwrap()==expected.state().unwrap())&&same_cache(plan.cache.as_ref(),&case["CacheAfter"],before.as_ref(),before.as_ref(),start,end)&&packets(&plan)==wanted;
            if !same&&failure.is_none(){failure=Some(serde_json::json!({"row":plan.character,"cache":plan.cache,"packets":packets(&plan)}));}same
        });
        assert!(
            matched,
            "original rest {} input={} before-cache={} expected={} cache={} frames={wanted:?} candidate={failure:?}",
            case["Name"], case["Input"], case["CacheBefore"], case["Final"], case["CacheAfter"]
        );
        assert_eq!(
            *globals,
            data["Worlds"][case["AfterWorldIndex"].as_u64().unwrap() as usize]
        );
        if row.state().unwrap() != expected.state().unwrap() {
            saves += 1;
        }
        if !store_ok {
            failed += 1;
        }
        if case["Action"] == "profile" {
            profiles += 1;
        }
        if case["Action"] == "leave" {
            left += 1;
        }
    }
    assert!(saves >= 3);
    assert_eq!((failed, profiles, left), (4, 4, 8));
    println!(
        "NATIVE_TOWN_REST_STATE_CSHARP_PASS cases=34 pause-resume=actual countdown-zero=durable save-failures=4 leave=8 profile=4 tick=trusted-window raw-key=source"
    );
}

#[test]
#[ignore = "real original C9 followed by UpdateTownRest, paid/free inactive failures and replays; GitHub Actions only"]
fn actual_csharp_town_stamina_paid_inactive_free_and_post_dispatch_order() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownRest"];
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = data["StaminaCases"].as_array().unwrap();
    assert_eq!(cases.len(), 60);
    let mut paid = 0;
    let mut duplicated_zero = 0;
    let mut rejected = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let expected_core: CharacterRecord =
            serde_json::from_value(case["CoreRow"].clone()).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let before = cache(&case["CacheBefore"]);
        let globals = &data["Worlds"][case["WorldIndex"].as_u64().unwrap() as usize];
        let snap = snapshot(&account, &row, globals);
        let selected = case["Selected"].as_bool().unwrap();
        let owner = case["CurrentOwner"].as_bool().unwrap();
        let phase = case["Phase"].as_str().unwrap();
        let store_ok = case["StoreOk"].as_bool().unwrap();
        let now = case["Now"].as_i64().unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let start = case["TickBefore"].as_i64().unwrap();
        let core_end = case["CoreTickAfter"].as_i64().unwrap();
        let post_start = case["PostTickBefore"].as_i64().unwrap();
        let end = case["TickAfter"].as_i64().unwrap();
        assert!((start..=start + 30_000).contains(&end));
        let wanted = frames(&case["Frames"]);
        let post_wanted = frames(&case["PostFrames"]);
        let mut failure = None;
        let matched=(start..=core_end).any(|tick|{
            let ctx=TownRestContext{phase,current_owner:owner,clock:TownRestClock{current_tick:tick,reset_tick:core_end},now,store_ok};let core=plan9(&snap,selected.then_some(&row),before.as_ref(),&body,&ctx).unwrap();
            if core.character.as_ref().is_some_and(|actual|actual.state().unwrap()!=expected_core.state().unwrap())||packets(&core)!=wanted||!same_cache(core.cache.as_ref(),&case["CoreCache"],before.as_ref(),before.as_ref(),start,core_end){if failure.is_none(){failure=Some(serde_json::json!({"core-row":core.character,"core-cache":core.cache,"core-packets":packets(&core)}));}return false;}
            let next=snapshot(&account,core.character.as_ref().unwrap_or(&row),globals);
            (post_start..=end).any(|post_tick|{
                let ctx=TownRestContext{phase,current_owner:owner,clock:TownRestClock{current_tick:post_tick,reset_tick:end},now,store_ok};let post=update(&next,core.character.as_ref(),core.cache.as_ref(),&ctx).unwrap();let same=post.character.as_ref().is_none_or(|actual|actual.state().unwrap()==expected.state().unwrap())&&packets(&post)==post_wanted&&same_cache(post.cache.as_ref(),&case["CacheAfter"],core.cache.as_ref(),cache(&case["CoreCache"]).as_ref(),post_start,end);
                if !same&&failure.is_none(){failure=Some(serde_json::json!({"post-row":post.character,"post-cache":post.cache,"post-packets":packets(&post)}));}same
            })
        });
        assert!(
            matched,
            "original C9 {} expected-core={} expected-final={} core-frames={wanted:?} post-frames={post_wanted:?} candidate={failure:?}",
            case["Name"], case["CoreRow"], case["Final"]
        );
        assert_eq!(
            *globals,
            data["Worlds"][case["CoreWorldIndex"].as_u64().unwrap() as usize]
        );
        assert_eq!(
            *globals,
            data["Worlds"][case["AfterWorldIndex"].as_u64().unwrap() as usize]
        );
        if wanted[0].2.first() == Some(&1) {
            paid += 1;
        } else {
            rejected += 1;
        }
        if wanted.iter().any(|frame| frame.1 == 4) && post_wanted.iter().any(|frame| frame.1 == 4) {
            duplicated_zero += 1;
        }
    }
    assert!(paid >= 10 && rejected > 30);
    assert_eq!(duplicated_zero, 1);
    println!(
        "NATIVE_TOWN_STAMINA_CSHARP_PASS cases=60 paid={paid} declined={rejected} inactive-free=126 source-level-price=actual zero-double-N4=1 repeat=source feedback=exact core-then-update=exact"
    );
}
