use dof100_content_reference::{
    REFERENCE_SOURCE_VERSION,
    danjin_journey_period_goals::{
        DanjinPeriodGoal, DanjinSourcePeriod, danjin_journey_period_goals, source_danjin_goal,
    },
};

use DanjinSourcePeriod::{Daily, ThursdayWeekly};

#[test]
fn all_nine_period_goals_match_the_original_source_order() {
    let expected = [
        (0, 1, Daily),
        (1, 3, Daily),
        (2, 100, Daily),
        (3, 3, Daily),
        (4, 3, ThursdayWeekly),
        (5, 20, ThursdayWeekly),
        (6, 15, ThursdayWeekly),
        (7, 2, ThursdayWeekly),
        (8, 4, ThursdayWeekly),
    ];
    assert_eq!(REFERENCE_SOURCE_VERSION, "100CN 1.2");
    let rows = danjin_journey_period_goals();
    assert_eq!(rows.len(), expected.len());
    for (row, (slot, goal, period)) in rows.iter().zip(expected) {
        let declared = DanjinPeriodGoal {
            slot,
            goal,
            period,
        };
        assert_eq!(*row, declared);
        assert_eq!(source_danjin_goal(slot), Some(declared));
    }
}

#[test]
fn period_labels_are_the_four_and_five_original_slot_groups() {
    let rows = danjin_journey_period_goals();
    assert!(rows[..4].iter().all(|row| row.period == Daily));
    assert!(rows[4..].iter().all(|row| row.period == ThursdayWeekly));
    assert_eq!(source_danjin_goal(3).unwrap().period, Daily);
    assert_eq!(source_danjin_goal(4).unwrap().period, ThursdayWeekly);
}

#[test]
fn absent_slots_do_not_synthesize_a_goal_or_period() {
    for slot in [9, 10, u32::MAX] {
        assert_eq!(source_danjin_goal(slot), None);
    }
}
