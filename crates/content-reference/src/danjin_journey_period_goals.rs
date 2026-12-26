//! CN100 1.2 Danjin Journey period-goal source descriptions only.
//! DanjinJourney.Pvf.cs, Git blob 96a24100ca31f03ab50c61917bb3c57e827c16a3.
//! The original declarations distinguish daily slots 0..3 and
//! Thursday-weekly slots 4..8. No reset time is asserted.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DanjinSourcePeriod {
    Daily,
    ThursdayWeekly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DanjinPeriodGoal {
    pub slot: u32,
    pub goal: u32,
    pub period: DanjinSourcePeriod,
}

use DanjinSourcePeriod::{Daily, ThursdayWeekly};

const fn row(slot: u32, goal: u32, period: DanjinSourcePeriod) -> DanjinPeriodGoal {
    DanjinPeriodGoal {
        slot,
        goal,
        period,
    }
}

static ROWS: [DanjinPeriodGoal; 9] = [
    row(0, 1, Daily),
    row(1, 3, Daily),
    row(2, 100, Daily),
    row(3, 3, Daily),
    row(4, 3, ThursdayWeekly),
    row(5, 20, ThursdayWeekly),
    row(6, 15, ThursdayWeekly),
    row(7, 2, ThursdayWeekly),
    row(8, 4, ThursdayWeekly),
];

pub fn danjin_journey_period_goals() -> &'static [DanjinPeriodGoal] {
    &ROWS
}

/// Look up only a declared source slot; an unknown slot has no row.
pub fn source_danjin_goal(slot: u32) -> Option<DanjinPeriodGoal> {
    ROWS.iter().find(|row| row.slot == slot).copied()
}
