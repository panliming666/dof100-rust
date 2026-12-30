//! Pure display fixtures; no event admission, progress increment or rewards.
#[path = "../src/native_pixel_side_missions.rs"]
mod native_pixel_side_missions;
use native_pixel_side_missions::{PIXEL_SIDE_MISSIONS, PixelMissionLedger, project};
use std::collections::BTreeMap;

#[test]
fn original_definition_order_and_distinct_daily_and_total_ids() {
    let daily = &PIXEL_SIDE_MISSIONS[..4];
    let total = &PIXEL_SIDE_MISSIONS[4..];
    assert!(daily.iter().all(|row| row.daily));
    assert!(total.iter().all(|row| !row.daily));
    assert_eq!(
        daily.iter().map(|row| row.id).collect::<Vec<_>>(),
        (0..4).collect::<Vec<_>>()
    );
    assert_eq!(
        total.iter().map(|row| row.id).collect::<Vec<_>>(),
        (0..18).collect::<Vec<_>>()
    );
    assert_eq!(
        daily
            .iter()
            .map(|row| (row.goal, row.count, row.gold))
            .collect::<Vec<_>>(),
        [(1, 40, 500), (1, 40, 500), (30, 40, 500), (1, 80, 1000)]
    );
    assert_eq!(
        total
            .iter()
            .map(|row| (row.goal, row.item, row.count, row.gold))
            .collect::<Vec<_>>(),
        vec![
            (5, 490020712, 50, 10000),
            (10, 490020712, 100, 20000),
            (15, 490020712, 150, 50000),
            (5, 490020712, 50, 10000),
            (10, 490020712, 100, 20000),
            (15, 490020866, 1, 50000),
            (1000, 490020712, 50, 1000),
            (2000, 490020712, 100, 7500),
            (3000, 490020712, 150, 15000),
            (1, 490020712, 50, 500),
            (1, 490020712, 100, 1000),
            (1, 490020767, 1, 5000),
            (1, 490020768, 1, 7500),
            (1, 490020774, 1, 10000),
            (1, 490020768, 1, 20000),
            (1, 490020788, 1, 30000),
            (1, 490020787, 1, 40000),
            (1, 490020775, 1, 50000),
        ]
    );
    assert_eq!(total[3].param, 29000);
    assert_eq!(total[4].param, 29000);
    assert_eq!(total[5].param, 29000);
    for (boss, row) in total[9..17].iter().enumerate() {
        assert_eq!(row.kind, "boss mission");
        assert_eq!(row.param, boss as i32);
    }
}

#[test]
fn absent_records_display_original_zero_values() {
    let ledger = PixelMissionLedger::default();
    for row in project(&ledger, 100) {
        assert_eq!(row.progress, 0);
        assert!(!row.claimed);
    }
}

#[test]
fn existing_different_daily_and_total_values_including_legacy_are_preserved() {
    let ledger = PixelMissionLedger {
        day: 10,
        today: BTreeMap::from([(0, 1), (1, -2), (2, 35), (5, 99)]),
        total: BTreeMap::from([(0, 4), (1, 7), (3, 9), (17, 1), (64, 999)]),
        daily_claims: 0b0101,
        once_claims: (1 << 1) | (1 << 17) | (1 << 63),
    };
    let before = ledger.clone();
    let rows = project(&ledger, 10);
    assert_eq!(
        rows[..4]
            .iter()
            .map(|row| (row.progress, row.claimed))
            .collect::<Vec<_>>(),
        [(1, true), (-2, false), (35, true), (0, false)]
    );
    assert_eq!((rows[4].progress, rows[4].claimed), (4, false));
    assert_eq!((rows[5].progress, rows[5].claimed), (7, true));
    assert_eq!((rows[7].progress, rows[7].claimed), (9, false));
    assert_eq!((rows[21].progress, rows[21].claimed), (1, true));
    assert_eq!(project(&ledger, 9), rows);
    assert_eq!(ledger, before);
}

#[test]
fn day_advance_only_resets_daily_projection_and_does_not_mutate_saved_ledger() {
    let ledger = PixelMissionLedger {
        day: 10,
        today: BTreeMap::from([(0, 1), (2, 30)]),
        total: BTreeMap::from([(0, 5), (17, 1)]),
        daily_claims: 0b1111,
        once_claims: (1 << 0) | (1 << 17),
    };
    let before = ledger.clone();
    let prior = project(&ledger, 10);
    let next = project(&ledger, 11);
    assert!(
        next[..4]
            .iter()
            .all(|row| row.progress == 0 && !row.claimed)
    );
    assert_eq!(&next[4..], &prior[4..]);
    assert_eq!(project(&ledger, 11), next);
    assert_eq!(ledger, before);
}
