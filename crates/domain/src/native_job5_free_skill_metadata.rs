//! Source-derived job 5 branch-1 skill metadata, not a training operation.
//! all-job-skills.json 88fc139f4, initial-job-skills.json ed772037,
//! CharStore.Branch.cs 1ee7c34b and SkillCatalog.cs 7c0fa249.

pub const JOB: u8 = 5;
pub const SKILLS: [u16; 2] = [55, 100];
pub const RAW_GROWTH: [u8; 6] = [0, 1, 0, 0, 0, 0];
pub const RAW_GENERAL_MAX: u8 = 1;
pub const REQUIRED_LEVEL: u8 = 1;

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

    pub fn level_interval(self) -> u8 {
        if self.skill == 55 { 0 } else { 2 }
    }

    pub fn initial_floor(self) -> u8 {
        u8::from(self.branch == 1)
    }

    /// Preserve the original cost vector, including skill 100's unreachable
    /// second-rank entry in this unawakened branch. Not a charge quote.
    pub fn raw_sp_costs(self) -> &'static [u16] {
        if self.skill == 55 { &[0] } else { &[0, 15] }
    }

    pub fn is_active(self) -> bool {
        false
    }

    pub fn uses_tp(self) -> bool {
        false
    }

    pub fn prerequisites(self) -> &'static [(u16, u8)] {
        &[]
    }

    /// Source natural-level cap, only for levels 1..100. The required
    /// level is one and every branch's Growth maximum is at most one;
    /// no account, skill state or growth contract is evaluated.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        (REQUIRED_LEVEL..=100)
            .contains(&level)
            .then_some(self.branch_maximum())
    }
}

/// Legal canonical unawakened job 5 branches 0..4 only; branch5
/// has stray initial table rows but is excluded by CharacterStats.HasBranch.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 4 || !SKILLS.contains(&skill) {
        return None;
    }
    Some(FreeSkillDescriptor {
        skill,
        branch: raw_grow,
    })
}
