//! Original CN100 job 1 branch-3 zero-SP skill metadata only.
//! Source all-job-skills.json 88fc139f4, initial-job-skills.json ed772037,
//! CharStore.Branch.cs 1ee7c34b and SkillCatalog.cs 7c0fa249.

pub const JOB: u8 = 1;
pub const SKILLS: [u16; 3] = [32, 33, 73];
pub const RAW_GROWTH: [u8; 6] = [0, 0, 0, 1, 0, 0];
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

    /// Preserve the original empty Required array for skill 32, rather
    /// than claiming an explicitly stored level one field.
    pub fn raw_required(self) -> &'static [u8] {
        if self.skill == 32 { &[] } else { &[1] }
    }

    /// SkillBranches.Get uses Required.FirstOrDefault(1).
    pub fn required_level(self) -> u8 {
        self.raw_required().first().copied().unwrap_or(1)
    }

    pub fn level_interval(self) -> u8 {
        0
    }

    pub fn initial_floor(self) -> u8 {
        u8::from(self.branch == 3)
    }

    pub fn raw_sp_costs(self) -> &'static [u16] {
        &[0]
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

    /// Natural cap for the original level range. Source effective
    /// required level one and each branch maximum is at most one,
    /// regardless of the raw optional Required field.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        (1..=100).contains(&level).then_some(self.branch_maximum())
    }
}

/// Only canonical unawakened job-1 branches 0..4, not role state or
/// an actual learning authorization.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 4 || !SKILLS.contains(&skill) {
        return None;
    }
    Some(FreeSkillDescriptor {
        skill,
        branch: raw_grow,
    })
}
