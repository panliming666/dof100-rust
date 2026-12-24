//! One coherent original fresh-role profile. No identity allocation or writes.
use crate::{
    DEFAULT_FATIGUE_LIMIT, FatigueDay,
    native_initial_career::{InitialCareer, InitialCareerError, initial_career},
    native_level_progression::OriginalLevelXp,
    native_starter_equipment::{
        NativeStarterEquipmentPlan, StarterEquipmentError, StarterSkillEvidence,
        plan_native_starter_equipment,
    },
};

// DateTimeOffset supports a last instant of year 9999. Original FatigueDay
// first converts to UTC+08, so leave space for that conversion.
const MAX_CREATION_UTC_SECONDS: i64 = 253402271999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreshRoleProfileError {
    InvalidCreationTime,
    Career(InitialCareerError),
    MissingRequiredStarterSkill,
    Equipment(StarterEquipmentError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FreshRoleLocation {
    town: u16,
    area: u8,
    x: u16,
    y: u16,
}

impl FreshRoleLocation {
    pub fn town(self) -> u16 {
        self.town
    }
    pub fn area(self) -> u8 {
        self.area
    }
    pub fn x(self) -> u16 {
        self.x
    }
    pub fn y(self) -> u16 {
        self.y
    }
}

/// The original NewState values from one coherent career and clock sample.
/// Not a Character, authenticated account, or persisted native quest ledger.
/// All fields are derived together; no supplied skill evidence or restore path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeFreshRoleProfile {
    career: InitialCareer,
    starter_equipment: NativeStarterEquipmentPlan,
    progression: OriginalLevelXp,
    created_utc_seconds: i64,
    fatigue_day: FatigueDay,
}

/// Create an immutable profile from an original creation career and a trusted
/// service clock sample (not a client packet). This is a pure proposal; a
/// future atomic birth transaction must bind the actual identity and clock.
pub fn plan_native_fresh_role(
    job: u8,
    raw_branch: u8,
    created_utc_seconds: i64,
) -> Result<NativeFreshRoleProfile, FreshRoleProfileError> {
    use FreshRoleProfileError as E;
    if !(0..=MAX_CREATION_UTC_SECONDS).contains(&created_utc_seconds) {
        return Err(E::InvalidCreationTime);
    }
    let career = initial_career(job, raw_branch).map_err(E::Career)?;
    // The two exact original light-weapon starter kits require a skill
    // granted by this same career. Never accept a separate caller proof.
    let required = match (career.job(), career.branch()) {
        (0, 1) => Some(33),
        (11, 4) => Some(95),
        _ => None,
    };
    let evidence = if let Some(skill_id) = required {
        let skill = career
            .skills()
            .iter()
            .find(|row| row.id == skill_id && row.rank == 1)
            .ok_or(E::MissingRequiredStarterSkill)?;
        Some(StarterSkillEvidence {
            job: career.job(),
            branch: career.branch(),
            skill_id: skill.id,
            skill_level: skill.rank,
        })
    } else {
        None
    };
    let starter_equipment =
        plan_native_starter_equipment(career.job(), career.branch(), career.level(), evidence)
            .map_err(E::Equipment)?;
    Ok(NativeFreshRoleProfile {
        career,
        starter_equipment,
        progression: OriginalLevelXp::level_one(),
        created_utc_seconds,
        fatigue_day: FatigueDay::from_unix_seconds(created_utc_seconds),
    })
}

impl NativeFreshRoleProfile {
    pub fn career(&self) -> &InitialCareer {
        &self.career
    }
    pub fn starter_equipment(&self) -> &NativeStarterEquipmentPlan {
        &self.starter_equipment
    }
    pub fn progression(&self) -> OriginalLevelXp {
        self.progression
    }
    pub fn created_utc_seconds(&self) -> i64 {
        self.created_utc_seconds
    }
    pub fn fatigue_day(&self) -> FatigueDay {
        self.fatigue_day
    }
    pub fn location(&self) -> FreshRoleLocation {
        FreshRoleLocation {
            town: 38,
            area: 0,
            x: 1677,
            y: 222,
        }
    }
    pub fn gold(&self) -> u64 {
        0
    }
    pub fn fatigue_limit(&self) -> u16 {
        DEFAULT_FATIGUE_LIMIT
    }
    pub fn fatigue_remaining(&self) -> u16 {
        DEFAULT_FATIGUE_LIMIT
    }
    pub fn tutorial_finished(&self) -> bool {
        false
    }
    pub fn sp_spent(&self) -> u64 {
        0
    }
    /// Explicit raw original NewState arrays, not synthetic QuestJournal state.
    pub fn raw_accepted_quests(&self) -> &[u32] {
        &[]
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        &[]
    }
    /// Original empty int[][] fields; no guessed avatar, bag or item instance
    /// records. The eventual birth asset ledger owns their real typed state.
    pub fn raw_inventory(&self) -> &[Vec<i32>] {
        &[]
    }
    pub fn raw_avatar_inventory(&self) -> &[Vec<i32>] {
        &[]
    }
    pub fn inventory_expansion_stage(&self) -> u8 {
        0
    }
    pub fn personal_cargo_expansion_stage(&self) -> u8 {
        0
    }
    pub fn personal_cargo_capacity(&self) -> u16 {
        8
    }
}
