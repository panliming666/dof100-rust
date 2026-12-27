use dof100_native_host::{
    store::CharacterRecord,
    town_rest::{TownRestCache, rest_seconds, stamina},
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
    println!(
        "NATIVE_TOWN_REST_CLOCK_CSHARP_PASS current=154 resets=14 readings=15 stamina=616 paused=exact ceil=source future-tick=source raw-string-and-float=source"
    );
}
