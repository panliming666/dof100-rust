use dof100_domain::{
    FatigueDay,
    native_fresh_role::{FreshRoleProfileError, plan_native_fresh_role},
    native_initial_career::{InitialCareerError, initial_career},
    native_level_progression::{NaturalPoints, OriginalLevelXp},
    native_starter_equipment::{
        FreshStarterAttributes, StarterSkillEvidence, plan_native_starter_equipment,
    },
};

const BRANCH_COUNTS: [u8; 16] = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
const SAMPLE: i64 = 1766613600;

#[test]
fn all_original_careers_have_one_coherent_full_profile() {
    let mut count = 0;
    let mut skill_count = 0;
    for (job, branch_count) in BRANCH_COUNTS.into_iter().enumerate() {
        for branch in 0..branch_count {
            let job = job as u8;
            let profile = plan_native_fresh_role(job, branch, SAMPLE).unwrap();
            let career = profile.career();
            assert_eq!(career, &initial_career(job, branch).unwrap());
            assert_eq!(
                (
                    career.job(),
                    career.branch(),
                    career.level(),
                    career.awakening_stage()
                ),
                (job, branch, 1, 0)
            );
            let proof = match (job, branch) {
                (0, 1) => Some(33),
                (11, 4) => Some(95),
                _ => None,
            }
            .map(|skill_id| StarterSkillEvidence {
                job,
                branch,
                skill_id,
                skill_level: 1,
            });
            let expected_kit = plan_native_starter_equipment(job, branch, 1, proof).unwrap();
            assert_eq!(profile.starter_equipment(), &expected_kit);
            let rows = profile.starter_equipment().rows();
            assert_eq!(
                rows.map(|row| row.metadata.slot.internal_slot()),
                [11, 12, 13, 14, 15, 16]
            );
            assert_eq!(
                rows.map(|row| row.metadata.slot.actor_slot()),
                [12, 15, 14, 18, 16, 17]
            );
            for row in rows {
                assert_eq!(row.current_durability, row.metadata.max_durability);
                assert_eq!(row.attributes, FreshStarterAttributes::NoExplicitRecords);
            }
            assert_eq!(profile.created_utc_seconds(), SAMPLE);
            assert_eq!(profile.fatigue_day(), FatigueDay::from_unix_seconds(SAMPLE));
            assert_eq!(profile.progression(), OriginalLevelXp::level_one());
            assert_eq!(
                profile.progression().natural_points(),
                NaturalPoints { sp: 0, tp: 0 }
            );
            assert_eq!((profile.gold(), profile.sp_spent()), (0, 0));
            assert_eq!(
                (profile.fatigue_limit(), profile.fatigue_remaining()),
                (156, 156)
            );
            let loc = profile.location();
            assert_eq!(
                (loc.town(), loc.area(), loc.x(), loc.y()),
                (38, 0, 1677, 222)
            );
            assert!(!profile.tutorial_finished());
            assert!(profile.raw_accepted_quests().is_empty());
            assert!(profile.raw_completed_quests().is_empty());
            assert!(profile.raw_inventory().is_empty());
            assert!(profile.raw_avatar_inventory().is_empty());
            assert_eq!(
                (
                    profile.inventory_expansion_stage(),
                    profile.personal_cargo_expansion_stage(),
                    profile.personal_cargo_capacity()
                ),
                (0, 0, 8)
            );
            count += 1;
            skill_count += career.skills().len();
        }
    }
    assert_eq!((count, skill_count), (77, 970));
}

#[test]
fn canonical_aliases_normalize_before_equipment_and_no_high_awakened_branch_is_invented() {
    for job in [9, 10] {
        assert_eq!(
            plan_native_fresh_role(job, 1, SAMPLE).unwrap(),
            plan_native_fresh_role(job, 0, SAMPLE).unwrap()
        );
    }
    for (job, branch) in [
        (16, 0),
        (255, 0),
        (0, 6),
        (0, 16),
        (9, 2),
        (10, 17),
        (15, 5),
        (11, 255),
    ] {
        assert_eq!(
            plan_native_fresh_role(job, branch, SAMPLE),
            Err(FreshRoleProfileError::Career(
                InitialCareerError::UnsupportedCareer
            ))
        );
    }
}

#[test]
fn light_weapon_proof_is_already_in_the_same_skill_plan() {
    for (job, branch, skill_id, expected_slot) in [(0, 1, 33, 109), (11, 4, 95, 106)] {
        let profile = plan_native_fresh_role(job, branch, SAMPLE).unwrap();
        assert_eq!(
            profile.starter_equipment().rows()[0].metadata.template,
            401040091
        );
        assert!(
            profile
                .career()
                .skills()
                .iter()
                .any(|row| row.id == skill_id && row.rank == 1 && row.slot == expected_slot)
        );
    }
    // The original unrelated rank33/95 or a previous profile is not a
    // supplied proof. These valid careers instead have their own starter.
    for (job, branch) in [(0, 0), (0, 2), (11, 3), (11, 5), (9, 0)] {
        let profile = plan_native_fresh_role(job, branch, SAMPLE).unwrap();
        assert_ne!(
            profile.starter_equipment().rows()[0].metadata.template,
            401040091
        );
    }
}

#[test]
fn creation_time_and_fatigue_anchor_share_one_sample_at_china_six() {
    // Unix day 20000 at UTC22:00 = China next day 06:00.
    let boundary = 20000_i64 * 86400 + 79200;
    let prior = plan_native_fresh_role(0, 0, boundary - 1).unwrap();
    let at = plan_native_fresh_role(0, 0, boundary).unwrap();
    let after = plan_native_fresh_role(0, 0, boundary + 1).unwrap();
    assert_eq!(prior.fatigue_day().ordinal(), 20000);
    assert_eq!(at.fatigue_day().ordinal(), 20001);
    assert_eq!(after.fatigue_day(), at.fatigue_day());
    assert_eq!(prior.created_utc_seconds(), boundary - 1);
    assert_eq!(at.created_utc_seconds(), boundary);
    assert_eq!(after.created_utc_seconds(), boundary + 1);
    assert_eq!(prior.starter_equipment(), at.starter_equipment());
    assert_eq!(prior.career(), at.career());
}

#[test]
fn invalid_clock_is_rejected_not_replaced_by_a_default() {
    for timestamp in [i64::MIN, -1, 253402272000, i64::MAX] {
        assert_eq!(
            plan_native_fresh_role(0, 0, timestamp),
            Err(FreshRoleProfileError::InvalidCreationTime)
        );
    }
    for timestamp in [0, 253402271999] {
        assert_eq!(
            plan_native_fresh_role(0, 0, timestamp)
                .unwrap()
                .created_utc_seconds(),
            timestamp
        );
    }
}

#[test]
fn fresh_projection_does_not_mutate_synthetic_role_or_external_birth_data() {
    let mut role = dof100_domain::Character::new(
        dof100_domain::CharacterId::new(1).unwrap(),
        dof100_domain::AccountId::new(1).unwrap(),
        "Synthetic".to_string(),
    )
    .unwrap();
    role.credit_gold(450).unwrap();
    let before = role.clone();
    let profile = plan_native_fresh_role(0, 1, SAMPLE).unwrap();
    assert_eq!(role, before);
    assert_eq!(role.gold(), 450);
    assert!(role.fatigue().is_none());
    assert!(role.native_bag().is_none());
    assert!(role.native_wear().is_none());
    assert!(role.native_faction().is_none());
    assert_eq!(profile.gold(), 0);
    assert_eq!(profile.clone(), profile);
}
