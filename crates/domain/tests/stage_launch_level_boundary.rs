use dof100_domain::{
    content_stage::{ContentStage, StageExperiencePlan},
    native_level_progression::OriginalLevelXp,
    stage_launch_policy::{LaunchExperienceDeferred as Deferred, StageLaunch as Launch},
};

fn compare_within_launch_boundary(
    launch: Launch,
    qualified: Option<ContentStage>,
    current: OriginalLevelXp,
    earned: u64,
) -> Result<StageExperiencePlan, Deferred> {
    launch.compare_verified_exp(qualified, current, earned)
}
use ContentStage::{Level86, Level90, Level95, Level100};

#[test]
fn independently_qualified_or_released_86_stops_at_same_source_boundary() {
    // Fixed fd72 CharStore.cs source thresholds/SP for the adjacent levels:
    // Lv85 693742695 / 10770, Lv86 821159015 / 11010.
    let current = OriginalLevelXp::restore(85, 693_742_695).unwrap();
    let gap = 127_416_320;
    assert_eq!(current.natural_points().sp, 10_770);
    for (qualified, release_highest) in [
        (Level86, Level90),
        (Level90, Level86),
        (Level86, Level86),
        (Level95, Level86),
    ] {
        let launch = Launch::Staged { release_highest };
        let below =
            compare_within_launch_boundary(launch, Some(qualified), current, gap - 1).unwrap();
        assert_eq!(below.discarded_at_stage_cap, 0);
        let below = below.original;
        assert_eq!(
            (below.after.level(), below.after.total_exp()),
            (85, 821_159_014)
        );
        assert_eq!(below.after.natural_points().sp, 10_770);
        let exact = compare_within_launch_boundary(launch, Some(qualified), current, gap).unwrap();
        assert_eq!(exact.discarded_at_stage_cap, 0);
        let exact = exact.original;
        let crossed =
            compare_within_launch_boundary(launch, Some(qualified), current, gap + 1).unwrap();
        assert_eq!(
            (crossed.original, crossed.discarded_at_stage_cap),
            (exact, 1)
        );
        let at_cap =
            compare_within_launch_boundary(launch, Some(qualified), exact.after, u64::MAX).unwrap();
        assert_eq!(at_cap.original, exact.after.plan_verified_amount(0));
        assert_eq!(at_cap.discarded_at_stage_cap, u64::MAX);
        assert_eq!(
            (exact.after.level(), exact.after.total_exp()),
            (86, 821_159_015)
        );
        assert_eq!(exact.after.natural_points().sp, 11_010);
        assert_eq!(exact.natural_points_increase.sp, 240);
        assert_eq!(exact.applied_character_exp, gap);
        assert_eq!(exact, current.plan_verified_amount(gap));
        assert_eq!(
            compare_within_launch_boundary(launch, Some(qualified), exact.after, 0),
            Ok(StageExperiencePlan {
                original: exact.after.plan_verified_amount(0),
                discarded_at_stage_cap: 0
            })
        );
    }
}

#[test]
fn independently_qualified_and_released_90_use_actual_source_curve() {
    // Fixed fd72 CharStore.cs: Lv89 1449722135 / 11730,
    // Lv90 1732686583 / 11970. No alternate historic XP or SP curve.
    let current = OriginalLevelXp::restore(89, 1_449_722_135).unwrap();
    let gap = 282_964_448;
    assert_eq!(current.natural_points().sp, 11_730);
    for (qualified, release_highest) in [(Level90, Level90), (Level95, Level90), (Level90, Level95)]
    {
        let launch = Launch::Staged { release_highest };
        let below =
            compare_within_launch_boundary(launch, Some(qualified), current, gap - 1).unwrap();
        assert_eq!(below.discarded_at_stage_cap, 0);
        let below = below.original;
        assert_eq!(
            (below.after.level(), below.after.total_exp()),
            (89, 1_732_686_582)
        );
        assert_eq!(below.after.natural_points().sp, 11_730);
        let exact = compare_within_launch_boundary(launch, Some(qualified), current, gap).unwrap();
        assert_eq!(exact.discarded_at_stage_cap, 0);
        let exact = exact.original;
        let crossed =
            compare_within_launch_boundary(launch, Some(qualified), current, gap + 1).unwrap();
        assert_eq!(
            (crossed.original, crossed.discarded_at_stage_cap),
            (exact, 1)
        );
        let at_cap =
            compare_within_launch_boundary(launch, Some(qualified), exact.after, u64::MAX).unwrap();
        assert_eq!(at_cap.original, exact.after.plan_verified_amount(0));
        assert_eq!(at_cap.discarded_at_stage_cap, u64::MAX);
        assert_eq!(
            (exact.after.level(), exact.after.total_exp()),
            (90, 1_732_686_583)
        );
        assert_eq!(exact.after.natural_points().sp, 11_970);
        assert_eq!(exact.natural_points_increase.sp, 240);
        assert_eq!(exact.applied_character_exp, gap);
        assert_eq!(exact, current.plan_verified_amount(gap));
    }
}

#[test]
fn overflow_is_discarded_and_incompatible_existing_state_still_rejected() {
    let prior = OriginalLevelXp::restore(85, 821_159_014).unwrap();
    let at = OriginalLevelXp::restore(86, 821_159_015).unwrap();
    let beyond = OriginalLevelXp::restore(86, 821_159_016).unwrap();
    let launch = Launch::Staged {
        release_highest: Level90,
    };
    assert_eq!(
        compare_within_launch_boundary(launch, None, prior, 1),
        Err(Deferred::MissingQualification)
    );
    let cross = compare_within_launch_boundary(launch, Some(Level86), prior, 2).unwrap();
    assert_eq!(cross.original, prior.plan_verified_amount(1));
    assert_eq!(cross.discarded_at_stage_cap, 1);
    let saturated = compare_within_launch_boundary(launch, Some(Level86), at, u64::MAX).unwrap();
    assert_eq!(saturated.original, at.plan_verified_amount(0));
    assert_eq!(saturated.discarded_at_stage_cap, u64::MAX);
    // A later separately qualified and released cap cannot replay old discarded EXP.
    let later =
        compare_within_launch_boundary(launch, Some(Level90), cross.original.after, 0).unwrap();
    assert_eq!(later.original, cross.original.after.plan_verified_amount(0));
    assert_eq!(later.discarded_at_stage_cap, 0);
    assert_eq!(
        compare_within_launch_boundary(launch, Some(Level86), beyond, 0),
        Err(Deferred::ExistingBeyondLimit)
    );
    assert_eq!(
        compare_within_launch_boundary(
            Launch::Staged {
                release_highest: Level100,
            },
            Some(Level95),
            prior,
            1,
        ),
        Err(Deferred::LaterStagePolicy)
    );
    // Original in-memory input values remain untouched; no result is a grant.
    assert_eq!(prior.total_exp(), 821_159_014);
    assert_eq!(at.total_exp(), 821_159_015);
    assert_eq!(beyond.total_exp(), 821_159_016);
}

#[test]
fn legacy_still_delegates_to_original_curve_without_new_caps() {
    for (level, exp, next, next_exp) in [
        (86, 821_159_015, 87, 1_026_701_515),
        (90, 1_732_686_583, 91, 2_021_310_320),
    ] {
        let before = OriginalLevelXp::restore(level, exp).unwrap();
        let earned = next_exp - exp;
        let expected = before.plan_verified_amount(earned);
        assert_eq!(
            (expected.after.level(), expected.after.total_exp()),
            (next, next_exp)
        );
        for qualified in [None, Some(Level86), Some(Level90)] {
            assert_eq!(
                compare_within_launch_boundary(Launch::Legacy, qualified, before, earned),
                Ok(StageExperiencePlan {
                    original: expected,
                    discarded_at_stage_cap: 0
                })
            );
        }
    }
}
