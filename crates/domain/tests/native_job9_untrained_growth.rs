use dof100_domain::{
    content_stage::{ContentStage, ContentStageError, ProgressionPolicy},
    native_fresh_role::{NativeFreshRoleProfile, plan_native_fresh_role},
    native_initial_career::InitialSkill,
    native_job9_untrained_growth::{
        NativeJob9UntrainedGrowthError as E, NativeJob9UntrainedGrowthFacts as Facts,
        project_native_job9_untrained_growth,
    },
    native_level_progression::{NaturalPoints, OriginalLevelXp, experience_for_level},
};

// All 15 actual C# OBS rows from isolated MySQL run51726287107/job159904592386.
// These are synthetic AddExp inputs, NOT gameplay-earned award authority.
const OBS_SKILLS: [(u16, u8, u8); 22] = [
    (5, 1, 8),
    (8, 1, 9),
    (33, 1, 107),
    (46, 1, 7),
    (108, 1, 10),
    (118, 1, 0),
    (119, 1, 1),
    (120, 1, 2),
    (121, 1, 3),
    (122, 1, 4),
    (123, 1, 5),
    (169, 1, 6),
    (170, 1, 106),
    (172, 1, 102),
    (173, 1, 103),
    (174, 1, 108),
    (187, 1, 104),
    (190, 1, 11),
    (196, 1, 105),
    (197, 1, 109),
    (501, 1, 111),
    (511, 1, 110),
];

// Columns: subject, observed AddExp amount, level, raw cumulative EXP,
// available SP/TP, and whether the actual C# world was durably changed.
type Obs = (u8, u64, u8, u64, u16, u8, bool);
const OBS: [Obs; 15] = [
    (1, 821_159_014, 85, 821_159_014, 10_770, 36, true),
    (1, 1, 86, 821_159_015, 11_010, 37, true),
    (1, 1, 86, 821_159_016, 11_010, 37, true),
    (1, 911_527_566, 89, 1_732_686_582, 11_730, 40, true),
    (1, 1, 90, 1_732_686_583, 11_970, 41, true),
    (1, 1, 90, 1_732_686_584, 11_970, 41, true),
    (1, 1_587_770_665, 94, 3_320_457_249, 13_050, 45, true),
    (1, 1, 95, 3_320_457_250, 13_320, 46, true),
    (1, 1, 95, 3_320_457_251, 13_320, 46, true),
    (1, 1_996_856_470, 99, 5_317_313_721, 14_400, 50, true),
    (1, 1, 100, 5_317_313_722, 14_670, 51, true),
    (1, 1, 100, 5_317_313_722, 14_670, 51, false),
    (3, 5_317_313_721, 99, 5_317_313_721, 14_400, 50, true),
    (3, 2, 100, 5_317_313_723, 14_670, 51, true),
    (3, 1, 100, 5_317_313_723, 14_670, 51, false),
];

fn birth() -> NativeFreshRoleProfile {
    plan_native_fresh_role(9, 0, 1_766_613_600).unwrap()
}

fn rows() -> Vec<InitialSkill> {
    OBS_SKILLS
        .iter()
        .map(|&(id, rank, slot)| InitialSkill { id, rank, slot })
        .collect()
}

fn facts<'a>(
    xp: OriginalLevelXp,
    skills: &'a [InitialSkill],
    available_points: NaturalPoints,
) -> Facts<'a> {
    Facts {
        job: Some(9),
        raw_grow: Some(0),
        progression: Some(xp),
        skills: Some(skills),
        sp_spent: Some(0),
        tp_spent: Some(0),
        sp_bonus: Some(0),
        tp_bonus: Some(0),
        profession_absent: Some(true),
        contract_absent: Some(true),
        accepted_quests: Some(&[]),
        completed_quests: Some(&[]),
        available_points: Some(available_points),
    }
}

#[test]
fn original_100_projection_matches_all_actual_observed_growth_rows() {
    let birth = birth();
    let skills = rows();
    let mut subject = OriginalLevelXp::level_one();
    let mut sibling = OriginalLevelXp::level_one();
    let policy = ProgressionPolicy::default();
    for (id, amount, level, exp, sp, tp, changed) in OBS {
        let before = if id == 1 { subject } else { sibling };
        // Test-only arithmetic input from the C# oracle, not an award endpoint.
        let plan = policy.plan_verified_amount(before, amount).unwrap();
        let xp = OriginalLevelXp::restore(level, exp).unwrap();
        assert_eq!(plan.original.after, xp);
        assert_eq!(plan.original.before != xp, changed);
        assert_eq!(plan.discarded_at_stage_cap, 0);
        let points = NaturalPoints { sp, tp };
        let result =
            project_native_job9_untrained_growth(&birth, facts(xp, &skills, points), policy)
                .unwrap();
        assert_eq!(result.progression(), xp);
        assert_eq!(result.skills(), skills.as_slice());
        assert_eq!(result.available_points(), points);
        if id == 1 {
            subject = xp;
        } else {
            sibling = xp;
        }
    }
    assert_eq!(subject.total_exp(), 5_317_313_722);
    assert_eq!(sibling.total_exp(), 5_317_313_723);
    assert_eq!(birth.progression(), OriginalLevelXp::level_one());
}

#[test]
fn optional_stage_caps_project_same_skill_rows_and_exact_points_without_banking() {
    // New project's CN100 stage policy, NOT a historical 86/90/95 C# oracle.
    let birth = birth();
    let skills = rows();
    for (stage, cap, sp, tp) in [
        (ContentStage::Level86, 821_159_015, 11_010, 37),
        (ContentStage::Level90, 1_732_686_583, 11_970, 41),
        (ContentStage::Level95, 3_320_457_250, 13_320, 46),
    ] {
        let policy = ProgressionPolicy::new(stage);
        let level = stage.max_level();
        assert_eq!(experience_for_level(level).unwrap(), cap);
        let before = OriginalLevelXp::restore(level - 1, cap - 1).unwrap();
        let plan = policy.plan_verified_amount(before, 2).unwrap();
        let points = NaturalPoints { sp, tp };
        let projected = project_native_job9_untrained_growth(
            &birth,
            facts(plan.original.after, &skills, points),
            policy,
        )
        .unwrap();
        assert_eq!(projected.progression().total_exp(), cap);
        assert_eq!(projected.progression().level(), level);
        assert_eq!(projected.skills(), skills.as_slice());
        assert_eq!(projected.available_points(), points);
        assert_eq!(plan.discarded_at_stage_cap, 1);
        let capped = projected.progression();
        let again = policy.plan_verified_amount(capped, 50).unwrap();
        assert_eq!(again.original.after, capped);
        assert_eq!(again.discarded_at_stage_cap, 50);
        let reopened = policy.upgrade_to(ContentStage::Level100).unwrap();
        let new = reopened.plan_verified_amount(capped, 1).unwrap();
        assert_eq!(new.original.after.total_exp(), cap + 1);
        assert_eq!(
            project_native_job9_untrained_growth(
                &birth,
                facts(new.original.after, &skills, points),
                policy,
            ),
            Err(E::Stage(ContentStageError::RoleBeyondConfiguredCap))
        );
        assert!(
            project_native_job9_untrained_growth(
                &birth,
                facts(new.original.after, &skills, points),
                reopened,
            )
            .is_ok()
        );
    }
}

#[test]
fn rejects_unknown_or_unsupported_current_growth_context() {
    let birth = birth();
    let skills = rows();
    let xp = OriginalLevelXp::level_one();
    let known = facts(xp, &skills, NaturalPoints { sp: 0, tp: 0 });
    let project =
        |facts| project_native_job9_untrained_growth(&birth, facts, ProgressionPolicy::default());
    for unknown in [
        Facts { job: None, ..known },
        Facts {
            raw_grow: None,
            ..known
        },
        Facts {
            progression: None,
            ..known
        },
        Facts {
            skills: None,
            ..known
        },
        Facts {
            sp_spent: None,
            ..known
        },
        Facts {
            tp_spent: None,
            ..known
        },
        Facts {
            sp_bonus: None,
            ..known
        },
        Facts {
            tp_bonus: None,
            ..known
        },
        Facts {
            profession_absent: None,
            ..known
        },
        Facts {
            contract_absent: None,
            ..known
        },
        Facts {
            accepted_quests: None,
            ..known
        },
        Facts {
            completed_quests: None,
            ..known
        },
        Facts {
            available_points: None,
            ..known
        },
    ] {
        assert_eq!(project(unknown), Err(E::UnknownObservation));
    }
    for unsupported in [
        Facts {
            sp_spent: Some(1),
            ..known
        },
        Facts {
            tp_spent: Some(1),
            ..known
        },
        Facts {
            sp_bonus: Some(1),
            ..known
        },
        Facts {
            tp_bonus: Some(1),
            ..known
        },
        Facts {
            profession_absent: Some(false),
            ..known
        },
        Facts {
            contract_absent: Some(false),
            ..known
        },
        Facts {
            accepted_quests: Some(&[6413]),
            ..known
        },
        Facts {
            completed_quests: Some(&[6413]),
            ..known
        },
    ] {
        assert_eq!(project(unsupported), Err(E::UnsupportedSkillContext));
    }
    for wrong in [
        Facts {
            job: Some(10),
            ..known
        },
        Facts {
            raw_grow: Some(1),
            ..known
        },
        Facts {
            raw_grow: Some(16),
            ..known
        },
    ] {
        assert_eq!(project(wrong), Err(E::WrongCareer));
    }
    let other = plan_native_fresh_role(10, 0, 1_766_613_600).unwrap();
    assert_eq!(
        project_native_job9_untrained_growth(&other, known, ProgressionPolicy::default()),
        Err(E::WrongCareer)
    );
    assert_eq!(
        project(Facts {
            available_points: Some(NaturalPoints { sp: 1, tp: 0 }),
            ..known
        }),
        Err(E::PointMismatch)
    );
}

#[test]
fn validates_complete_original_rows_without_assigning_new_slots() {
    let birth = birth();
    let skills = rows();
    let xp = OriginalLevelXp::level_one();
    let points = NaturalPoints { sp: 0, tp: 0 };
    let project = |skills| {
        project_native_job9_untrained_growth(
            &birth,
            facts(xp, skills, points),
            ProgressionPolicy::default(),
        )
    };
    let mut reordered = skills.clone();
    reordered.reverse();
    assert_eq!(project(&reordered).unwrap().skills(), skills.as_slice());
    assert_eq!(project(&skills[..21]), Err(E::SkillRowsMismatch));
    let mut rank_changed = skills.clone();
    rank_changed[0].rank = 2;
    assert_eq!(project(&rank_changed), Err(E::SkillRowsMismatch));
    let mut slot_changed = skills.clone();
    slot_changed[0].slot = 254;
    assert_eq!(project(&slot_changed), Err(E::SkillRowsMismatch));
    let mut duplicate = skills.clone();
    duplicate[0] = duplicate[1];
    assert_eq!(project(&duplicate), Err(E::SkillRowsMismatch));
    let mut extra = skills.clone();
    extra.push(InitialSkill {
        id: 179,
        rank: 1,
        slot: 200,
    });
    assert_eq!(project(&extra), Err(E::SkillRowsMismatch));
}
