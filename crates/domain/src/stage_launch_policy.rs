//! Supplemental, read-only staged-launch game policy. This is not an entry permit.
//! Existing source eligibility remains authoritative in both modes.
use crate::{
    content_stage::{ContentStage, ProgressionPolicy, StageExperiencePlan},
    native_level_progression::{OriginalLevelXp, experience_for_level},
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
    InvalidSourceQuestFloor,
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
    /// Projection only, no reward calculation or state update. At the confirmed
    /// 86/90 cap discard excess EXP rather than banking or replaying it.
    /// Later staged policy remains deferred.
    pub fn compare_verified_exp(
        self,
        qualified: Option<ContentStage>,
        current: OriginalLevelXp,
        earned: u64,
    ) -> Result<StageExperiencePlan, LaunchExperienceDeferred> {
        use LaunchExperienceDeferred as D;
        let effective = match self.effective_limit(qualified) {
            StageLimit::Legacy => {
                return Ok(StageExperiencePlan {
                    original: current.plan_verified_amount(earned),
                    discarded_at_stage_cap: 0,
                });
            }
            StageLimit::UnknownAccountQualification => return Err(D::MissingQualification),
            StageLimit::Known(stage) => stage,
        };
        if !matches!(effective, ContentStage::Level86 | ContentStage::Level90) {
            return Err(D::LaterStagePolicy);
        }
        ProgressionPolicy::new(effective)
            .plan_verified_amount(current, earned)
            .map_err(|_| D::ExistingBeyondLimit)
    }
    /// Additional XP from an independently resolved original quest hand-in
    /// level floor (QuestCatalog.NextStoryLevel), evaluated AFTER its actual
    /// ordinary awarded EXP. Zero is no floor. This does not resolve quests,
    /// infer qualification, or modify rewards/tasks. In staged mode the same
    /// effective cap clamps this distinct source XP path as the normal award.
    pub fn compare_verified_quest_floor(
        self,
        qualified: Option<ContentStage>,
        current: OriginalLevelXp,
        source_floor: u8,
    ) -> Result<StageExperiencePlan, LaunchExperienceDeferred> {
        let required = if source_floor == 0 || source_floor <= current.level() {
            0
        } else {
            experience_for_level(source_floor)
                .map_err(|_| LaunchExperienceDeferred::InvalidSourceQuestFloor)?
                .saturating_sub(current.total_exp())
        };
        self.compare_verified_exp(qualified, current, required)
    }
}

#[cfg(test)]
mod quest_floor_tests {
    use super::*;
    use ContentStage::{Level86, Level90};
    use LaunchExperienceDeferred as D;

    #[test]
    fn original_quest_catch_up_cannot_bypass_effective_86_or_90_cap() {
        // Source fd72 QuestCatalog.NextStoryLevel explicitly names floor86
        // (3851 et al.) and floor96 (BoardAirshipQuest=12122). This is a
        // mathematical comparison only, not an admitted or completed quest.
        let cap86 = experience_for_level(86).unwrap();
        let cap90 = experience_for_level(90).unwrap();
        let floor96 = experience_for_level(96).unwrap();
        let first = OriginalLevelXp::restore(85, cap86 - 10).unwrap();
        let released90 = StageLaunch::Staged {
            release_highest: Level90,
        };
        let earned = released90
            .compare_verified_exp(Some(Level86), first, 4)
            .unwrap();
        let floor = released90
            .compare_verified_quest_floor(Some(Level86), earned.original.after, 96)
            .unwrap();
        assert_eq!(floor.original.after.total_exp(), cap86);
        assert_eq!(floor.original.after.level(), 86);
        assert_eq!(floor.original.applied_character_exp, 6);
        assert_eq!(floor.discarded_at_stage_cap, floor96 - cap86);
        let repeat = released90
            .compare_verified_quest_floor(Some(Level86), floor.original.after, 96)
            .unwrap();
        assert_eq!(repeat.original.after, floor.original.after);
        assert_eq!(repeat.original.applied_character_exp, 0);
        let released86 = StageLaunch::Staged {
            release_highest: Level86,
        };
        assert_eq!(
            released86
                .compare_verified_quest_floor(Some(Level90), earned.original.after, 96)
                .unwrap(),
            floor
        );
        // A separately independently qualified90 account still receives only
        // a NEW source event; the earlier discarded floor amount is not banked.
        let next = released90
            .compare_verified_quest_floor(Some(Level90), floor.original.after, 96)
            .unwrap();
        assert_eq!(next.original.after.total_exp(), cap90);
        assert_eq!(next.original.applied_character_exp, cap90 - cap86);
        assert_eq!(next.discarded_at_stage_cap, floor96 - cap90);
    }

    #[test]
    fn advancing_effective_stage_never_replays_a_discarded_quest_floor_or_award() {
        let cap = experience_for_level(86).unwrap();
        let initial = OriginalLevelXp::restore(85, cap - 1).unwrap();
        let released86 = StageLaunch::Staged {
            release_highest: Level86,
        };
        let earned = released86
            .compare_verified_exp(Some(Level86), initial, 11)
            .unwrap();
        assert_eq!(earned.original.applied_character_exp, 1);
        assert_eq!(earned.discarded_at_stage_cap, 10);
        let capped = earned.original.after;
        let floor = released86
            .compare_verified_quest_floor(Some(Level86), capped, 96)
            .unwrap();
        assert_eq!(floor.original.applied_character_exp, 0);
        assert!(floor.discarded_at_stage_cap > 0);
        assert_eq!(floor.original.after, capped);

        // Independent stage facts for pure comparison only; no actual
        // qualification or event is generated. Neither release nor
        // qualification changes constitute a new earned EXP/floor event.
        for (launch, qualified) in [
            (released86, Level90),
            (
                StageLaunch::Staged {
                    release_highest: Level90,
                },
                Level86,
            ),
            (
                StageLaunch::Staged {
                    release_highest: Level90,
                },
                Level90,
            ),
        ] {
            let zero = launch
                .compare_verified_exp(Some(qualified), capped, 0)
                .unwrap();
            let no_floor = launch
                .compare_verified_quest_floor(Some(qualified), capped, 0)
                .unwrap();
            assert_eq!(zero, no_floor);
            assert_eq!(zero.original.after, capped);
            assert_eq!(zero.original.applied_character_exp, 0);
            assert_eq!(zero.discarded_at_stage_cap, 0);
        }
        let released90 = StageLaunch::Staged {
            release_highest: Level90,
        };
        let fresh = released90
            .compare_verified_exp(Some(Level90), capped, 1)
            .unwrap();
        assert_eq!(fresh.original.after.total_exp(), cap + 1);
        assert_eq!(fresh.original.applied_character_exp, 1);
        assert_eq!(fresh.discarded_at_stage_cap, 0);
    }

    #[test]
    fn original_floor_86_legacy_and_unknown_or_invalid_stage_inputs() {
        let cap86 = experience_for_level(86).unwrap();
        let current = OriginalLevelXp::restore(85, cap86 - 1).unwrap();
        let staged = StageLaunch::Staged {
            release_highest: Level90,
        };
        let exact = staged
            .compare_verified_quest_floor(Some(Level90), current, 86)
            .unwrap();
        assert_eq!(exact.original.after.level(), 86);
        assert_eq!(exact.original.applied_character_exp, 1);
        assert_eq!(exact.discarded_at_stage_cap, 0);
        assert_eq!(
            staged.compare_verified_quest_floor(None, current, 0),
            Err(D::MissingQualification)
        );
        assert_eq!(
            staged.compare_verified_quest_floor(Some(Level86), current, 101),
            Err(D::InvalidSourceQuestFloor)
        );
        let over = OriginalLevelXp::restore(86, cap86 + 1).unwrap();
        assert_eq!(
            staged.compare_verified_quest_floor(Some(Level86), over, 0),
            Err(D::ExistingBeyondLimit)
        );
        let legacy = StageLaunch::Legacy
            .compare_verified_quest_floor(None, current, 96)
            .unwrap();
        assert_eq!(
            legacy.original.after.total_exp(),
            experience_for_level(96).unwrap()
        );
        assert_eq!(legacy.discarded_at_stage_cap, 0);
        assert_eq!(
            StageLaunch::Legacy
                .compare_verified_quest_floor(None, current, 0)
                .unwrap()
                .original
                .after,
            current
        );
    }
}

#[cfg(test)]
mod natural_cap_point_tests {
    use super::*;
    use crate::native_level_progression::{NaturalPoints, natural_points_for_level};
    use ContentStage::{Level86, Level90};

    fn source_delta(from: u8, to: u8) -> NaturalPoints {
        let before = natural_points_for_level(from).unwrap();
        let after = natural_points_for_level(to).unwrap();
        NaturalPoints {
            sp: after.sp - before.sp,
            tp: after.tp - before.tp,
        }
    }

    #[test]
    fn capped_ordinary_awards_only_project_natural_points_for_reached_levels() {
        // Numeric source curves only, not a role, earned event, skill grant
        // or actual qualification. An uncapped source award reaching96 is
        // deliberately larger than either launch-stage cap.
        for (stage, before_level, cap_level) in [(Level86, 84, 86), (Level90, 88, 90)] {
            let launch = StageLaunch::Staged {
                release_highest: stage,
            };
            let before_exp = experience_for_level(before_level).unwrap();
            let initial = OriginalLevelXp::restore(before_level, before_exp).unwrap();
            let source_amount = experience_for_level(96).unwrap() - before_exp;
            let ordinary = initial.plan_verified_amount(source_amount);
            assert_eq!(ordinary.after.level(), 96);
            let filtered = launch
                .compare_verified_exp(Some(stage), initial, source_amount)
                .unwrap();
            assert_eq!(filtered.original.after.level(), cap_level);
            assert_eq!(
                filtered.original.natural_points_increase,
                source_delta(before_level, cap_level)
            );
            assert!(
                filtered.original.natural_points_increase.sp < ordinary.natural_points_increase.sp
            );
            assert!(
                filtered.original.natural_points_increase.tp < ordinary.natural_points_increase.tp
            );
            let capped = launch
                .compare_verified_exp(Some(stage), filtered.original.after, source_amount)
                .unwrap();
            assert_eq!(
                capped.original.natural_points_increase,
                NaturalPoints { sp: 0, tp: 0 }
            );
            assert_eq!(
                capped.original.after.natural_points(),
                natural_points_for_level(cap_level).unwrap()
            );
        }
    }

    #[test]
    fn an_independent_new_level_after_stage_advance_uses_only_its_natural_point_delta() {
        let old_exp = experience_for_level(86).unwrap();
        let before = OriginalLevelXp::restore(86, old_exp).unwrap();
        let new_exp = experience_for_level(87).unwrap();
        let launch = StageLaunch::Staged {
            release_highest: Level90,
        };
        let after = launch
            .compare_verified_exp(Some(Level90), before, new_exp - old_exp)
            .unwrap();
        assert_eq!(after.original.after.level(), 87);
        assert_eq!(after.original.natural_points_increase, source_delta(86, 87));
        assert_eq!(
            after.original.after.natural_points(),
            natural_points_for_level(87).unwrap()
        );
    }
}
