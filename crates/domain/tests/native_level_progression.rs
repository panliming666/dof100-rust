use dof100_domain::native_level_progression::{
    LevelProgressionError, NaturalPoints, OriginalLevelXp, experience_for_level,
    level_for_experience, natural_points_for_level,
};

// Independent expected cumulative level thresholds from the original table.
const LEVEL_EXP: [u64; 100] = [
    0, 1000, 2035, 3315, 5260, 8500, 13875, 22435, 35440, 54360, 80875, 116875, 164460, 225940,
    303835, 400875, 520000, 720648, 952342, 1218958, 1524600, 1873600, 2270518, 2720142, 3227488,
    3797800, 4436550, 5140590, 5928910, 6807990, 7784550, 8865550, 10058190, 11369910, 12808390,
    14381550, 16097550, 18104758, 20283837, 22644333, 25196050, 27949050, 30913653, 34100437,
    37520238, 41184150, 46014775, 51174583, 56678202, 62540578, 68776975, 75402975, 82434478,
    89887702, 97779183, 108015343, 118830718, 130246758, 142285303, 154968583, 168319218,
    182360218, 197114983, 212607303, 228359324, 244631516, 261440391, 278802719, 296735528,
    315256104, 335553482, 356459482, 377991744, 400168160, 423006874, 446526282, 470745032,
    495682024, 521356410, 547457770, 574575915, 602736915, 631967170, 662293410, 693742695,
    821159015, 1026701515, 1236191595, 1449722135, 1732686583, 2021310320, 2315706532, 2615990668,
    2922280486, 3320457250, 3719032191, 4118005308, 4517376603, 4917146074, 5317313722,
];

// Expected cumulative SP, not a second copy of the per-level award vector.
const LEVEL_SP: [u16; 100] = [
    0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 330, 390, 450, 510, 570, 630, 690, 750, 810, 870,
    960, 1050, 1140, 1230, 1320, 1410, 1500, 1590, 1680, 1770, 1890, 2010, 2130, 2250, 2370, 2490,
    2610, 2730, 2850, 2970, 3090, 3210, 3330, 3450, 3570, 3690, 3810, 3930, 4050, 4170, 4320, 4470,
    4620, 4770, 4920, 5070, 5220, 5370, 5520, 5670, 5850, 6030, 6210, 6390, 6570, 6750, 6930, 7110,
    7290, 7470, 7680, 7890, 8100, 8310, 8520, 8730, 8940, 9150, 9360, 9570, 9810, 10050, 10290,
    10530, 10770, 11010, 11250, 11490, 11730, 11970, 12240, 12510, 12780, 13050, 13320, 13590,
    13860, 14130, 14400, 14670,
];

#[test]
fn every_original_level_threshold_and_neighbor_is_exact() {
    for (i, total) in LEVEL_EXP.into_iter().enumerate() {
        let level = (i + 1) as u8;
        assert_eq!(experience_for_level(level), Ok(total));
        assert_eq!(level_for_experience(total), level);
        assert_eq!(
            OriginalLevelXp::restore(level, total).unwrap().total_exp(),
            total
        );
        if level > 1 {
            assert_eq!(level_for_experience(total - 1), level - 1);
            assert_eq!(
                OriginalLevelXp::restore(level, total - 1),
                Err(LevelProgressionError::InconsistentExperience)
            );
            let prior = OriginalLevelXp::restore(level - 1, total - 1).unwrap();
            let plan = prior.plan_verified_amount(1);
            assert_eq!((plan.after.level(), plan.after.total_exp()), (level, total));
        }
        assert_eq!(level_for_experience(total + 1), level);
    }
}

#[test]
fn all_natural_points_match_the_original_level_tables() {
    for (i, expected_sp) in LEVEL_SP.into_iter().enumerate() {
        let level = (i + 1) as u8;
        let expected = NaturalPoints {
            sp: expected_sp,
            tp: if level < 50 { 0 } else { level - 49 },
        };
        assert_eq!(natural_points_for_level(level), Ok(expected));
        let state = OriginalLevelXp::restore(level, LEVEL_EXP[i]).unwrap();
        assert_eq!(state.natural_points(), expected);
    }
    assert_eq!(
        natural_points_for_level(100),
        Ok(NaturalPoints { sp: 14670, tp: 51 })
    );
}

#[test]
fn fresh_role_and_zero_amount_do_not_change_state() {
    let start = OriginalLevelXp::level_one();
    assert_eq!((start.level(), start.total_exp()), (1, 0));
    assert_eq!(start.natural_points(), NaturalPoints { sp: 0, tp: 0 });
    for (i, total) in LEVEL_EXP.into_iter().enumerate() {
        let state = OriginalLevelXp::restore((i + 1) as u8, total + 10).unwrap();
        let plan = state.plan_verified_amount(0);
        assert_eq!((plan.before, plan.after), (state, state));
        assert_eq!(
            (
                plan.applied_character_exp,
                plan.unhandled_at_cap,
                plan.unapplied_saturation
            ),
            (0, 0, 0)
        );
        assert_eq!(plan.natural_points_increase, NaturalPoints { sp: 0, tp: 0 });
    }
}

#[test]
fn one_amount_can_cross_many_levels_and_natural_point_boundaries() {
    let before = OriginalLevelXp::restore(49, 56678202).unwrap();
    let plan = before.plan_verified_amount(423006874 - before.total_exp());
    assert_eq!(plan.before, before);
    assert_eq!(
        (plan.after.level(), plan.after.total_exp()),
        (75, 423006874)
    );
    assert_eq!(
        plan.natural_points_increase,
        NaturalPoints { sp: 4470, tp: 26 }
    );
    assert_eq!(plan.applied_character_exp, 366328672);
}

#[test]
fn cap_crossing_keeps_surplus_but_already_capped_role_receives_no_extra() {
    let before = OriginalLevelXp::restore(99, 5317313721).unwrap();
    let plan = before.plan_verified_amount(9);
    assert_eq!(
        (plan.after.level(), plan.after.total_exp()),
        (100, 5317313730)
    );
    assert_eq!(
        plan.natural_points_increase,
        NaturalPoints { sp: 270, tp: 1 }
    );
    assert_eq!(
        (
            plan.applied_character_exp,
            plan.unhandled_at_cap,
            plan.unapplied_saturation
        ),
        (9, 0, 0)
    );
    let capped = plan.after.plan_verified_amount(100);
    assert_eq!((capped.before, capped.after), (plan.after, plan.after));
    assert_eq!(
        (
            capped.applied_character_exp,
            capped.unhandled_at_cap,
            capped.unapplied_saturation
        ),
        (0, 100, 0)
    );
    assert_eq!(
        capped.natural_points_increase,
        NaturalPoints { sp: 0, tp: 0 }
    );
    assert_eq!(level_for_experience(5717879546), 100);
    assert_eq!(level_for_experience(5717879547), 100);
}

#[test]
fn arithmetic_saturates_without_overflow_or_reinterpreting_unhandled_amount() {
    let before = OriginalLevelXp::restore(2, 1000).unwrap();
    let plan = before.plan_verified_amount(u64::MAX);
    assert_eq!(
        (plan.after.level(), plan.after.total_exp()),
        (100, u64::MAX)
    );
    assert_eq!(plan.applied_character_exp, u64::MAX - 1000);
    assert_eq!(plan.unapplied_saturation, 1000);
    assert_eq!(plan.unhandled_at_cap, 0);
    let capped = plan.after.plan_verified_amount(u64::MAX);
    assert_eq!(capped.after, plan.after);
    assert_eq!(capped.unhandled_at_cap, u64::MAX);
    assert_eq!(capped.applied_character_exp, 0);
    assert_eq!(capped.unapplied_saturation, 0);
}

#[test]
fn rejects_inconsistent_or_unknown_level_without_legacy_repair() {
    for level in [0, 101, u8::MAX] {
        assert_eq!(
            experience_for_level(level),
            Err(LevelProgressionError::InvalidLevel)
        );
        assert_eq!(
            natural_points_for_level(level),
            Err(LevelProgressionError::InvalidLevel)
        );
        assert_eq!(
            OriginalLevelXp::restore(level, 0),
            Err(LevelProgressionError::InvalidLevel)
        );
    }
    for (level, total_exp) in [
        (1, 1000),
        (2, 0),
        (49, 0),
        (99, 5317313722),
        (100, 5317313721),
    ] {
        assert_eq!(
            OriginalLevelXp::restore(level, total_exp),
            Err(LevelProgressionError::InconsistentExperience)
        );
    }
    assert_eq!(
        OriginalLevelXp::restore(100, u64::MAX).unwrap().total_exp(),
        u64::MAX
    );
}
