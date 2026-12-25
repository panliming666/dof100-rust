//! Original job 8 sixth-branch zero-SP skill metadata, read-only.
//! Source all-job-skills.json 88fc139f4, initial-job-skills.json ed772037,
//! CharacterStats.Pvf.cs d7c77aef and CharStore.Branch.cs 1ee7c34b.

pub const JOB: u8 = 8;
pub const SKILLS: [u16; 4] = [88, 89, 91, 132];
pub const RAW_GROWTH: [u8; 6] = [0, 0, 0, 0, 0, 1];
pub const RAW_GENERAL_MAX: u8 = 1;
pub const REQUIRED_LEVEL: u8 = 1;

/// Source metadata only, not learned skill data or a training decision.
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
        match self.skill {
            89 => 3,
            91 => 1,
            _ => 0,
        }
    }

    pub fn initial_floor(self) -> u8 {
        u8::from(self.branch == 5)
    }

    pub fn raw_sp_costs(self) -> &'static [u16] {
        &[0]
    }

    pub fn is_active(self) -> bool {
        self.skill == 89
    }

    pub fn uses_tp(self) -> bool {
        false
    }

    pub fn prerequisites(self) -> &'static [(u16, u8)] {
        &[]
    }

    /// Original natural SkillCatalog.Cap. All branch maxima are at most
    /// one and the required level is one, so the interval changes no cap
    /// within this game's natural level range.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        (REQUIRED_LEVEL..=100)
            .contains(&level)
            .then_some(self.branch_maximum())
    }
}

/// All six original unawakened job 8 branches are legal. Other jobs,
/// unknown skills and awakened/invalid growth values are not covered.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 5 || !SKILLS.contains(&skill) {
        return None;
    }
    Some(FreeSkillDescriptor {
        skill,
        branch: raw_grow,
    })
}
