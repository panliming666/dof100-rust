//! Static CN100 job 0 multi-branch zero-SP skill metadata only.
//! all-job-skills.json 88fc139f4, initial-job-skills.json ed772037,
//! CharacterStats.Pvf.cs d7c77aef, CharStore.Branch.cs 1ee7c34b,
//! SkillCatalog.cs 7c0fa249. Source caps and initial floors are independent.

pub const JOB: u8 = 0;
pub const SKILLS: [u16; 5] = [10, 37, 56, 94, 248];
pub const RAW_GENERAL_MAX: u8 = 1;

/// Descriptive source value; no live skill, training or role state.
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

    pub fn raw_growth(self) -> [u8; 6] {
        if matches!(self.skill, 37 | 94) {
            [0, 1, 0, 0, 0, 1]
        } else {
            [0, 0, 0, 1, 0, 1]
        }
    }

    pub fn branch_maximum(self) -> u8 {
        self.raw_growth()[usize::from(self.branch)]
    }

    pub fn required_level(self) -> u8 {
        if matches!(self.skill, 10 | 248) {
            15
        } else {
            1
        }
    }

    pub fn level_interval(self) -> u8 {
        match self.skill {
            10 => 3,
            248 => 1,
            _ => 0,
        }
    }

    pub fn initial_floor(self) -> u8 {
        u8::from(matches!((self.branch, self.skill), (1, 37 | 94) | (3, 56)))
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

    /// Original natural level cap only. A positive branch cap does not
    /// imply an initial floor or a currently learned rank.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        if !(1..=100).contains(&level) {
            return None;
        }
        Some(if level >= self.required_level() {
            self.branch_maximum()
        } else {
            0
        })
    }
}

/// All six job-0 branches 0..5 are canonical, unawakened careers.
/// Other jobs, awakened/unknown growth values and skills are not covered.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 5 || !SKILLS.contains(&skill) {
        return None;
    }
    Some(FreeSkillDescriptor {
        skill,
        branch: raw_grow,
    })
}
