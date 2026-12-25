use dof100_domain::{
    AccountId, CharacterId, native_quest_object::*, native_quest_steps::MapStepEntry,
};
use std::num::NonZeroU64;

const ACTIVE: &[u16] = &[9999, PARENT, CHILD];
const COMPLETED: &[u16] = &[3332, 3346, 2222];

fn fixture() -> (ObjectStepSnapshot, VerifiedObjectStep) {
    let entry = MapStepEntry {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        stamp: NonZeroU64::new(3).unwrap(),
    };
    (
        ObjectStepSnapshot {
            entry,
            chain: CHILD,
            dungeon: DUNGEON,
            maze: MAZE,
            map: TARGET_ROOM,
            difficulty: 0,
            level: 48,
            job: 0,
            growth: 0,
            current_player: true,
            loaded: true,
            alive: true,
            admitted_route_matches: true,
            settlement_published: false,
            already_destroyed: false,
            native_eligibility_validated: true,
            gold: 1000,
        },
        VerifiedObjectStep {
            entry,
            chain: CHILD,
            dungeon: DUNGEON,
            maze: MAZE,
            map: TARGET_ROOM,
            difficulty: 0,
            object_code: OBJECT_CODE,
            original_object_validated: true,
        },
    )
}

#[test]
fn verified_lv48_object_plans_only_child_next_and_exact_absolute_wallet() {
    let (s, p) = fixture();
    let active = ACTIVE.to_vec();
    let completed = COMPLETED.to_vec();
    let plan = plan_object_step(s, p, &active, &completed).unwrap();
    assert_eq!(
        plan,
        ObjectStepCandidate {
            entry: s.entry,
            retained_parent: 3347,
            completed_child: 3425,
            remove_active_child: 3425,
            append_active_child: 3426,
            expected_gold: 1000,
            gold_after: 4132,
        }
    );
    assert_eq!(active, ACTIVE);
    assert_eq!(completed, COMPLETED);
}

#[test]
fn stale_or_foreign_entry_and_mismatched_route_are_rejected() {
    let (s, p) = fixture();
    let mut different_account = p;
    different_account.entry.account = AccountId::new(4).unwrap();
    let mut different_role = p;
    different_role.entry.character = CharacterId::new(5).unwrap();
    let mut different_stamp = p;
    different_stamp.entry.stamp = NonZeroU64::new(6).unwrap();
    for proof in [
        different_account,
        different_role,
        different_stamp,
        VerifiedObjectStep { chain: PARENT, ..p },
        VerifiedObjectStep { dungeon: 62, ..p },
        VerifiedObjectStep { maze: 4, ..p },
        VerifiedObjectStep {
            map: FIRST_ROOM,
            ..p
        },
        VerifiedObjectStep { difficulty: 1, ..p },
        VerifiedObjectStep {
            object_code: OBJECT_CODE + 1,
            ..p
        },
        VerifiedObjectStep {
            original_object_validated: false,
            ..p
        },
    ] {
        assert_eq!(plan_object_step(s, proof, ACTIVE, COMPLETED), None);
    }
    for (snapshot, proof) in [
        (
            ObjectStepSnapshot {
                map: FIRST_ROOM,
                ..s
            },
            VerifiedObjectStep {
                map: FIRST_ROOM,
                ..p
            },
        ),
        (
            ObjectStepSnapshot { chain: PARENT, ..s },
            VerifiedObjectStep { chain: PARENT, ..p },
        ),
        (
            ObjectStepSnapshot { dungeon: 62, ..s },
            VerifiedObjectStep { dungeon: 62, ..p },
        ),
        (
            ObjectStepSnapshot { maze: 4, ..s },
            VerifiedObjectStep { maze: 4, ..p },
        ),
        (
            ObjectStepSnapshot { difficulty: 1, ..s },
            VerifiedObjectStep { difficulty: 1, ..p },
        ),
    ] {
        assert_eq!(plan_object_step(snapshot, proof, ACTIVE, COMPLETED), None);
    }
}

#[test]
fn unready_and_unsupported_character_profiles_fail_closed() {
    let (s, p) = fixture();
    for snapshot in [
        ObjectStepSnapshot {
            current_player: false,
            ..s
        },
        ObjectStepSnapshot { loaded: false, ..s },
        ObjectStepSnapshot { alive: false, ..s },
        ObjectStepSnapshot {
            admitted_route_matches: false,
            ..s
        },
        ObjectStepSnapshot {
            settlement_published: true,
            ..s
        },
        ObjectStepSnapshot {
            already_destroyed: true,
            ..s
        },
        ObjectStepSnapshot {
            native_eligibility_validated: false,
            ..s
        },
        ObjectStepSnapshot { level: 47, ..s },
        ObjectStepSnapshot { level: 49, ..s },
        ObjectStepSnapshot { job: 1, ..s },
        ObjectStepSnapshot { growth: 1, ..s },
    ] {
        assert_eq!(plan_object_step(snapshot, p, ACTIVE, COMPLETED), None);
    }
}

#[test]
fn invalid_quest_state_or_replay_never_plans_another_reward() {
    let (s, p) = fixture();
    for active in [
        &[][..],
        &[PARENT],
        &[CHILD],
        &[PARENT, PARENT, CHILD],
        &[PARENT, CHILD, CHILD],
        &[PARENT, CHILD, NEXT],
        &[PARENT, NEXT],
    ] {
        assert_eq!(plan_object_step(s, p, active, COMPLETED), None);
    }
    for completed in [
        &[][..],
        &[3332],
        &[3346],
        &[3332, 3346, PARENT],
        &[3332, 3346, CHILD],
        &[3332, 3346, NEXT],
    ] {
        assert_eq!(plan_object_step(s, p, ACTIVE, completed), None);
    }
    let plan = plan_object_step(s, p, ACTIVE, COMPLETED).unwrap();
    let updated = ObjectStepSnapshot {
        gold: plan.gold_after,
        ..s
    };
    assert_eq!(
        plan_object_step(
            updated,
            p,
            &[9999, PARENT, NEXT],
            &[3332, 3346, 2222, CHILD],
        ),
        None
    );
}

#[test]
fn wallet_checked_at_native_signed_limit_without_input_mutation() {
    let (s, p) = fixture();
    let max = ObjectStepSnapshot {
        gold: i32::MAX - GOLD,
        ..s
    };
    let plan = plan_object_step(max, p, ACTIVE, COMPLETED).unwrap();
    assert_eq!(plan.expected_gold, i32::MAX - GOLD);
    assert_eq!(plan.gold_after, i32::MAX);
    for gold in [-1, i32::MIN, i32::MAX - GOLD + 1, i32::MAX] {
        let rejected = ObjectStepSnapshot { gold, ..s };
        assert_eq!(plan_object_step(rejected, p, ACTIVE, COMPLETED), None);
        assert_eq!(rejected.gold, gold);
    }
}
