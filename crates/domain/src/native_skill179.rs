//! Original ordinary skill179 learning/refund, closed Lv2 pure state only.
use crate::{
    AccountId, CharacterId, native_fresh_role::NativeFreshRoleProfile,
    native_initial_career::InitialSkill, native_level_progression::OriginalLevelXp,
};

const SKILL: u16 = 179;
const MAX_RANK: u8 = 10;
const PRICE_PER_RANK: u16 = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Skill179Scope {
    pub owner: AccountId,
    pub character: CharacterId,
    /// Synthetic skill revision, not role storage or native wire sequence.
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Skill179Scene {
    Town,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Skill179Direction {
    Learn,
    Refund,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Skill179Request {
    pub scope: Skill179Scope,
    /// Must be the known 179; no generic metadata fallback.
    pub skill: u16,
    pub scene: Skill179Scene,
    pub direction: Skill179Direction,
    pub count: u8,
    pub expected_rank: u8,
    pub expected_slot: Option<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Skill179Error {
    UnsupportedProgression,
    InvalidInitialSkills,
    WrongRole,
    Stale,
    WrongScene,
    UnknownSkill,
    ZeroCount,
    RankChanged,
    InvalidRank,
    InsufficientSp,
    SlotUnavailable,
    InvalidPoints,
    RevisionOverflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Skill179Plan {
    pub before: Skill179Scope,
    pub after: Skill179Scope,
    pub old_skill: Option<InitialSkill>,
    pub new_skill: Option<InitialSkill>,
    pub paid_sp_before: u16,
    pub paid_sp_after: u16,
    pub available_sp_after: u16,
}

/// A separate pure state, constructible only from a verified original initial
/// career and explicit trusted Lv2/1000 progression. The closed model has no
/// other purchased skills, TP, contract, GM bonus, quest discount or restore
/// path. Future storage must own the one actual current skill ledger.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeSkill179State {
    scope: Skill179Scope,
    job: u8,
    branch: u8,
    floor: u8,
    natural_sp: u16,
    skills: Vec<InitialSkill>,
    paid_sp: u16,
}

fn first_passive_slot(skills: &[InitialSkill]) -> Result<u8, Skill179Error> {
    (102..=254)
        .find(|&slot| !skills.iter().any(|row| row.slot == slot))
        .ok_or(Skill179Error::SlotUnavailable)
}

impl NativeSkill179State {
    pub fn from_fresh(
        scope: Skill179Scope,
        profile: &NativeFreshRoleProfile,
        trusted_progression: OriginalLevelXp,
    ) -> Result<Self, Skill179Error> {
        use Skill179Error as E;
        if trusted_progression.level() != 2
            || trusted_progression.total_exp() != 1000
            || profile.career().level() != 1
            || profile.career().awakening_stage() != 0
            || profile.sp_spent() != 0
        {
            return Err(E::UnsupportedProgression);
        }
        let natural_sp = trusted_progression.natural_points().sp;
        let skills = profile.career().skills().to_vec();
        let job = profile.career().job();
        let branch = profile.career().branch();
        let floor = skills
            .iter()
            .find(|row| row.id == SKILL)
            .map_or(0, |row| row.rank);
        // Verified same-version .chr grants: only job9/10 branch0 lacks
        // initial179. All other documented canonical creation careers have 7.
        if floor != (if matches!(job, 9 | 10) { 0 } else { 7 })
            || skills.iter().any(|row| row.rank == 0 || row.slot == 255)
            || skills.iter().enumerate().any(|(i, row)| {
                skills[..i]
                    .iter()
                    .any(|old| old.id == row.id || old.slot == row.slot)
            })
        {
            return Err(E::InvalidInitialSkills);
        }
        Ok(Self {
            scope,
            job,
            branch,
            floor,
            natural_sp,
            skills,
            paid_sp: 0,
        })
    }

    pub fn scope(&self) -> Skill179Scope {
        self.scope
    }
    pub fn job(&self) -> u8 {
        self.job
    }
    pub fn branch(&self) -> u8 {
        self.branch
    }
    pub fn floor(&self) -> u8 {
        self.floor
    }
    pub fn skills(&self) -> &[InitialSkill] {
        &self.skills
    }
    pub fn paid_sp(&self) -> u16 {
        self.paid_sp
    }
    pub fn available_sp(&self) -> u16 {
        self.natural_sp - self.paid_sp
    }

    /// Complete pure transition, no real role, persistence or actual C29
    /// authorization. The host observes identity, current scene and revision.
    /// Only this one verified skill can change; all other free rows survive.
    pub fn apply(&mut self, request: Skill179Request) -> Result<Skill179Plan, Skill179Error> {
        use Skill179Error as E;
        if request.scope.owner != self.scope.owner
            || request.scope.character != self.scope.character
        {
            return Err(E::WrongRole);
        }
        if request.scope.revision != self.scope.revision {
            return Err(E::Stale);
        }
        if request.scene != Skill179Scene::Town {
            return Err(E::WrongScene);
        }
        if request.skill != SKILL {
            return Err(E::UnknownSkill);
        }
        if request.count == 0 {
            return Err(E::ZeroCount);
        }
        let old = self.skills.iter().find(|row| row.id == SKILL).copied();
        let rank = old.map_or(0, |row| row.rank);
        if (request.expected_rank, request.expected_slot) != (rank, old.map(|row| row.slot)) {
            return Err(E::RankChanged);
        }
        if rank < self.floor
            || rank > MAX_RANK
            || self.paid_sp != u16::from(rank - self.floor) * PRICE_PER_RANK
            || self.paid_sp > self.natural_sp
        {
            return Err(E::InvalidPoints);
        }
        let target = match request.direction {
            Skill179Direction::Learn => rank.checked_add(request.count),
            Skill179Direction::Refund => rank.checked_sub(request.count),
        }
        .ok_or(E::InvalidRank)?;
        if target < self.floor || target > MAX_RANK {
            return Err(E::InvalidRank);
        }
        let paid = u16::from(target - self.floor) * PRICE_PER_RANK;
        if paid > self.natural_sp {
            return Err(E::InsufficientSp);
        }
        let revision = self
            .scope
            .revision
            .checked_add(1)
            .ok_or(E::RevisionOverflow)?;
        let mut skills = self.skills.clone();
        let new = if target == 0 {
            skills.retain(|row| row.id != SKILL);
            None
        } else if let Some(row) = skills.iter_mut().find(|row| row.id == SKILL) {
            row.rank = target;
            Some(*row)
        } else {
            let row = InitialSkill {
                id: SKILL,
                rank: target,
                slot: first_passive_slot(&skills)?,
            };
            skills.push(row);
            Some(row)
        };
        let before = self.scope;
        let paid_sp_before = self.paid_sp;
        self.skills = skills;
        self.paid_sp = paid;
        self.scope.revision = revision;
        Ok(Skill179Plan {
            before,
            after: self.scope,
            old_skill: old,
            new_skill: new,
            paid_sp_before,
            paid_sp_after: paid,
            available_sp_after: self.available_sp(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passive_allocator_never_uses_shortcuts_or_255_and_rejects_exhaustion() {
        let mut skills: Vec<_> = (102..=254)
            .map(|slot| InitialSkill {
                id: u16::from(slot),
                rank: 1,
                slot,
            })
            .collect();
        assert_eq!(
            first_passive_slot(&skills),
            Err(Skill179Error::SlotUnavailable)
        );
        skills.retain(|r| r.slot != 117);
        assert_eq!(first_passive_slot(&skills), Ok(117));
    }
}
