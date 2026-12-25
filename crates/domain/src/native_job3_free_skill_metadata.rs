//! Static CN100 job 3 branch-4 zero-SP skill metadata.
//! Source all-job-skills.json 88fc139f4, initial-job-skills.json ed772037,
//! CharStore.Branch.cs 1ee7c34b and SkillCatalog.cs 7c0fa249.

pub const JOB: u8 = 3;
pub const SKILLS: [u16; 5] = [91, 93, 102, 167, 199];
pub const RAW_GROWTH: [u8; 6] = [0, 0, 0, 0, 1, 0];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Metadata {
    skill: u16,
    required_level: u8,
    interval: u8,
    raw_general_max: u8,
    active: bool,
    prerequisites: &'static [(u16, u8)],
    branch4_floor: u8,
}

const METADATA: &[Metadata] = &[
    Metadata {
        skill: 91,
        required_level: 15,
        interval: 1,
        raw_general_max: 1,
        active: false,
        prerequisites: &[],
        branch4_floor: 1,
    },
    Metadata {
        skill: 93,
        required_level: 15,
        interval: 2,
        raw_general_max: 60,
        active: false,
        prerequisites: &[(43, 1)],
        branch4_floor: 1,
    },
    Metadata {
        skill: 102,
        required_level: 1,
        interval: 0,
        raw_general_max: 1,
        active: false,
        prerequisites: &[],
        branch4_floor: 1,
    },
    Metadata {
        skill: 167,
        required_level: 30,
        interval: 1,
        raw_general_max: 1,
        active: false,
        prerequisites: &[(95, 1)],
        branch4_floor: 0,
    },
    Metadata {
        skill: 199,
        required_level: 40,
        interval: 0,
        raw_general_max: 1,
        active: true,
        prerequisites: &[],
        branch4_floor: 0,
    },
];

/// Source descriptor only, not learned skill state or a training decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FreeSkillDescriptor {
    data: Metadata,
    branch: u8,
}

impl FreeSkillDescriptor {
    pub fn skill(self) -> u16 {
        self.data.skill
    }

    pub fn branch(self) -> u8 {
        self.branch
    }

    pub fn branch_maximum(self) -> u8 {
        RAW_GROWTH[usize::from(self.branch)]
    }

    pub fn raw_general_maximum(self) -> u8 {
        self.data.raw_general_max
    }

    pub fn required_level(self) -> u8 {
        self.data.required_level
    }

    pub fn level_interval(self) -> u8 {
        self.data.interval
    }

    pub fn initial_floor(self) -> u8 {
        if self.branch == 4 {
            self.data.branch4_floor
        } else {
            0
        }
    }

    pub fn base_sp_cost(self) -> u8 {
        0
    }

    pub fn is_active(self) -> bool {
        self.data.active
    }

    pub fn uses_tp(self) -> bool {
        false
    }

    pub fn prerequisites(self) -> &'static [(u16, u8)] {
        self.data.prerequisites
    }

    /// Natural SkillCatalog.Cap; no growth contract, learned rank or
    /// prerequisite state. Source Growth overrides the raw general Max.
    pub fn natural_cap(self, level: u8) -> Option<u8> {
        if !(1..=100).contains(&level) {
            return None;
        }
        if level < self.required_level() {
            return Some(0);
        }
        // Every source branch cap in this group is at most one.
        Some(self.branch_maximum())
    }
}

/// Canonical unawakened job 3 branches 0..5 only.
pub fn descriptor(job: u8, raw_grow: u8, skill: u16) -> Option<FreeSkillDescriptor> {
    if job != JOB || raw_grow > 5 {
        return None;
    }
    let data = METADATA.iter().find(|d| d.skill == skill)?;
    Some(FreeSkillDescriptor {
        data: *data,
        branch: raw_grow,
    })
}
