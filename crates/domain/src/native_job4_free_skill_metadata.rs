//! Static CN100 job 4 branch 3 zero-SP skill metadata only.
//! Source all-job-skills.json 88fc139f4, initial-job-skills.json ed772037,
//! CharacterStats.Pvf.cs d7c77aef and CharStore.Branch.cs 1ee7c34b.

pub const JOB: u8 = 4;
pub const SKILLS: [u16; 6] = [67, 68, 92, 96, 136, 257];
pub const RAW_GENERAL_MAX: u8 = 1;

/// Descriptor only: source rank allowances do not establish a legal
/// career, a learned skill, or a game operation.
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

    /// Preserve stray growth entries in the six-field source array.
    /// The original job-4 career table still excludes branch 5.
    pub fn raw_growth(self) -> [u8; 6] {
        if self.is_active() {
            [0, 0, 0, 1, 0, 0]
        } else {
            [0, 0, 0, 1, 0, 1]
        }
    }

    pub fn branch_maximum(self) -> u8 {
        self.raw_growth()[usize::from(self.branch)]
    }

    pub fn required_level(self) -> u8 {
        match self.skill {
            67 => 15,
            136 | 257 => 30,
            _ => 1,
        }
    }

    pub fn level_interval(self) -> u8 {
        0
    }

    pub fn raw_sp_costs(self) -> &'static [u16] {
        &[0]
    }

    pub fn initial_floor(self) -> u8 {
        u8::from(self.branch == 3 && !self.is_active())
    }

    pub fn is_active(self) -> bool {
        matches!(self.skill, 136 | 257)
    }

    pub fn uses_tp(self) -> bool {
        false
    }

    pub fn prerequisites(self) -> &'static [(u16, u8)] {
        &[]
    }

    /// Original natural-level cap, independent of the initial floor,
    /// with no growth contract or current role state.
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

/// Canonical unawakened job 4 has only branches 0..4. A nonzero
/// raw skill entry in illegal branch 5 never creates another career.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 4 || !SKILLS.contains(&skill) {
        return None;
    }
    Some(FreeSkillDescriptor {
        skill,
        branch: raw_grow,
    })
}
