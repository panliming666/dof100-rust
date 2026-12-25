use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, FatigueDay,
    FatigueState, Inventory, InventoryRules, ItemId, NativeBagError, NativeBagState,
    NativeMoveRequest, NativeStack, NativeWearState, ROGER_MATERIAL_IDS,
    ROGER_MATERIAL_STACK_LIMIT, ROGER_RECIPE_IDS, RogerProductionError as E, RogerRecipe,
    SeriaOffer, TITLE_ITEM, plan_roger_production, roger_material_stack_limit,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn stack(slot: u16, n: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity,
    }
}
fn rules() -> InventoryRules {
    InventoryRules::new(
        128,
        ROGER_MATERIAL_IDS
            .into_iter()
            .map(|n| (item(n), ROGER_MATERIAL_STACK_LIMIT))
            .chain(
                SeriaOffer::ITEMS
                    .into_iter()
                    .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit)),
            )
            .chain([(item(3037), i32::MAX as u64)]),
    )
    .unwrap()
}
fn fixture(
    gold: u64,
    extra: u16,
    stacks: Vec<NativeStack>,
    locks: Vec<u16>,
    instances: Vec<EquipmentInstance>,
    rules: &InventoryRules,
) -> Character {
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for s in &stacks {
        *counts.entry(s.item).or_default() += s.quantity;
    }
    let mut row = Character::restore_with_inventory(
        CharacterId::new(1).unwrap(),
        AccountId::new(1).unwrap(),
        "合成生产".into(),
        100,
        gold,
        Inventory::from_counts(rules, counts).unwrap(),
    )
    .unwrap();
    row.initialize_native_bag(
        NativeBagState::restore(extra, stacks, locks, instances, nz(100)).unwrap(),
    )
    .unwrap();
    row.initialize_native_wear(NativeWearState::empty())
        .unwrap();
    row
}
fn count(row: &Character, id: u32) -> u64 {
    row.inventory().quantity(item(id))
}
fn slot(row: &Character, n: u16) -> ExpectedNativeSlot {
    ExpectedNativeSlot {
        slot: n,
        identity: row.native_bag().unwrap().slot_identity(n),
    }
}

// 独立逐配方预期值，不使用生产目录的分组计算结果作为自身期望。
const EXPECTED: [(u32, u32, u16, u32, u32); 31] = [
    (5057, 3030, 1, 50, 3134),
    (5058, 3030, 1, 200, 3135),
    (5059, 3030, 1, 1000, 3136),
    (5060, 3030, 1, 1400, 3137),
    (5061, 3028, 1, 50, 3138),
    (5062, 3028, 1, 200, 3139),
    (5063, 3028, 1, 1000, 3140),
    (5064, 3028, 1, 1400, 3141),
    (5065, 3142, 1, 50, 3143),
    (5066, 3142, 1, 200, 3144),
    (5067, 3142, 1, 1000, 3145),
    (5068, 3142, 1, 1400, 3146),
    (5069, 3027, 1, 50, 3147),
    (5070, 3027, 1, 200, 3148),
    (5071, 3027, 1, 1000, 3149),
    (5072, 3027, 1, 1400, 3150),
    (5073, 3151, 1, 50, 3152),
    (5074, 3151, 1, 200, 3153),
    (5075, 3151, 1, 1000, 3154),
    (5076, 3151, 1, 1400, 3155),
    (5077, 3156, 1, 50, 3157),
    (5078, 3156, 1, 200, 3158),
    (5079, 3156, 1, 1000, 3159),
    (5080, 3156, 1, 1400, 3160),
    (5081, 3021, 1, 1000, 3168),
    (5082, 3022, 1, 1000, 3169),
    (5083, 3023, 1, 1000, 3172),
    (5084, 3020, 1, 1000, 3173),
    (5085, 3019, 1, 1000, 3174),
    (5101, 3228, 10, 1500, 3241),
    (5102, 3241, 10, 2500, 3240),
];
#[test]
fn all_31_exact_original_recipes_and_43_material_metadata() {
    assert_eq!(ROGER_RECIPE_IDS, EXPECTED.map(|(id, _, _, _, _)| id));
    let mut ids = BTreeSet::new();
    for (id, ingredient, required, gold, output) in EXPECTED {
        assert_eq!(
            RogerRecipe::lookup(id),
            Some(RogerRecipe {
                id,
                ingredient,
                required,
                gold,
                output
            })
        );
        ids.insert(ingredient);
        ids.insert(output);
    }
    assert_eq!(ids.into_iter().collect::<Vec<_>>(), ROGER_MATERIAL_IDS);
    for id in [0, 5056, 5086, 5100, 5103, u32::MAX] {
        assert_eq!(RogerRecipe::lookup(id), None);
    }
    for id in ROGER_MATERIAL_IDS {
        assert_eq!(roger_material_stack_limit(id), Some(i32::MAX as u64));
        assert!(
            NativeBagState::restore(
                0,
                vec![stack(121, id, ROGER_MATERIAL_STACK_LIMIT)],
                [],
                [],
                nz(1)
            )
            .is_ok()
        );
        assert_eq!(
            NativeBagState::restore(
                0,
                vec![stack(121, id, ROGER_MATERIAL_STACK_LIMIT + 1)],
                [],
                [],
                nz(1)
            ),
            Err(NativeBagError::InvalidQuantity)
        );
        for invalid in [3, 9, 65, 120, 153, 177] {
            assert_eq!(
                NativeBagState::restore(0, vec![stack(invalid, id, 1)], [], [], nz(1)),
                Err(NativeBagError::InvalidSlot)
            );
        }
        assert_eq!(
            NativeBagState::restore(
                0,
                vec![stack(121, id, 1)],
                [],
                [EquipmentInstance {
                    slot: 121,
                    id: nz(1)
                }],
                nz(2)
            ),
            Err(NativeBagError::InvalidInstance)
        );
    }
    for id in [3037, 3161, 3167, 3170, 3175, 3227, 3242] {
        assert_eq!(roger_material_stack_limit(id), None);
    }
    assert_eq!(
        NativeBagState::restore(0, vec![stack(121, 3161, 1)], [], [], nz(1)),
        Err(NativeBagError::UnsupportedItem)
    );
}
#[test]
fn all_recipes_single_and_batch_are_exact_pure_plans() {
    let r = rules();
    for (id, input, required, price, output) in EXPECTED {
        for qty in [1u16, 3] {
            let need = u64::from(required) * u64::from(qty);
            let charge = u32::from(qty) * price;
            let before = fixture(
                u64::from(charge) + 17,
                0,
                vec![stack(121, input, need + 2)],
                vec![],
                vec![],
                &r,
            );
            let original = before.clone();
            let plan = plan_roger_production(&before, &r, id, qty).unwrap();
            let after = plan.replacement();
            assert_eq!(before, original);
            assert_eq!(plan.gold_cost, charge);
            assert_eq!(plan.quantity, qty);
            assert_eq!(
                plan.debits,
                vec![dof100_domain::RogerProductionDebit {
                    slot: 121,
                    item: item(input),
                    quantity: need
                }]
            );
            assert_eq!(plan.gained, stack(122, output, u64::from(qty)));
            assert_eq!(plan.resulting_stack, plan.gained);
            assert_eq!(after.gold(), 17);
            assert_eq!(count(after, input), 2);
            assert_eq!(count(after, output), u64::from(qty));
            assert_eq!(after.owner(), before.owner());
            assert_eq!(after.id(), before.id());
            assert_eq!(after.native_wear(), before.native_wear());
            after
                .native_bag()
                .unwrap()
                .verify_inventory(after.inventory())
                .unwrap();
        }
    }
}
#[test]
fn split_debits_use_slot_order_merge_whole_batch_and_preserve_locks_instances_other_state() {
    let r = rules();
    let mut before = fixture(
        500,
        0,
        vec![
            stack(124, 3134, 50),
            stack(122, 3030, 4),
            stack(123, 3134, 7),
            stack(121, 3030, 2),
            stack(9, TITLE_ITEM, 1),
            stack(dof100_domain::COLORLESS_SLOT, 3037, 3),
            stack(125, 2680313, 2),
        ],
        vec![124, 126],
        vec![EquipmentInstance { slot: 9, id: nz(1) }],
        &r,
    );
    before
        .initialize_fatigue(
            FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
        )
        .unwrap();
    let original = before.clone();
    let plan = plan_roger_production(&before, &r, 5057, 5).unwrap();
    let after = plan.replacement();
    assert_eq!(before, original);
    assert_eq!(plan.gold_cost, 250);
    assert_eq!(
        plan.debits
            .iter()
            .map(|d| (d.slot, d.quantity))
            .collect::<Vec<_>>(),
        vec![(121, 2), (122, 3)]
    );
    assert_eq!(plan.gained, stack(123, 3134, 5));
    assert_eq!(plan.resulting_stack, stack(123, 3134, 12));
    assert_eq!(count(after, 3030), 1);
    assert_eq!(count(after, 3134), 62);
    assert_eq!(after.gold(), 250);
    assert_eq!(slot(after, 124), slot(&before, 124));
    assert_eq!(slot(after, 9), slot(&before, 9));
    assert_eq!(
        slot(after, dof100_domain::COLORLESS_SLOT),
        slot(&before, dof100_domain::COLORLESS_SLOT)
    );
    assert_eq!(slot(after, 125), slot(&before, 125));
    assert_eq!(after.fatigue(), before.fatigue());
    assert_eq!(after.quests(), before.quests());
    assert_eq!(after.native_wear(), before.native_wear());
    let b = after.native_bag().unwrap();
    let a = before.native_bag().unwrap();
    assert_eq!(
        b.locked_slots().collect::<Vec<_>>(),
        a.locked_slots().collect::<Vec<_>>()
    );
    assert_eq!(
        b.equipment_instances().collect::<Vec<_>>(),
        a.equipment_instances().collect::<Vec<_>>()
    );
    assert_eq!(b.next_instance(), a.next_instance());
    assert!(b.stacks().windows(2).all(|w| w[0].slot < w[1].slot));
}
#[test]
fn original_first_existing_whole_stack_and_overflow_do_not_split_reward() {
    let r = rules();
    let before = fixture(
        500,
        0,
        vec![
            stack(121, 3030, 4),
            stack(124, 3134, 7),
            stack(123, 3134, 10),
        ],
        vec![],
        vec![],
        &r,
    );
    let p = plan_roger_production(&before, &r, 5057, 3).unwrap();
    // GetInventory的原保存顺序；成功后实际保存按槽排序。
    assert_eq!(p.gained, stack(124, 3134, 3));
    assert_eq!(p.resulting_stack, stack(124, 3134, 10));
    let before = fixture(
        500,
        0,
        vec![
            stack(121, 3030, 4),
            stack(122, 3134, ROGER_MATERIAL_STACK_LIMIT - 1),
            stack(123, 3134, ROGER_MATERIAL_STACK_LIMIT - 1),
        ],
        vec![],
        vec![],
        &r,
    );
    let p = plan_roger_production(&before, &r, 5057, 3).unwrap();
    assert_eq!(p.gained, stack(124, 3134, 3));
    assert_eq!(slot(p.replacement(), 122), slot(&before, 122));
    assert_eq!(slot(p.replacement(), 123), slot(&before, 123));
}
#[test]
fn full_material_bag_rejects_or_reuses_consumed_slot_without_partial_changes() {
    let r = rules();
    let all = |input| {
        (121..=152)
            .map(|s| {
                if s == 121 {
                    stack(s, 3030, input)
                } else {
                    stack(s, 3028, 1)
                }
            })
            .collect::<Vec<_>>()
    };
    let full = fixture(500, 0, all(100), vec![], vec![], &r);
    let saved = full.clone();
    assert_eq!(
        plan_roger_production(&full, &r, 5057, 1),
        Err(E::MaterialBagFull)
    );
    assert_eq!(full, saved);
    let freed = fixture(50, 0, all(1), vec![], vec![], &r);
    let p = plan_roger_production(&freed, &r, 5057, 1).unwrap();
    assert_eq!(p.gained, stack(121, 3134, 1));
    assert_eq!(p.replacement().gold(), 0);
    assert_eq!(count(p.replacement(), 3030), 0);
    // 扩展8格存在，首个已解锁且未锁的新格才能被用。
    let expanded = fixture(500, 8, all(100), vec![153], vec![], &r);
    let p = plan_roger_production(&expanded, &r, 5057, 1).unwrap();
    assert_eq!(p.gained, stack(154, 3134, 1));
    let locked = fixture(
        500,
        0,
        vec![stack(121, 3030, 2), stack(122, 3134, 9)],
        vec![122],
        vec![],
        &r,
    );
    let p = plan_roger_production(&locked, &r, 5057, 1).unwrap();
    assert_eq!(p.gained, stack(123, 3134, 1));
    assert_eq!(slot(p.replacement(), 122), slot(&locked, 122));
}
#[test]
fn insufficient_gold_or_unlocked_material_wrong_rules_and_unknown_state_never_mutate() {
    let r = rules();
    for (before, recipe, qty, error) in [
        (
            fixture(49, 0, vec![stack(121, 3030, 1)], vec![], vec![], &r),
            5057,
            1,
            E::InsufficientGold,
        ),
        (
            fixture(100, 0, vec![stack(121, 3030, 1)], vec![], vec![], &r),
            5057,
            2,
            E::InsufficientUnlockedMaterials,
        ),
        (
            fixture(
                500,
                0,
                vec![stack(121, 3030, 10), stack(122, 3030, 2)],
                vec![121],
                vec![],
                &r,
            ),
            5057,
            5,
            E::InsufficientUnlockedMaterials,
        ),
        (
            fixture(100, 0, vec![stack(121, 3030, 1)], vec![], vec![], &r),
            5056,
            1,
            E::UnknownRecipe,
        ),
        (
            fixture(100, 0, vec![stack(121, 3030, 1)], vec![], vec![], &r),
            5057,
            0,
            E::InvalidQuantity,
        ),
        (
            fixture(
                i32::MAX as u64 + 1,
                0,
                vec![stack(121, 3030, 1)],
                vec![],
                vec![],
                &r,
            ),
            5057,
            1,
            E::GoldOutOfBounds,
        ),
    ] {
        let original = before.clone();
        assert_eq!(plan_roger_production(&before, &r, recipe, qty), Err(error));
        assert_eq!(before, original);
    }
    let before = fixture(500, 0, vec![stack(121, 3030, 1)], vec![], vec![], &r);
    let wrong = InventoryRules::new(
        128,
        [(item(3030), 1000), (item(3134), ROGER_MATERIAL_STACK_LIMIT)],
    )
    .unwrap();
    assert_eq!(
        plan_roger_production(&before, &wrong, 5057, 1),
        Err(E::RuleMismatch)
    );
    let legacy = Character::restore_with_inventory(
        CharacterId::new(1).unwrap(),
        AccountId::new(1).unwrap(),
        "合成旧档".into(),
        100,
        500,
        Inventory::from_counts(&r, [(item(3030), 1)]).unwrap(),
    )
    .unwrap();
    assert_eq!(
        plan_roger_production(&legacy, &r, 5057, 1),
        Err(E::Bag(NativeBagError::MissingState))
    );
}
#[test]
fn full_u16_maximum_and_ten_input_recipe_are_exact_without_narrowing() {
    let r = rules();
    let qty = u16::MAX;
    for (recipe, input, output, need, charge) in [
        (5057, 3030, 3134, u64::from(qty), 50 * u32::from(qty)),
        (5101, 3228, 3241, 10 * u64::from(qty), 1500 * u32::from(qty)),
        (5102, 3241, 3240, 10 * u64::from(qty), 2500 * u32::from(qty)),
    ] {
        let before = fixture(
            u64::from(charge),
            0,
            vec![stack(121, input, need)],
            vec![],
            vec![],
            &r,
        );
        let p = plan_roger_production(&before, &r, recipe, qty).unwrap();
        assert_eq!(p.gold_cost, charge);
        assert_eq!(p.debits[0].quantity, need);
        assert_eq!(p.gained, stack(121, output, u64::from(qty)));
        assert_eq!(p.replacement().gold(), 0);
        assert_eq!(count(p.replacement(), input), 0);
        assert_eq!(count(p.replacement(), output), u64::from(qty));
    }
}
#[test]
fn shared_native_material_rules_apply_to_existing_move_without_changing_seria_or_crystals() {
    let r = rules();
    let before = fixture(
        100,
        0,
        vec![
            stack(121, 3030, 5),
            stack(122, 3030, 2),
            stack(123, 2680313, 1),
            stack(dof100_domain::COLORLESS_SLOT, 3037, 2),
        ],
        vec![],
        vec![],
        &r,
    );
    let mut row = before.clone();
    let request = NativeMoveRequest {
        source: slot(&row, 121),
        destination: slot(&row, 122),
        quantity: 3,
    };
    row.move_native_bag(request).unwrap();
    assert_eq!(slot(&row, 121).identity.unwrap().quantity, 2);
    assert_eq!(slot(&row, 122).identity.unwrap().quantity, 5);
    let original = row.clone();
    let invalid = NativeMoveRequest {
        source: slot(&row, 122),
        destination: slot(&row, 65),
        quantity: 0,
    };
    assert_eq!(
        row.move_native_bag(invalid),
        Err(NativeBagError::InvalidSlot)
    );
    assert_eq!(row, original);
    assert_eq!(count(&row, 3030), count(&before, 3030));
    assert_eq!(slot(&row, 123), slot(&before, 123));
    assert_eq!(
        slot(&row, dof100_domain::COLORLESS_SLOT),
        slot(&before, dof100_domain::COLORLESS_SLOT)
    );
    let mut row = fixture(
        100,
        0,
        vec![
            stack(121, 3030, 2),
            stack(122, 3030, ROGER_MATERIAL_STACK_LIMIT),
        ],
        vec![],
        vec![],
        &r,
    );
    let original = row.clone();
    let overflow = NativeMoveRequest {
        source: slot(&row, 121),
        destination: slot(&row, 122),
        quantity: 1,
    };
    assert_eq!(
        row.move_native_bag(overflow),
        Err(NativeBagError::StackLimit)
    );
    assert_eq!(row, original);
}

#[test]
fn original_5101_then_5102_chain_is_two_immutable_pure_plans() {
    let r = rules();
    // Source-known ordinary recipes: 100 raw inputs -> 10 intermediate
    // inputs -> 1 final item. Both operations are uncommitted candidates.
    let original = fixture(
        17_500,
        0,
        vec![stack(122, 3228, 40), stack(121, 3228, 60)],
        vec![],
        vec![],
        &r,
    );
    let snapshot = original.clone();
    let first = plan_roger_production(&original, &r, 5101, 10).unwrap();
    assert_eq!(first.gold_cost, 15_000);
    assert_eq!(
        first
            .debits
            .iter()
            .map(|d| (d.slot, d.quantity))
            .collect::<Vec<_>>(),
        vec![(121, 60), (122, 40)]
    );
    assert_eq!(first.gained, stack(121, 3241, 10));
    assert_eq!(first.resulting_stack, first.gained);
    let intermediate = first.replacement();
    let intermediate_snapshot = intermediate.clone();
    assert_eq!(intermediate.gold(), 2_500);
    assert_eq!(count(intermediate, 3228), 0);
    assert_eq!(count(intermediate, 3241), 10);
    assert_eq!(count(intermediate, 3240), 0);

    let second = plan_roger_production(intermediate, &r, 5102, 1).unwrap();
    assert_eq!(second.gold_cost, 2_500);
    assert_eq!(
        second.debits,
        vec![dof100_domain::RogerProductionDebit {
            slot: 121,
            item: item(3241),
            quantity: 10,
        }]
    );
    assert_eq!(second.gained, stack(121, 3240, 1));
    assert_eq!(second.resulting_stack, second.gained);
    let final_candidate = second.replacement();
    assert_eq!(final_candidate.gold(), 0);
    assert_eq!(count(final_candidate, 3228), 0);
    assert_eq!(count(final_candidate, 3241), 0);
    assert_eq!(count(final_candidate, 3240), 1);
    assert_eq!(final_candidate.owner(), original.owner());
    assert_eq!(final_candidate.id(), original.id());
    assert_eq!(final_candidate.native_wear(), original.native_wear());
    final_candidate
        .native_bag()
        .unwrap()
        .verify_inventory(final_candidate.inventory())
        .unwrap();
    assert_eq!(&original, &snapshot);
    assert_eq!(intermediate, &intermediate_snapshot);
}

#[test]
fn original_5102_failure_does_not_change_prior_5101_candidate_or_original() {
    let r = rules();
    for (gold, first_quantity, second_error) in [
        (17_499, 10, E::InsufficientGold),
        (17_500, 9, E::InsufficientUnlockedMaterials),
    ] {
        let original = fixture(
            gold,
            0,
            vec![stack(121, 3228, 100)],
            vec![],
            vec![],
            &r,
        );
        let snapshot = original.clone();
        let first = plan_roger_production(&original, &r, 5101, first_quantity).unwrap();
        let intermediate = first.replacement();
        let intermediate_snapshot = intermediate.clone();
        assert_eq!(count(intermediate, 3241), u64::from(first_quantity));
        assert_eq!(count(intermediate, 3240), 0);
        assert_eq!(
            plan_roger_production(intermediate, &r, 5102, 1),
            Err(second_error)
        );
        assert_eq!(intermediate, &intermediate_snapshot);
        assert_eq!(original, snapshot);
    }
}
