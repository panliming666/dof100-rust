//! Fixed C# fd72 LukeNormal.cs (ordinary sequential hunts, NOT the historical raid).
//! Pure progression and display calculations only: no eligibility, admission,
//! charge, actual reward roll, persistence, packet sender or trusted evidence.
use crate::FatigueDay;

pub const GATE: u32 = 42;
pub const QUEST: u32 = 4872;
pub const DATA_CHIP: u32 = 10099829;
pub const BASE_CHIPS: u16 = 5;
pub const BASE_FATIGUE: u16 = 8;
pub const MINIMUM_LEVEL: u8 = 90;
pub const ORDER: [[u32; 7]; 2] = [
    [5054, 5055, 5056, 5057, 5059, 5064, 5061],
    [100000153, 100000154, 100000155, 5058, 5060, 5065, 5062],
];
const NAMES: [[&str; 7]; 2] = [
    [
        "诞生之圣所",
        "湮灭之圣所",
        "蔓延之圣所",
        "光明之祭坛",
        "力量之祭坛",
        "光之圣殿",
        "机械王座·明",
    ],
    [
        "诞生之圣所",
        "湮灭之圣所",
        "蔓延之圣所",
        "黑暗之祭坛",
        "智慧之祭坛",
        "暗之圣殿",
        "机械王座·暗",
    ],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredProgress {
    pub day: FatigueDay,
    /// Thursday 06:00 China, not the Saturday ticket expiry.
    pub week_start: FatigueDay,
    pub step: i32,
    pub weekly: i32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    day: FatigueDay,
    week_start: FatigueDay,
    side: usize,
    step: u8,
    weekly: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DisplayFields {
    pub step: u8,
    pub cleared_mask: u32,
    pub side_one_based: u32,
    pub available: u8,
    pub weekly: u16,
    pub closed: u8,
}

impl Progress {
    /// C# DateOnly.DayNumber is epoch-day plus 719162 (even).
    /// Unix epoch Thursday means multiples of seven are Thursday starts.
    pub fn at(now_unix_seconds: i64, prior: Option<StoredProgress>) -> Self {
        let day = FatigueDay::from_unix_seconds(now_unix_seconds);
        let ordinal = day.ordinal();
        let week_start = FatigueDay::from_ordinal(ordinal.div_euclid(7) * 7);
        let step = prior
            .filter(|p| p.day == day)
            .map_or(0, |p| p.step.clamp(0, 7) as u8);
        let weekly = prior
            .filter(|p| p.week_start == week_start)
            .map_or(0, |p| p.weekly.clamp(0, 2) as u8);
        Self {
            day,
            week_start,
            side: ordinal.rem_euclid(2) as usize,
            step,
            weekly,
        }
    }

    pub fn closed(self) -> bool {
        self.step == 7 || self.weekly >= 2
    }

    pub fn next(self) -> Option<u32> {
        (!self.closed()).then(|| ORDER[self.side][usize::from(self.step)])
    }

    /// N589 source field values only; no packet transport or generic availability.
    pub fn display(self) -> DisplayFields {
        DisplayFields {
            step: self.step,
            cleared_mask: (1u32 << self.step) - 1,
            side_one_based: (self.side + 1) as u32,
            available: u8::from(!self.closed()),
            weekly: u16::from(self.weekly),
            closed: u8::from(self.closed()),
        }
    }

    pub fn hint(self) -> String {
        if self.weekly >= 2 {
            "本周已完成 2 次。".to_owned()
        } else if self.step == 7 {
            "今日已完成。".to_owned()
        } else {
            format!(
                "{}路线 {}/7，下一站 {}。每图需要 5 个数据芯片和 8 点疲劳。",
                if self.side == 0 { "明" } else { "暗" },
                self.step,
                NAMES[self.side][usize::from(self.step)]
            )
        }
    }

    /// Existing settlement must separately know actual current player,
    /// ordinary route/boss defeat, quest and authoritative clear. This is
    /// only the source date/sequence arithmetic, never proof of a clear.
    /// Use the real entry time as in PlanLukeNormal, not the exit time.
    pub fn project_clear(self, observed_dungeon: u32) -> Option<ClearProjection> {
        if self.next() != Some(observed_dungeon) {
            return None;
        }
        let throne = self.step == 6;
        Some(ClearProjection {
            progress: StoredProgress {
                day: self.day,
                week_start: self.week_start,
                step: i32::from(self.step) + 1,
                weekly: i32::from(self.weekly) + i32::from(throne),
            },
            reward_stage: if throne {
                RewardStage::ThroneExistingSettlementOnly
            } else {
                RewardStage::None
            },
        })
    }

    /// Source Continuing's sequence condition only, not a session predicate.
    pub fn previous_in_open_sequence(self, dungeon: u32) -> bool {
        !self.closed() && self.step > 0 && ORDER[self.side][usize::from(self.step - 1)] == dungeon
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClearProjection {
    pub progress: StoredProgress,
    pub reward_stage: RewardStage,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewardStage {
    None,
    /// Existing settlement must own real RNG and atomic bag/outbox delivery.
    ThroneExistingSettlementOnly,
}

/// Source independent-drop metadata. Not a drop or inventory modification.
pub fn root_quantity_metadata(monster: u32) -> u16 {
    match monster {
        59873 | 56063 | 56700 | 59278 | 57155 | 59872 | 56674 => 10,
        56699 | 56698 => 20,
        56673 | 56067 | 56066 => 21,
        59098 | 57156 | 59099 | 56065 | 59096 | 59875 | 56166 | 59171 => 22,
        56068 | 59095 | 59874 => 40,
        66473 | 66467 => 58,
        _ => 0,
    }
}
/// Original weighted reward metadata, not a draw and not a grant.
pub const THRONE_BOX_WEIGHTS: [(u16, u32); 8] = [
    (4000, 10312643),
    (2500, 10312644),
    (2500, 10312645),
    (500, 10312646),
    (1, 10312642),
    (125, 10312640),
    (125, 10312647),
    (240, 10312641),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn p(day: i64, prior: Option<StoredProgress>) -> Progress {
        Progress::at(day * 86400 - 7200, prior)
    }

    #[test]
    fn both_exact_luke_routes_and_throne_only_weekly_projection() {
        for (day, exact) in [(0, ORDER[0]), (1, ORDER[1])] {
            let mut prior = None;
            for (step, dungeon) in exact.into_iter().enumerate() {
                let view = p(day, prior);
                assert_eq!(view.next(), Some(dungeon));
                assert_eq!(view.display().cleared_mask, (1 << step) - 1);
                assert_eq!(view.display().side_one_based, (day + 1) as u32);
                assert_eq!(view.project_clear(5063), None);
                let result = view.project_clear(dungeon).unwrap();
                assert_eq!(result.progress.step, step as i32 + 1);
                assert_eq!(result.progress.weekly, i32::from(step == 6));
                assert_eq!(
                    result.reward_stage,
                    if step == 6 {
                        RewardStage::ThroneExistingSettlementOnly
                    } else {
                        RewardStage::None
                    }
                );
                prior = Some(result.progress);
                assert_eq!(p(day, prior).project_clear(dungeon), None);
                assert_eq!(p(day, prior).previous_in_open_sequence(dungeon), step != 6);
            }
            let closed = p(day, prior);
            assert!(closed.closed());
            assert_eq!(closed.next(), None);
            assert_eq!(closed.hint(), "今日已完成。");
        }
    }

    #[test]
    fn china_day_and_thursday_week_reset_independently() {
        let before = Progress::at(-7201, None);
        let after = Progress::at(-7200, None);
        assert_eq!((before.next(), after.next()), (Some(100000153), Some(5054)));
        let old = StoredProgress {
            day: FatigueDay::from_ordinal(-1),
            week_start: FatigueDay::from_ordinal(-7),
            step: 7,
            weekly: 2,
        };
        assert!(p(-1, Some(old)).closed());
        assert_eq!(
            p(0, Some(old)).display(),
            DisplayFields {
                step: 0,
                cleared_mask: 0,
                side_one_based: 1,
                available: 1,
                weekly: 0,
                closed: 0
            }
        );
        let first = StoredProgress {
            day: FatigueDay::from_ordinal(0),
            week_start: FatigueDay::from_ordinal(0),
            step: 7,
            weekly: 1,
        };
        assert_eq!(p(1, Some(first)).display().weekly, 1);
        let second = StoredProgress {
            day: FatigueDay::from_ordinal(1),
            week_start: FatigueDay::from_ordinal(0),
            step: 7,
            weekly: 2,
        };
        assert_eq!(p(2, Some(second)).hint(), "本周已完成 2 次。");
        assert_eq!(p(2, Some(second)).next(), None);
        assert_eq!(p(7, Some(second)).next(), Some(100000153));
        let invalid = StoredProgress {
            step: -3,
            weekly: 8,
            ..first
        };
        assert_eq!(
            (
                p(0, Some(invalid)).display().step,
                p(0, Some(invalid)).display().weekly
            ),
            (0, 2)
        );
    }

    #[test]
    fn exact_existing_roots_and_throne_weights_metadata() {
        assert_eq!(root_quantity_metadata(59873), 10);
        assert_eq!(root_quantity_metadata(56698), 20);
        assert_eq!(root_quantity_metadata(56066), 21);
        assert_eq!(root_quantity_metadata(59171), 22);
        assert_eq!(root_quantity_metadata(59874), 40);
        assert_eq!(root_quantity_metadata(66467), 58);
        assert_eq!(root_quantity_metadata(0), 0);
        assert_eq!(
            THRONE_BOX_WEIGHTS
                .iter()
                .map(|x| u32::from(x.0))
                .sum::<u32>(),
            9991
        );
    }
}
