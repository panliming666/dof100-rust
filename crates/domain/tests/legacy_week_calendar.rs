//! Detached original legacy-calendar metadata only, no activity or row update.
use dof100_domain::battle_pass::{
    BattlePassError, LegacyWeekCalendarObservation, observe_legacy_week_calendar,
};

fn at(day: i64) -> i64 {
    day * 86400 - 7200
}

#[test]
fn legacy_week_observes_original_thursday_and_rotation() {
    let cases = [
        (11, 11, 11, 11, at(11), 0, false),
        (11, 11, 11, 11, at(14) - 1, 0, false),
        (11, 11, 11, 11, at(14), 0, true),
        (131, 130, 11, 131, at(131), 17, false),
        (131, 130, 11, 131, at(133), 17, true),
        (138, 137, 11, 138, at(138), 0, false),
    ];
    for (day, week, anchor, login, now, rotation, crossed) in cases {
        assert_eq!(
            observe_legacy_week_calendar(day, week, anchor, login, now).unwrap(),
            LegacyWeekCalendarObservation {
                preserved_rotation: rotation,
                crossed_thursday: crossed,
            }
        );
    }
    assert_eq!(
        observe_legacy_week_calendar(14, 11, 11, 13, at(13)),
        Err(BattlePassError::FuturePeriod)
    );
    assert_eq!(
        observe_legacy_week_calendar(11, 11, 11, 14, at(13)),
        Err(BattlePassError::FuturePeriod)
    );
    assert_eq!(
        observe_legacy_week_calendar(-1, 11, 11, 11, at(13)),
        Err(BattlePassError::InvalidState)
    );
    assert_eq!(
        observe_legacy_week_calendar(11, 11, 11, 11, -1),
        Err(BattlePassError::InvalidTime)
    );
}
