//! Read-only composition of the existing ordinary clear economy and the
//! existing optional stage XP cap. No actual ordinary settlement, task,
//! fatigue, card, asset, save or network state is created here.
use crate::ordinary3_settlement::ClearAward;
use dof100_domain::{
    content_stage::{ContentStage, StageExperiencePlan},
    native_level_progression::OriginalLevelXp,
    stage_launch_policy::{LaunchExperienceDeferred, StageLaunch},
};

/// The other ordinary result remains borrowed from the original planner.
/// This value cannot create an existing result or establish its validity.
pub struct OrdinaryStageClearPlan<'a, NonExperience: ?Sized> {
    pub source_clear: ClearAward,
    pub source_other: &'a NonExperience,
    pub character_experience: StageExperiencePlan,
}

/// Compose numeric results only. Preserve the original clear arithmetic
/// (including its observed boost flags) and the exact existing other
/// result. Actual potion consumption and the settlement's overall commit
/// still require the original verified source lifecycle and actual saved XP.
pub fn plan_ordinary_stage_clear<'a, NonExperience: ?Sized>(
    launch: StageLaunch,
    qualified: Option<ContentStage>,
    current: OriginalLevelXp,
    source_clear: ClearAward,
    source_other: &'a NonExperience,
) -> Result<OrdinaryStageClearPlan<'a, NonExperience>, LaunchExperienceDeferred> {
    let character_experience =
        launch.compare_verified_exp(qualified, current, u64::from(source_clear.experience))?;
    Ok(OrdinaryStageClearPlan {
        source_clear,
        source_other,
        character_experience,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ordinary3_settlement::{ClearBoosts, clear_experience};
    use dof100_domain::native_level_progression::experience_for_level;

    // Detached symbolic observations, not a task grant or mutable role.
    #[derive(Debug, PartialEq, Eq)]
    struct NonExperienceObservation {
        task_projection: &'static str,
        remaining_fatigue: u16,
        settlement_started: bool,
        settlement_published: bool,
    }

    #[test]
    fn capped_ordinary_zero_xp_preserves_the_original_non_experience_result() {
        let original = NonExperienceObservation {
            task_projection: "original-task-observation",
            remaining_fatigue: 155,
            settlement_started: true,
            settlement_published: false,
        };
        for stage in [ContentStage::Level86, ContentStage::Level90] {
            let max = stage.max_level();
            let at = OriginalLevelXp::restore(max, experience_for_level(max).unwrap()).unwrap();
            // Existing fixed ordinary3 normal source arithmetic, not an
            // actual high-level character or a reward event.
            let clear = clear_experience(max, 0, 2, ClearBoosts::default()).unwrap();
            assert_eq!(clear.experience, 1254);
            let plan = plan_ordinary_stage_clear(
                StageLaunch::Staged {
                    release_highest: ContentStage::Level90,
                },
                Some(stage),
                at,
                clear,
                &original,
            )
            .unwrap();
            assert_eq!(plan.character_experience.original.applied_character_exp, 0);
            assert_eq!(plan.character_experience.original.before, at);
            assert_eq!(plan.character_experience.original.after, at);
            assert_eq!(
                plan.character_experience.discarded_at_stage_cap,
                u64::from(clear.experience)
            );
            assert_eq!(plan.source_clear, clear);
            assert!(std::ptr::eq(plan.source_other, &original));
            assert_eq!(
                plan.source_other.task_projection,
                "original-task-observation"
            );
            assert_eq!(plan.source_other.remaining_fatigue, 155);
            assert!(plan.source_other.settlement_started);
            assert!(!plan.source_other.settlement_published);
        }
    }
}
