//! Read-only growth projection for one exact original untrained job9 profile.
//! It validates complete observed facts; it cannot award EXP, restore a role,
//! establish identity/authorization, or prove a committed event.
use crate::{
    content_stage::{ContentStageError, ProgressionPolicy},
    native_fresh_role::NativeFreshRoleProfile,
    native_initial_career::InitialSkill,
    native_level_progression::{NaturalPoints, OriginalLevelXp},
};

/// Complete current observations from the eventual role owner. `None` means
/// unknown/missing observation, not an absent feature or zero balance.
/// This shape is descriptive only; a repository must prove scope and revision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9UntrainedGrowthFacts<'a> {
    pub job: Option<u8>,
    pub raw_grow: Option<u8>,
    pub progression: Option<OriginalLevelXp>,
    pub skills: Option<&'a [InitialSkill]>,
    pub sp_spent: Option<u64>,
    pub tp_spent: Option<u64>,
    pub sp_bonus: Option<u64>,
    pub tp_bonus: Option<u64>,
    pub profession_absent: Option<bool>,
    pub contract_absent: Option<bool>,
    pub accepted_quests: Option<&'a [u32]>,
    pub completed_quests: Option<&'a [u32]>,
    pub available_points: Option<NaturalPoints>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9UntrainedGrowthError {
    UnknownObservation,
    WrongCareer,
    UnsupportedSkillContext,
    SkillRowsMismatch,
    PointMismatch,
    Stage(ContentStageError),
}

/// The observed original level/EXP and exact unchanged native skill rows.
/// Points equal natural allowance only in this explicitly verified closed
/// context. This is not a persisted role, event receipt, or mutable skill state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9UntrainedGrowthProjection {
    progression: OriginalLevelXp,
    skills: Vec<InitialSkill>,
    available_points: NaturalPoints,
}

impl NativeJob9UntrainedGrowthProjection {
    pub fn progression(&self) -> OriginalLevelXp {
        self.progression
    }

    /// Canonical ascending skill ID; no slot is reassigned.
    pub fn skills(&self) -> &[InitialSkill] {
        &self.skills
    }

    pub fn available_points(&self) -> NaturalPoints {
        self.available_points
    }
}

/// Reconcile an observed job9/raw-grow0 role against the exact original fresh
/// career and the active stage policy. Only observational projection: never
/// infer missing fields, normalize invalid XP, train skills, grant points, or
/// authorize a caller to apply the supplied XP. No high-level import API.
pub fn project_native_job9_untrained_growth(
    birth: &NativeFreshRoleProfile,
    facts: NativeJob9UntrainedGrowthFacts<'_>,
    policy: ProgressionPolicy,
) -> Result<NativeJob9UntrainedGrowthProjection, NativeJob9UntrainedGrowthError> {
    use NativeJob9UntrainedGrowthError as E;
    let (Some(job), Some(grow), Some(progression), Some(skills)) =
        (facts.job, facts.raw_grow, facts.progression, facts.skills)
    else {
        return Err(E::UnknownObservation);
    };
    let career = birth.career();
    if (job, grow) != (9, 0)
        || (career.job(), career.branch(), career.awakening_stage()) != (9, 0, 0)
    {
        return Err(E::WrongCareer);
    }
    let (Some(sp_spent), Some(tp_spent), Some(sp_bonus), Some(tp_bonus)) = (
        facts.sp_spent,
        facts.tp_spent,
        facts.sp_bonus,
        facts.tp_bonus,
    ) else {
        return Err(E::UnknownObservation);
    };
    let (Some(profession_absent), Some(contract_absent), Some(accepted), Some(completed)) = (
        facts.profession_absent,
        facts.contract_absent,
        facts.accepted_quests,
        facts.completed_quests,
    ) else {
        return Err(E::UnknownObservation);
    };
    // The oracle used a pristine untrained role with no quests, profession,
    // contract or bonuses. Do not infer which nonempty quest sets are harmless.
    if (sp_spent, tp_spent, sp_bonus, tp_bonus) != (0, 0, 0, 0)
        || !profession_absent
        || !contract_absent
        || !accepted.is_empty()
        || !completed.is_empty()
    {
        return Err(E::UnsupportedSkillContext);
    }
    policy.validate_existing(progression).map_err(E::Stage)?;
    if skills.len() != 22 || career.skills().len() != 22 {
        return Err(E::SkillRowsMismatch);
    }
    let mut actual = skills.to_vec();
    actual.sort_unstable_by_key(|row| row.id);
    let mut expected = career.skills().to_vec();
    expected.sort_unstable_by_key(|row| row.id);
    // Exact rows also reject duplicate IDs, changed ranks, wrong slots, extra
    // learned skills and missing original rows. No skill data is restored.
    if actual != expected {
        return Err(E::SkillRowsMismatch);
    }

    let available_points = progression.natural_points();
    if facts.available_points.ok_or(E::UnknownObservation)? != available_points {
        return Err(E::PointMismatch);
    }
    Ok(NativeJob9UntrainedGrowthProjection {
        progression,
        skills: actual,
        available_points,
    })
}
