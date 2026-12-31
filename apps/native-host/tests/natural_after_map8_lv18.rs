// Actual same-run fixed-source comparison of the bounded natural Lv18 continuation.
include!("natural_after_map7_map8.rs");

fn actual_natural18_after_map8(
    client: &mut Client,
    sql: &mut Conn,
    clock: &SystemHostClock,
    source: &Value,
) {
    actual_map8_after_map7(client, sql, clock, source);
    let summary = &source["Natural18"];
    let rounds = source["Map8Extra"]
        .as_array()
        .expect("actual source rounds");
    assert_eq!(summary["ActualRounds"], 5);
    assert_eq!(rounds.len(), 5);
    assert_eq!(summary["ReachedNatural18"], true);
    assert_eq!(summary["StopReason"], "level-observed");
    let (_, origin, origin_view) = map6_progress(sql, clock);
    assert_eq!(origin.level, 14);
    assert_eq!(origin_view["Level"], summary["PriorLevel"]);
    assert_eq!(origin_view["Exp"], summary["PriorExp"]);
    assert_eq!(origin_view["Fatigue"], summary["PriorFatigue"]);
    let started = std::time::Instant::now();
    let mut actual_rounds = 0usize;
    for expected in rounds.iter().take(5) {
        let (_, current, before) = map6_progress(sql, clock);
        assert!(current.account_id == origin.account_id);
        assert_eq!(current.id, origin.id);
        if current.level >= 18 {
            break;
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(600));
        assert!(before["Fatigue"].as_i64().unwrap() > 0);
        assert_eq!(before["Level"], expected["PriorLevel"]);
        assert_eq!(before["Exp"], expected["PriorExp"]);
        assert_eq!(before["Fatigue"], expected["PriorFatigue"]);
        println!("NATIVE_NATURAL18_STAGE round-{}", actual_rounds + 1);
        actual_current_map8(client, sql, clock, expected, true);
        let (_, saved, view) = map6_progress(sql, clock);
        assert!(saved.account_id == origin.account_id);
        assert_eq!(saved.id, origin.id);
        assert_eq!(view["Level"], expected["FinalLevel"]);
        assert_eq!(view["Exp"], expected["FinalExp"]);
        assert_eq!(view["Fatigue"], expected["FinalFatigue"]);
        actual_rounds += 1;
    }
    let (_, final_role, final_view) = map6_progress(sql, clock);
    assert!(final_role.account_id == origin.account_id);
    assert_eq!(final_role.id, origin.id);
    assert_eq!(actual_rounds, rounds.len());
    assert_eq!(actual_rounds, 5);
    assert!(final_role.level >= 18);
    assert_eq!(final_view["Level"], summary["FinalLevel"]);
    assert_eq!(final_view["Exp"], summary["FinalExp"]);
    assert_eq!(final_view["Fatigue"], summary["FinalFatigue"]);
    assert_eq!(
        final_view["Exp"].as_u64().unwrap() - origin_view["Exp"].as_u64().unwrap(),
        summary["ExperienceDelta"].as_u64().unwrap()
    );
    assert_eq!(
        origin_view["Fatigue"].as_i64().unwrap() - final_view["Fatigue"].as_i64().unwrap(),
        i64::try_from(actual_rounds).unwrap()
    );
    assert!(final_view["Accepted"] == json!([]) && final_view["Completed"] == json!([3145]));
    println!(
        "NATIVE_NATURAL18_COMPARE_PASS actual-extra-map8-rounds=5 rooms-per-round=7 enemies-per-round=61 reached-level18=1 no-task-submit=true no-acceleration=true"
    );
}

#[test]
#[ignore = "actual same-run fixed original and native bounded natural Lv18"]
fn actual_source_natural18_after_map8() {
    run_precondition_with_pin(
        false,
        Some(actual_natural18_after_map8),
        "fd72e69992bcdf9cf46257469944832420df8a28",
    );
}
