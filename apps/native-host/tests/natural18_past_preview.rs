// Same-run normal Lv18 current-owner read-only past-quest preview.
include!("natural_after_map8_lv18.rs");

fn actual_preview_after_natural18(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_natural18_after_map8(client, sql, clock, source);
    let summary = &source["Preview"];
    for key in [
        "ActualPreview",
        "ActualRepeat",
        "ZeroWrite",
        "SkyPrerequisitesPlanned",
    ] {
        assert_eq!(summary[key], true);
    }
    assert_eq!(summary["PlanCount"], 25);
    assert_eq!(summary["Plan"].as_array().unwrap().len(), 25);
    let (before, own, view) = map6_progress(sql, clock);
    assert!(own.job == 9 && own.level == 18 && view["Tutorial"] == true);
    assert!(view["Accepted"] == json!([]) && view["Completed"] == json!([3145]));
    assert_eq!(view["Exp"], source["Natural18"]["FinalExp"]);
    assert_eq!(view["Fatigue"], source["Natural18"]["FinalFatigue"]);
    for _ in 0..2 {
        let frames = client.exchange(1422, &[0; 4]);
        let acks: Vec<_> = frames
            .iter()
            .filter(|f| f[0] == 1 && op(f) == 1422)
            .collect();
        assert!(acks.len() == 1 && acks[0].len() == 17 && acks[0][15] == 0 && acks[0][16] == 1);
        assert!(
            snapshot(sql) == before,
            "actual preview whole physical zero write"
        );
    }
    println!(
        "NATIVE_NATURAL18_PAST_PREVIEW_PASS actual-preview=1 repeat=1 zero-write=1 no-task-submit=true no-acceleration=true"
    );
}

#[test]
#[ignore = "actual same-run normal Lv18 current-owner read-only preview"]
fn actual_source_natural18_past_preview() {
    run_precondition_with_pin(
        false,
        Some(actual_preview_after_natural18),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
