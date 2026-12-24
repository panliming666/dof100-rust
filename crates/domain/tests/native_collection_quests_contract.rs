use dof100_domain::native_collection_quests::{
    CollectionBag, CollectionProjectionScope, CollectionQuestError, CollectionStack,
    VerifiedCollectionHandIn, collection_remaining, definition, definitions, plan_collection_costs,
};
use dof100_domain::{AccountId, CharacterId, ItemId};

const SCOPE: CollectionProjectionScope = CollectionProjectionScope {
    collection_owner_verified: true,
    prerequisites_met: true,
};

fn stack(slot: u16, template: u64, quantity: u64) -> CollectionStack {
    CollectionStack {
        slot,
        item: ItemId::new(template).unwrap(),
        quantity,
        locked: false,
    }
}

fn bag(gold: u32, stacks: &[CollectionStack]) -> CollectionBag<'_> {
    CollectionBag {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision: 3,
        gold,
        stacks,
    }
}

fn authorized(quest: u16) -> VerifiedCollectionHandIn {
    VerifiedCollectionHandIn {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        revision: 3,
        quest,
        accepted: true,
        completed: false,
        character_eligible: true,
        step_eligible: true,
        prerequisites_met: true,
        collection_cost_owner_verified: true,
    }
}

#[test]
fn actual_catalog_numeric_fingerprint_and_shape() {
    assert_eq!(definitions().len(), 397);
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut last = 0;
    let mut largest = 0;
    for def in definitions() {
        assert!(def.quest > last);
        last = def.quest;
        largest = largest.max(def.requirements.len());
        for value in [u64::from(def.quest), def.requirements.len() as u64] {
            hash = (hash ^ value).wrapping_mul(0x100_0000_01b3);
        }
        for &(id, count) in def.requirements {
            assert!(count > 0);
            for value in [u64::from(id), u64::from(count)] {
                hash = (hash ^ value).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    assert_eq!(largest, 6);
    assert_eq!(hash, 0xbc88_c46d_4c6f_c538);
    assert_eq!(
        definition(5654).unwrap().requirements,
        &[(4365, 1), (4366, 4)]
    );
    assert_eq!(definition(20738).unwrap().requirements, &[(10002610, 1)]);
    assert_eq!(definition(4745).unwrap().requirements, &[(2, 30)]);
}

#[test]
fn every_ordinary_collection_definition_has_ordered_missing_bits() {
    // These rows are synthetic trusted helper views; this test does not
    // certify physical item categories or native bag placement.
    for def in definitions().iter().filter(|def| def.quest != 4745) {
        let mut gold = 0;
        let mut rows = Vec::new();
        assert_eq!(
            collection_remaining(def.quest, bag(0, &[]), SCOPE),
            Ok((1u32 << def.requirements.len()) - 1)
        );
        for (index, &(id, count)) in def.requirements.iter().enumerate() {
            if id == 0 {
                gold = count;
            } else {
                rows.push(stack(177 + index as u16, u64::from(id), u64::from(count)));
            }
        }
        assert_eq!(
            collection_remaining(def.quest, bag(gold, &rows), SCOPE),
            Ok(0)
        );
        for (index, &(id, _)) in def.requirements.iter().enumerate() {
            let mut missing = rows.clone();
            let mut missing_gold = gold;
            if id == 0 {
                missing_gold = 0;
            } else {
                missing.retain(|row| row.item.get() != u64::from(id));
            }
            assert_eq!(
                collection_remaining(def.quest, bag(missing_gold, &missing), SCOPE),
                Ok(1 << index)
            );
        }
    }
}

#[test]
fn slot_expansion_objective_uses_wallet_and_row_bits_not_amount_sum() {
    assert_eq!(
        definition(649).unwrap().requirements,
        &[(0, 150000), (3033, 1000), (3036, 1000)]
    );
    let rows = [stack(121, 3033, 1000), stack(122, 3036, 999)];
    assert_eq!(
        collection_remaining(649, bag(149999, &rows), SCOPE),
        Ok(0b101)
    );
    assert_eq!(
        collection_remaining(649, bag(150000, &rows), SCOPE),
        Ok(0b100)
    );
}

#[test]
fn locked_items_are_not_counted_and_unrelated_items_do_not_help() {
    let rows = [
        stack(177, 4365, 1),
        stack(178, 4366, 2),
        CollectionStack {
            locked: true,
            ..stack(179, 4366, 2)
        },
        stack(180, 4364, 100),
    ];
    assert_eq!(collection_remaining(5654, bag(0, &rows), SCOPE), Ok(0b10));
    let mut unlocked = rows;
    unlocked[2].locked = false;
    assert_eq!(collection_remaining(5654, bag(0, &unlocked), SCOPE), Ok(0));
}

#[test]
fn reverse_saved_row_order_and_wallet_debit_are_preserved() {
    let rows = [
        stack(130, 3033, 300),
        stack(125, 3033, 800),
        CollectionStack {
            locked: true,
            ..stack(151, 3033, 500)
        },
        stack(140, 3036, 1200),
    ];
    let unchanged = rows;
    let plan = plan_collection_costs(bag(160000, &rows), authorized(649)).unwrap();
    assert_eq!(plan.quest, 649);
    assert_eq!(plan.gold_before, 160000);
    assert_eq!(plan.gold_after, 10000);
    assert_eq!(plan.account, authorized(649).account);
    assert_eq!(plan.character, authorized(649).character);
    assert_eq!(plan.revision, 3);
    assert_eq!(
        plan.debits
            .iter()
            .map(|d| (d.slot, d.item.get(), d.quantity_before, d.quantity_after))
            .collect::<Vec<_>>(),
        [
            (125, 3033, 800, 0),
            (130, 3033, 300, 100),
            (140, 3036, 1200, 200)
        ]
    );
    assert_eq!(rows, unchanged);
}

#[test]
fn original_chalice_collection_costs_do_not_grant_acceptance_items() {
    let rows = [
        stack(177, 4365, 1),
        stack(179, 4366, 2),
        stack(178, 4366, 3),
    ];
    let plan = plan_collection_costs(bag(0, &rows), authorized(5654)).unwrap();
    assert_eq!(
        plan.debits
            .iter()
            .map(|d| (d.slot, d.item.get(), d.quantity_after))
            .collect::<Vec<_>>(),
        [(177, 4365, 0), (178, 4366, 0), (179, 4366, 1)]
    );
    assert_eq!(collection_remaining(5654, bag(0, &rows), SCOPE), Ok(0));
}

#[test]
fn insufficiency_returns_mask_and_no_partial_debit() {
    let rows = [
        stack(121, 3033, 1000),
        CollectionStack {
            locked: true,
            ..stack(122, 3036, 1000)
        },
    ];
    let unchanged = rows;
    assert_eq!(
        plan_collection_costs(bag(149999, &rows), authorized(649)),
        Err(CollectionQuestError::Insufficient {
            missing_mask: 0b101
        })
    );
    assert_eq!(rows, unchanged);
}

#[test]
fn exact_gold_requirement_has_no_gold_stack() {
    let rows = [
        stack(121, 3033, 1000),
        stack(122, 3036, 1000),
        stack(1, 1, 1000000),
    ];
    assert_eq!(collection_remaining(649, bag(0, &rows), SCOPE), Ok(1));
    let plan = plan_collection_costs(bag(150000, &rows), authorized(649)).unwrap();
    assert_eq!(plan.gold_after, 0);
    assert_eq!(plan.debits.len(), 2);
    assert!(plan.debits.iter().all(|d| d.slot != 1));
}

#[test]
fn deferred_quest_and_unverified_owner_fail_closed() {
    let medals = [stack(177, 2, 30)];
    assert_eq!(
        collection_remaining(4745, bag(0, &medals), SCOPE),
        Err(CollectionQuestError::DeferredOwner)
    );
    assert_eq!(
        plan_collection_costs(bag(0, &medals), authorized(4745)),
        Err(CollectionQuestError::DeferredOwner)
    );
    assert_eq!(
        collection_remaining(
            5654,
            bag(0, &[]),
            CollectionProjectionScope {
                collection_owner_verified: false,
                ..SCOPE
            },
        ),
        Err(CollectionQuestError::DeferredOwner)
    );
    assert_eq!(
        plan_collection_costs(
            bag(0, &[]),
            VerifiedCollectionHandIn {
                collection_cost_owner_verified: false,
                ..authorized(5654)
            },
        ),
        Err(CollectionQuestError::DeferredOwner)
    );
}

#[test]
fn wedding_projection_requires_original_prerequisite_and_debit_is_deferred() {
    let doll = [stack(177, 10002610, 1)];
    assert_eq!(
        collection_remaining(
            20738,
            bag(0, &doll),
            CollectionProjectionScope {
                prerequisites_met: false,
                ..SCOPE
            },
        ),
        Ok(1)
    );
    assert_eq!(collection_remaining(20738, bag(0, &doll), SCOPE), Ok(0));
    assert_eq!(
        plan_collection_costs(bag(0, &doll), authorized(20738)),
        Err(CollectionQuestError::DeferredOwner)
    );
}

#[test]
fn exact_character_account_revision_and_eligibility_required_before_cost_plan() {
    let rows = [stack(177, 4365, 1), stack(178, 4366, 4)];
    for auth in [
        VerifiedCollectionHandIn {
            account: AccountId::new(4).unwrap(),
            ..authorized(5654)
        },
        VerifiedCollectionHandIn {
            character: CharacterId::new(5).unwrap(),
            ..authorized(5654)
        },
        VerifiedCollectionHandIn {
            revision: 6,
            ..authorized(5654)
        },
    ] {
        assert_eq!(
            plan_collection_costs(bag(0, &rows), auth),
            Err(CollectionQuestError::SnapshotMismatch)
        );
    }
    for auth in [
        VerifiedCollectionHandIn {
            accepted: false,
            ..authorized(5654)
        },
        VerifiedCollectionHandIn {
            completed: true,
            ..authorized(5654)
        },
        VerifiedCollectionHandIn {
            character_eligible: false,
            ..authorized(5654)
        },
        VerifiedCollectionHandIn {
            step_eligible: false,
            ..authorized(5654)
        },
        VerifiedCollectionHandIn {
            prerequisites_met: false,
            ..authorized(5654)
        },
    ] {
        assert_eq!(
            plan_collection_costs(bag(0, &rows), auth),
            Err(CollectionQuestError::Ineligible)
        );
    }
}

#[test]
fn invalid_wallet_and_bag_rows_are_rejected() {
    for rows in [
        vec![stack(177, 4365, 1), stack(177, 4366, 4)],
        vec![stack(177, 4365, 0)],
        vec![stack(2, 4365, 1)],
        vec![stack(1, 4365, 1)],
        vec![stack(177, 4365, i64::MAX as u64 + 1)],
    ] {
        assert_eq!(
            collection_remaining(5654, bag(0, &rows), SCOPE),
            Err(CollectionQuestError::InvalidBag)
        );
    }
    assert_eq!(
        collection_remaining(5654, bag(i32::MAX as u32 + 1, &[]), SCOPE),
        Err(CollectionQuestError::InvalidBag)
    );
    let rows = [stack(177, 4365, i64::MAX as u64), stack(178, 4365, 1)];
    assert_eq!(
        collection_remaining(5654, bag(0, &rows), SCOPE),
        Err(CollectionQuestError::QuantityOverflow)
    );
}

#[test]
fn unknown_quest_is_not_an_automatic_success() {
    assert_eq!(definition(65500), None);
    assert_eq!(
        collection_remaining(65500, bag(0, &[]), SCOPE),
        Err(CollectionQuestError::UnknownQuest)
    );
    assert_eq!(
        plan_collection_costs(bag(0, &[]), authorized(65500)),
        Err(CollectionQuestError::UnknownQuest)
    );
}
