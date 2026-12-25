//! Original job 10 unawakened skills 250/251/252/253/255 metadata.
//! Source facts only; no actual skill learning, state, charge or slot change.
//! all-job-skills.json 88fc139f4, CharStore.Branch.cs 1ee7c34b,
//! initial-job-skills.json ed772037 and SkillCatalog.cs 7c0fa249.

pub const JOB: u8 = 10;
pub const SKILLS: [u16; 5] = [250, 251, 252, 253, 255];
pub const RAW_GROWTH: [u8; 6] = [1, 0, 0, 0, 0, 0];
pub const RAW_GENERAL_MAX: u8 = 1;
pub const LEVEL_INTERVAL: u8 = 3;

/// Base-career descriptive metadata. Does not establish current rank or
/// the ability to learn any skill.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FreeSkillDescriptor {
    skill: u16,
    required_level: u8,
    initial_floor: u8,
}

impl FreeSkillDescriptor {
    pub fn skill(self) -> u16 {
        self.skill
    }

    pub fn canonical_branch(self) -> u8 {
        0
    }

    pub fn branch_maximum(self) -> u8 {
        RAW_GROWTH[0]
    }

    pub fn required_level(self) -> u8 {
        self.required_level
    }

    pub fn initial_floor(self) -> u8 {
        self.initial_floor
    }

    pub fn base_sp_cost(self) -> u8 {
        0
    }

    pub fn is_active(self) -> bool {
        true
    }

    pub fn uses_tp(self) -> bool {
        false
    }

    pub fn prerequisites(self) -> &'static [(u16, u8)] {
        &[]
    }

    /// Source SkillCatalog.Cap at natural level only. No contract or role
    /// state is examined, and the returned cap is not a training decision.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        if !(1..=100).contains(&level) {
            return None;
        }
        if level < self.required_level {
            return Some(0);
        }
        Some(
            self.branch_maximum()
                .min(1 + (level - self.required_level) / LEVEL_INTERVAL),
        )
    }
}

/// The original NormalizeCareer maps job10 raw branch1 to branch0.
/// Only the unawakened raw0 and raw1 representations are covered.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 1 {
        return None;
    }
    let (required_level, initial_floor) = match skill {
        250 => (1, 1),
        251 => (10, 0),
        252 => (20, 0),
        253 => (30, 0),
        255 => (40, 0),
        _ => return None,
    };
    Some(FreeSkillDescriptor {
        skill,
        required_level,
        initial_floor,
    })
}
