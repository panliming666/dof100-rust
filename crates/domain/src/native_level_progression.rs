//! Original cumulative character EXP and natural level-derived points.
//! Pure planning only; no reward, skill, currency, account or persistence writes.
pub const MAX_LEVEL: u8 = 100;

// Original CharStore.ExpThresholds. The last entry remains part of the source
// table; level 100 is reached at the penultimate entry.
const EXP_THRESHOLDS: [u64; 100] = [
    1000, 2035, 3315, 5260, 8500,
    13875, 22435, 35440, 54360, 80875,
    116875, 164460, 225940, 303835, 400875,
    520000, 720648, 952342, 1218958, 1524600,
    1873600, 2270518, 2720142, 3227488, 3797800,
    4436550, 5140590, 5928910, 6807990, 7784550,
    8865550, 10058190, 11369910, 12808390, 14381550,
    16097550, 18104758, 20283837, 22644333, 25196050,
    27949050, 30913653, 34100437, 37520238, 41184150,
    46014775, 51174583, 56678202, 62540578, 68776975,
    75402975, 82434478, 89887702, 97779183, 108015343,
    118830718, 130246758, 142285303, 154968583, 168319218,
    182360218, 197114983, 212607303, 228359324, 244631516,
    261440391, 278802719, 296735528, 315256104, 335553482,
    356459482, 377991744, 400168160, 423006874, 446526282,
    470745032, 495682024, 521356410, 547457770, 574575915,
    602736915, 631967170, 662293410, 693742695, 821159015,
    1026701515, 1236191595, 1449722135, 1732686583, 2021310320,
    2315706532, 2615990668, 2922280486, 3320457250, 3719032191,
    4118005308, 4517376603, 4917146074, 5317313722, 5717879547,
];

const SP_AWARDS: [u16; 100] = [
    0, 30, 30, 30, 30,
    30, 30, 30, 30, 30,
    60, 60, 60, 60, 60,
    60, 60, 60, 60, 60,
    90, 90, 90, 90, 90,
    90, 90, 90, 90, 90,
    120, 120, 120, 120, 120,
    120, 120, 120, 120, 120,
    120, 120, 120, 120, 120,
    120, 120, 120, 120, 120,
    150, 150, 150, 150, 150,
    150, 150, 150, 150, 150,
    180, 180, 180, 180, 180,
    180, 180, 180, 180, 180,
    210, 210, 210, 210, 210,
    210, 210, 210, 210, 210,
    240, 240, 240, 240, 240,
    240, 240, 240, 240, 240,
    270, 270, 270, 270, 270,
    270, 270, 270, 270, 270,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LevelProgressionError {
    InvalidLevel,
    InconsistentExperience,
}

/// Original cumulative threshold; invalid levels do not get silently clamped.
pub fn experience_for_level(level: u8) -> Result<u64, LevelProgressionError> {
    match level {
        1 => Ok(0),
        2..=MAX_LEVEL => Ok(EXP_THRESHOLDS[usize::from(level - 2)]),
        _ => Err(LevelProgressionError::InvalidLevel),
    }
}

/// Original cap at 100, including EXP beyond the last reachable level.
pub fn level_for_experience(total_exp: u64) -> u8 {
    let reached = EXP_THRESHOLDS.partition_point(|&threshold| threshold <= total_exp);
    (reached + 1).min(usize::from(MAX_LEVEL)) as u8
}

/// Level-derived point allowance, not available or spendable skill points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaturalPoints {
    pub sp: u16,
    pub tp: u8,
}

pub fn natural_points_for_level(level: u8) -> Result<NaturalPoints, LevelProgressionError> {
    if !(1..=MAX_LEVEL).contains(&level) {
        return Err(LevelProgressionError::InvalidLevel);
    }
    Ok(NaturalPoints {
        sp: SP_AWARDS[..usize::from(level)].iter().sum(),
        tp: level.saturating_sub(49),
    })
}

/// An internally consistent original level and cumulative EXP pair.
/// This value is not a persisted Character and does not prove an award event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginalLevelXp {
    level: u8,
    total_exp: u64,
}

impl OriginalLevelXp {
    /// Original level-one initialization.
    pub const fn level_one() -> Self {
        Self { level: 1, total_exp: 0 }
    }

    /// Strict restoration only: never converts legacy levels with missing EXP
    /// into original state or repairs inconsistent stores.
    pub fn restore(level: u8, total_exp: u64) -> Result<Self, LevelProgressionError> {
        experience_for_level(level)?;
        if level_for_experience(total_exp) != level {
            return Err(LevelProgressionError::InconsistentExperience);
        }
        Ok(Self { level, total_exp })
    }

    pub const fn level(self) -> u8 {
        self.level
    }

    pub const fn total_exp(self) -> u64 {
        self.total_exp
    }

    pub fn natural_points(self) -> NaturalPoints {
        // The level is validated at every constructor.
        NaturalPoints {
            sp: SP_AWARDS[..usize::from(self.level)].iter().sum(),
            tp: self.level.saturating_sub(49),
        }
    }

    /// Plan an already-determined, externally verified character EXP amount.
    /// No reward calculation or event authorization happens here.
    pub fn plan_verified_amount(self, amount: u64) -> LevelProgressionPlan {
        if self.level == MAX_LEVEL {
            return LevelProgressionPlan {
                before: self,
                after: self,
                applied_character_exp: 0,
                unhandled_at_cap: amount,
                unapplied_saturation: 0,
                natural_points_increase: NaturalPoints { sp: 0, tp: 0 },
            };
        }
        // Original C# saturates arithmetic, not EXP at the level 100 threshold.
        let total_exp = self.total_exp.saturating_add(amount);
        let after = Self { level: level_for_experience(total_exp), total_exp };
        let applied = total_exp - self.total_exp;
        let before_points = self.natural_points();
        let after_points = after.natural_points();
        LevelProgressionPlan {
            before: self,
            after,
            applied_character_exp: applied,
            unhandled_at_cap: 0,
            unapplied_saturation: amount - applied,
            natural_points_increase: NaturalPoints {
                sp: after_points.sp - before_points.sp,
                tp: after_points.tp - before_points.tp,
            },
        }
    }
}

/// Projection only; applying it to a character would require a separate
/// atomic service with original free-skill and related progression rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelProgressionPlan {
    pub before: OriginalLevelXp,
    pub after: OriginalLevelXp,
    pub applied_character_exp: u64,
    /// Incoming amount when the character was already at level 100.
    /// Not an account adventure or capsule credit.
    pub unhandled_at_cap: u64,
    /// Incoming amount that could not fit in the original u64 accumulator.
    pub unapplied_saturation: u64,
    pub natural_points_increase: NaturalPoints,
}
