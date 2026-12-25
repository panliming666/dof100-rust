use dof100_domain::{AccountId, CharacterId, NativeRealmKey, native_posttutorial_rewards::*};
use std::num::NonZeroU64;

const EXPECTED: [u32; 7] = [
    10165055, 101010438, 400080187, 400130184, 400180184, 400230182, 400280189,
];

#[test]
fn fixed_layout_matches_the_actual_filtered_job9_resource() {
    let layout = job9_reward_layout(FIRST_STORY_QUEST, 9, 0).unwrap();
    assert_eq!(
        (layout.quest, layout.raw_quest_level, layout.source_ign),
        (3145, 1, 0)
    );
    assert_eq!((layout.raw_fixed_count, layout.selectable_count), (379, 0));
    assert_eq!(layout.base_gold.raw_field(), -1);
    assert_eq!(layout.base_gold.amount(), 0);
    assert_eq!(layout.fixed.len(), 7);
    for (i, (&id, row)) in EXPECTED.iter().zip(layout.fixed).enumerate() {
        assert_eq!(
            row.amount,
            RewardAmount {
                item: id,
                quantity: 1
            }
        );
        assert_eq!(row.raw_job, if i == 0 { -1 } else { 9 });
        assert_eq!(row.raw_growth, -1);
        let expected = if i == 0 {
            (4, (177, 232))
        } else {
            (1, (9, 64))
        };
        assert_eq!(
            (row.category.raw_id(), row.category.catalog_range()),
            expected
        );
    }
    let town = job9_reward_layout(FIRST_TOWN_QUEST, 9, 0).unwrap();
    assert_eq!(
        (town.quest, town.raw_quest_level, town.source_ign),
        (4873, 1, 0)
    );
    assert_eq!(town.raw_fixed_count, 0);
    assert!(town.fixed.is_empty());
    assert_eq!(town.selectable_count, 0);
    assert_eq!(
        town.base_gold,
        BaseGold::SourceZeroTable {
            quest_level_index: 1,
            amount: 101
        }
    );
    assert_eq!(
        (town.base_gold.raw_field(), town.base_gold.amount()),
        (0, 101)
    );
}

#[test]
fn ordered_layout_does_not_accept_extra_unknown_or_reordered_items() {
    let mut original: Vec<_> = EXPECTED
        .iter()
        .map(|&item| RewardAmount { item, quantity: 1 })
        .collect();
    assert!(validate_job9_reward_layout(FIRST_STORY_QUEST, 9, 0, &original).is_some());
    assert!(validate_job9_reward_layout(FIRST_TOWN_QUEST, 9, 0, &[]).is_some());
    assert!(validate_job9_reward_layout(FIRST_TOWN_QUEST, 9, 0, &original).is_none());
    assert!(validate_job9_reward_layout(FIRST_STORY_QUEST, 9, 0, &original[..6]).is_none());
    original.swap(0, 1);
    assert!(validate_job9_reward_layout(FIRST_STORY_QUEST, 9, 0, &original).is_none());
    original.swap(0, 1);
    original[0].quantity = 2;
    assert!(validate_job9_reward_layout(FIRST_STORY_QUEST, 9, 0, &original).is_none());
    original[0].quantity = 1;
    original[0].item = 1;
    assert!(validate_job9_reward_layout(FIRST_STORY_QUEST, 9, 0, &original).is_none());
    for (quest, job, growth) in [
        (3145, 0, 0),
        (3145, 10, 0),
        (3145, 9, 1),
        (4873, 9, 1),
        (4874, 9, 0),
    ] {
        assert_eq!(job9_reward_layout(quest, job, growth), None);
    }
}

fn fixture() -> (TownRewardSnapshot<'static>, VerifiedTownHandIn) {
    let scope = TownRewardScope {
        realm: NativeRealmKey::new(NonZeroU64::new(1).unwrap()),
        owner: AccountId::new(2).unwrap(),
        character: CharacterId::new(3).unwrap(),
        role_revision: 4,
        selection_generation: NonZeroU64::new(5).unwrap(),
    };
    (
        TownRewardSnapshot {
            scope,
            current_player: true,
            in_town: true,
            tutorial_finished: true,
            level: 3,
            job: 9,
            growth: 0,
            accepted: &[9999, FIRST_TOWN_QUEST],
            completed: &[FIRST_STORY_QUEST],
            saved_meeting_ready: true,
            current_gold: Some(0),
        },
        VerifiedTownHandIn {
            scope,
            quest: FIRST_TOWN_QUEST,
            original_hand_in_validated: true,
        },
    )
}

#[test]
fn item_free_4873_wallet_uses_quest_level_table_not_role_level() {
    let (s, p) = fixture();
    assert_eq!(
        plan_4873_wallet(s, p),
        Some(TownWalletCandidate {
            scope: s.scope,
            quest: 4873,
            expected_gold: 0,
            gold_after: 101,
        })
    );
    let later = TownRewardSnapshot {
        level: 5,
        current_gold: Some(200),
        ..s
    };
    assert_eq!(plan_4873_wallet(later, p).unwrap().gold_after, 301);
    assert_eq!(s.current_gold, Some(0));
    assert_eq!(s.accepted, &[9999, 4873]);
    assert_eq!(s.completed, &[3145]);
}

#[test]
fn wallet_rejects_foreign_or_stale_role_scope() {
    let (s, p) = fixture();
    let mut realm = p;
    realm.scope.realm = NativeRealmKey::new(NonZeroU64::new(6).unwrap());
    let mut owner = p;
    owner.scope.owner = AccountId::new(6).unwrap();
    let mut role = p;
    role.scope.character = CharacterId::new(6).unwrap();
    let mut revision = p;
    revision.scope.role_revision += 1;
    let mut selection = p;
    selection.scope.selection_generation = NonZeroU64::new(6).unwrap();
    for proof in [
        realm,
        owner,
        role,
        revision,
        selection,
        VerifiedTownHandIn {
            quest: FIRST_STORY_QUEST,
            ..p
        },
        VerifiedTownHandIn {
            original_hand_in_validated: false,
            ..p
        },
    ] {
        assert_eq!(plan_4873_wallet(s, proof), None);
    }
}

#[test]
fn unknown_wallet_missing_real_quest_state_or_replay_refuse() {
    let (s, p) = fixture();
    for snapshot in [
        TownRewardSnapshot {
            current_gold: None,
            ..s
        },
        TownRewardSnapshot {
            current_player: false,
            ..s
        },
        TownRewardSnapshot {
            in_town: false,
            ..s
        },
        TownRewardSnapshot {
            tutorial_finished: false,
            ..s
        },
        TownRewardSnapshot {
            saved_meeting_ready: false,
            ..s
        },
        TownRewardSnapshot { level: 1, ..s },
        TownRewardSnapshot { level: 101, ..s },
        TownRewardSnapshot { job: 10, ..s },
        TownRewardSnapshot { growth: 1, ..s },
        TownRewardSnapshot { accepted: &[], ..s },
        TownRewardSnapshot {
            accepted: &[3145, 4873],
            ..s
        },
        TownRewardSnapshot {
            accepted: &[4873, 4873],
            ..s
        },
        TownRewardSnapshot {
            completed: &[],
            ..s
        },
        TownRewardSnapshot {
            completed: &[3145, 4873],
            ..s
        },
    ] {
        assert_eq!(plan_4873_wallet(snapshot, p), None);
    }
    let plan = plan_4873_wallet(s, p).unwrap();
    let applied = TownRewardSnapshot {
        accepted: &[],
        completed: &[3145, 4873],
        current_gold: Some(plan.gold_after),
        ..s
    };
    assert_eq!(plan_4873_wallet(applied, p), None);
}

#[test]
fn native_signed_wallet_boundary_never_saturates_or_wraps() {
    let (s, p) = fixture();
    let max = TownRewardSnapshot {
        current_gold: Some(i32::MAX - 101),
        ..s
    };
    assert_eq!(plan_4873_wallet(max, p).unwrap().gold_after, i32::MAX);
    for gold in [-1, i32::MIN, i32::MAX - 100, i32::MAX] {
        let snapshot = TownRewardSnapshot {
            current_gold: Some(gold),
            ..s
        };
        assert_eq!(plan_4873_wallet(snapshot, p), None);
        assert_eq!(snapshot.current_gold, Some(gold));
    }
}
