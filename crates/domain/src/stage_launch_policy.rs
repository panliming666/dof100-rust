//! Supplemental, read-only staged-launch game policy. This is not an entry permit.
//! Existing source eligibility remains authoritative in both modes.
use crate::{
    content_stage::ContentStage,
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp, experience_for_level},
    native_stage_manifest::{StageContentKey, StageManifest},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StageLaunch {
    Legacy,
    Staged { release_highest: ContentStage },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StageLimit {
    Legacy,
    UnknownAccountQualification,
    Known(ContentStage),
}

/// Missing qualification is not equivalent to legacy's deliberately absent cap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MissingAccountQualification;

impl StageLimit {
    pub fn character_level_cap(self) -> Result<Option<u8>, MissingAccountQualification> {
        match self {
            Self::Known(stage) => Ok(Some(stage.max_level())),
            Self::Legacy => Ok(None),
            Self::UnknownAccountQualification => Err(MissingAccountQualification),
        }
    }
}

/// Only the restrictive business result. No result grants entry authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DungeonStageRestriction {
    ExistingDenied,
    NoAdditionalRestriction,
    UnknownAccountQualification,
    InvalidRoleLevel,
    RoleAboveCap,
    UnknownDungeonRequirement,
    ReleaseNotOpen,
    AccountNotQualified,
}

/// Read-only internal interpretation of a separately evaluated source result.
/// This module never creates or verifies entry authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ExistingSourceResult {
    Denied,
    Satisfied,
}

impl From<bool> for ExistingSourceResult {
    fn from(eligible: bool) -> Self {
        if eligible {
            Self::Satisfied
        } else {
            Self::Denied
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchExperienceDeferred {
    MissingQualification,
    LaterStagePolicy,
    ExistingBeyondLimit,
    CrossingDecisionRequired,
}

impl StageLaunch {
    /// The qualification is a read-only existing account progression fact;
    /// this module neither derives nor mutates it.
    pub fn effective_limit(self, qualified: Option<ContentStage>) -> StageLimit {
        match self {
            Self::Legacy => StageLimit::Legacy,
            Self::Staged { release_highest } => qualified
                .map_or(StageLimit::UnknownAccountQualification, |stage| {
                    StageLimit::Known(stage.min(release_highest))
                }),
        }
    }

    /// Evaluate only after existing source eligibility has been determined.
    /// The manifest must be independently configured trusted metadata.
    /// Missing classifications remain closed even at explicit staged Level100.
    /// Legacy removes only this extra policy layer, preserving the source result.
    pub fn evaluate_existing(
        self,
        qualified: Option<ContentStage>,
        role_level: u8,
        manifest: &StageManifest,
        key: StageContentKey,
        source_eligible: bool,
    ) -> DungeonStageRestriction {
        use DungeonStageRestriction as D;
        if ExistingSourceResult::from(source_eligible) == ExistingSourceResult::Denied {
            return D::ExistingDenied;
        }
        let Self::Staged { release_highest } = self else {
            return D::NoAdditionalRestriction;
        };
        let Some(qualified) = qualified else {
            return D::UnknownAccountQualification;
        };
        if !(1..=100).contains(&role_level) {
            return D::InvalidRoleLevel;
        }
        if role_level > qualified.min(release_highest).max_level() {
            return D::RoleAboveCap;
        }
        // Only exact existing domain identities. No map ID heuristic, no
        // inferred historical release, and no new source-known ordinary route.
        let dungeon_kind = matches!(
            key,
            StageContentKey::Tutorial { .. }
                | StageContentKey::Story { .. }
                | StageContentKey::RaidFirstMap { .. }
                | StageContentKey::Hunt { .. }
                | StageContentKey::Clear { .. }
                | StageContentKey::OrdinaryDungeon(_)
        );
        if !dungeon_kind || !key.is_source_known() {
            return D::UnknownDungeonRequirement;
        }
        let Some(required) = manifest.configured_stage(key) else {
            return D::UnknownDungeonRequirement;
        };
        if required > release_highest {
            return D::ReleaseNotOpen;
        }
        if required > qualified {
            return D::AccountNotQualified;
        }
        D::NoAdditionalRestriction
    }

    /// Compare an already determined, independently verified earned EXP amount.
    /// Projection only, no reward calculation or state update. Earlier cap
    /// overflow is intentionally undecided: no discard, bank, split or other
    /// interpretation is produced. Later staged policy remains deferred.
    pub fn compare_verified_exp(
        self,
        qualified: Option<ContentStage>,
        current: OriginalLevelXp,
        earned: u64,
    ) -> Result<LevelProgressionPlan, LaunchExperienceDeferred> {
        use LaunchExperienceDeferred as D;
        let effective = match self.effective_limit(qualified) {
            StageLimit::Legacy => return Ok(current.plan_verified_amount(earned)),
            StageLimit::UnknownAccountQualification => return Err(D::MissingQualification),
            StageLimit::Known(stage) => stage,
        };
        if !matches!(effective, ContentStage::Level86 | ContentStage::Level90) {
            return Err(D::LaterStagePolicy);
        }
        let cap = experience_for_level(effective.max_level()).expect("fixed original level");
        if current.level() > effective.max_level() || current.total_exp() > cap {
            return Err(D::ExistingBeyondLimit);
        }
        if earned > cap - current.total_exp() {
            return Err(D::CrossingDecisionRequired);
        }
        Ok(current.plan_verified_amount(earned))
    }
}
