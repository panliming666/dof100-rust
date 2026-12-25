use dof100_domain::{
    content_stage::{
        ContentAdmission as A, ContentRequirement as R, ContentStage as S, ContentStageError as E,
        ProgressionPolicy,
    },
    native_level_progression::{
        OriginalLevelXp, experience_for_level, level_for_experience, natural_points_for_level,
    },
};

const STAGES: [S; 4] = [S::Level86, S::Level90, S::Level95, S::Level100];

#[test]
fn strict_four_stage_configuration_and_monotonic_upgrade() {
    assert_eq!(content_stage_default(), S::Level100);
    for stage in STAGES {
        assert_eq!(S::try_from(stage.max_level()), Ok(stage));
        assert_eq!(stage.max_level().to_string().parse(), Ok(stage));
        assert_eq!(ProgressionPolicy::new(stage).max_level(), stage.max_level());
        for target in STAGES {
            let upgrade = ProgressionPolicy::new(stage).upgrade_to(target);
            assert_eq!(
                upgrade,
                if target >= stage {
                    Ok(ProgressionPolicy::new(target))
                } else {
                    Err(E::Downgrade)
                }
            );
        }
    }
    for value in [
        "", "85", "87", "92", "96", "101", "086", " 86", "86 ", "+86", "100.0",
    ] {
        assert_eq!(value.parse::<S>(), Err(E::UnsupportedStage));
    }
    for value in [0, 85, 87, 92, 96, 101, 255] {
        assert_eq!(S::try_from(value), Err(E::UnsupportedStage));
    }
}

fn content_stage_default() -> S {
    assert_eq!(S::default(), S::Level100);
    ProgressionPolicy::default().stage()
}

#[test]
fn each_earlier_stage_clamps_at_exact_original_threshold_without_banking() {
    // Golden thresholds are from the current CN100 cumulative table, not historic versions.
    assert_eq!(experience_for_level(86), Ok(821_159_015));
    assert_eq!(experience_for_level(90), Ok(1_732_686_583));
    assert_eq!(experience_for_level(95), Ok(3_320_457_250));
    assert_eq!(experience_for_level(100), Ok(5_317_313_722));
    for stage in [S::Level86, S::Level90, S::Level95] {
        let cap = experience_for_level(stage.max_level()).unwrap();
        let policy = ProgressionPolicy::new(stage);
        assert_eq!(policy.capped_experience(), Some(cap));
        let just_below = OriginalLevelXp::restore(stage.max_level() - 1, cap - 1).unwrap();
        let exact = policy.plan_verified_amount(just_below, 1).unwrap();
        assert_eq!(exact.original.after.total_exp(), cap);
        assert_eq!(exact.original.after.level(), stage.max_level());
        assert_eq!(exact.discarded_at_stage_cap, 0);
        let crossed = policy.plan_verified_amount(just_below, u64::MAX).unwrap();
        assert_eq!(crossed.original.after, exact.original.after);
        assert_eq!(crossed.original.applied_character_exp, 1);
        assert_eq!(crossed.discarded_at_stage_cap, u64::MAX - 1);
        assert_eq!(
            crossed.original.after.natural_points(),
            natural_points_for_level(stage.max_level()).unwrap()
        );
        let full = policy
            .plan_verified_amount(exact.original.after, 999)
            .unwrap();
        assert_eq!(full.original.before, full.original.after);
        assert_eq!(full.original.applied_character_exp, 0);
        assert_eq!(full.discarded_at_stage_cap, 999);
        assert_eq!(full.original.natural_points_increase.sp, 0);
        assert_eq!(full.original.natural_points_increase.tp, 0);
        // Opening a later stage does not recover discarded rewards.
        let next = policy
            .upgrade_to(S::Level100)
            .unwrap()
            .plan_verified_amount(full.original.after, 1)
            .unwrap();
        assert_eq!(next.original.after.total_exp(), cap + 1);
    }
}

#[test]
fn incompatible_saved_experience_or_level_rejected_without_downgrade() {
    for stage in [S::Level86, S::Level90, S::Level95] {
        let cap = experience_for_level(stage.max_level()).unwrap();
        let policy = ProgressionPolicy::new(stage);
        let same_level_above = OriginalLevelXp::restore(stage.max_level(), cap + 1).unwrap();
        let higher_level = OriginalLevelXp::restore(
            stage.max_level() + 1,
            experience_for_level(stage.max_level() + 1).unwrap(),
        )
        .unwrap();
        for state in [same_level_above, higher_level] {
            assert_eq!(
                policy.validate_existing(state),
                Err(E::RoleBeyondConfiguredCap)
            );
            assert_eq!(
                policy.plan_verified_amount(state, 0),
                Err(E::RoleBeyondConfiguredCap)
            );
            assert_eq!(
                policy.plan_verified_amount(state, 1),
                Err(E::RoleBeyondConfiguredCap)
            );
        }
    }
}

#[test]
fn default_cn100_is_exact_original_experience_and_natural_points_including_saturation() {
    let policy = ProgressionPolicy::default();
    assert_eq!(policy.capped_experience(), None);
    for level in 1..=100 {
        let initial =
            OriginalLevelXp::restore(level, experience_for_level(level).unwrap()).unwrap();
        for amount in [0, 1, 1000, u64::MAX] {
            let planned = policy.plan_verified_amount(initial, amount).unwrap();
            assert_eq!(planned.original, initial.plan_verified_amount(amount));
            assert_eq!(planned.discarded_at_stage_cap, 0);
        }
    }
    let level99 = OriginalLevelXp::restore(99, experience_for_level(99).unwrap()).unwrap();
    let saturation = policy.plan_verified_amount(level99, u64::MAX).unwrap();
    assert_eq!(saturation.original.after.total_exp(), u64::MAX);
    assert_eq!(saturation.original.after.level(), 100);
    assert_eq!(
        saturation.original.after.natural_points(),
        natural_points_for_level(100).unwrap()
    );
    assert_eq!(
        policy
            .plan_verified_amount(saturation.original.after, 17)
            .unwrap()
            .original
            .unhandled_at_cap,
        17
    );
    assert_eq!(level_for_experience(u64::MAX), 100);
}

#[test]
fn original_gate_is_always_required_and_unknown_only_defaults_to_cn100_original_behavior() {
    for stage in STAGES {
        let policy = ProgressionPolicy::new(stage);
        assert_eq!(policy.admit_content(false, R::Unknown), A::OriginalDenied);
        assert_eq!(
            policy.admit_content(true, R::Unknown),
            if stage == S::Level100 {
                A::Allowed
            } else {
                A::UnknownRequirement
            }
        );
        for required in STAGES {
            assert_eq!(
                policy.admit_content(false, R::Verified(required)),
                A::OriginalDenied
            );
            assert_eq!(
                policy.admit_content(true, R::Verified(required)),
                if stage >= required {
                    A::Allowed
                } else {
                    A::StageLocked
                }
            );
        }
    }
}
