//! Original job 12 skills 45..49: source-derived static descriptor.
//! No actual learning, cost/slot change, role state, contract or awakening.
//! all-job-skills.json 88fc139f4, CharStore.Branch.cs 1ee7c34b,
//! SkillCatalog.cs 7c0fa249, initial-job-skills.json ed772037.

pub const SKILLS: [u16; 5] = [45, 46, 47, 48, 49];
pub const JOB: u8 = 12;
pub const RAW_GROWTH: [u8; 6] = [0, 30, 0, 0, 0, 0];
pub const RAW_GENERAL_MAX: u8 = 40;
pub const MINIMUM_LEVEL: u8 = 15;
pub const LEVEL_INTERVAL: u8 = 5;

/// Descriptive base-career metadata, not a skill-training authorization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FreeSkillDescriptor {
    skill: u16,
    branch: u8,
}

impl FreeSkillDescriptor {
    pub fn skill(self) -> u16 {
        self.skill
    }

    pub fn branch(self) -> u8 {
        self.branch
    }

    pub fn branch_maximum(self) -> u8 {
        RAW_GROWTH[usize::from(self.branch)]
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

    pub fn initial_floor(self) -> u8 {
        0
    }

    /// Original SkillCatalog.Cap using the natural character level only.
    /// No growth contract adjustment or learned-rank comparison.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        if !(1..=100).contains(&level) {
            return None;
        }
        if level < MINIMUM_LEVEL {
            return Some(0);
        }
        Some(
            self.branch_maximum()
                .min(1 + (level - MINIMUM_LEVEL) / LEVEL_INTERVAL),
        )
    }
}

/// This descriptor intentionally covers only the five canonical,
/// unawakened job-12 branches (0..4). Unknown skills/careers are not free.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 4 || !SKILLS.contains(&skill) {
        return None;
    }
    Some(FreeSkillDescriptor {
        skill,
        branch: raw_grow,
    })
}
