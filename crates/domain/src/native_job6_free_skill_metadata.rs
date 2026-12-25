//! Source-derived job 6 skills 261/262/263/273 static metadata only.
//! all-job-skills.json 88fc139f4, initial-job-skills.json ed772037,
//! CharStore.Branch.cs 1ee7c34b and SkillCatalog.cs 7c0fa249.
//! The separately granted initial rank can exceed the natural cap.

pub const JOB: u8 = 6;
pub const SKILLS: [u16; 4] = [261, 262, 263, 273];
pub const RAW_GROWTH: [u8; 6] = [0, 0, 1, 0, 0, 0];
pub const RAW_GENERAL_MAX: u8 = 1;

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

    pub fn required_level(self) -> u8 {
        if self.skill == 261 { 15 } else { 35 }
    }

    pub fn level_interval(self) -> u8 {
        if self.skill == 261 { 0 } else { 2 }
    }

    pub fn initial_floor(self) -> u8 {
        u8::from(self.branch == 2 && self.skill == 261)
    }

    pub fn base_sp_cost(self) -> u8 {
        0
    }

    pub fn is_active(self) -> bool {
        self.skill != 261
    }

    pub fn uses_tp(self) -> bool {
        false
    }

    /// Raw source requirements, not an evaluation of learned prerequisite
    /// ranks or permission to learn a new skill.
    pub fn prerequisites(self) -> &'static [(u16, u8)] {
        if self.skill == 261 { &[] } else { &[(37, 1)] }
    }

    /// Natural level cap only; does not adjust a separately granted floor.
    /// No growth contract or role state is examined.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        if !(1..=100).contains(&level) {
            return None;
        }
        if level < self.required_level() {
            return Some(0);
        }
        // All four native branch maxima are at most one. Once the
        // required-level threshold is met, the interval cannot raise that cap.
        Some(self.branch_maximum())
    }
}

/// Canonical unawakened job 6 branches only.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 4 || !SKILLS.contains(&skill) {
        return None;
    }
    Some(FreeSkillDescriptor {
        skill,
        branch: raw_grow,
    })
}
