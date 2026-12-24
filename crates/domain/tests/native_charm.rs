use dof100_domain::native_charm::{
    CharmBagProjection, CharmPlanError as E, CharmRecordEvidence as R, CharmSlot, NATIVE_CHARM_IDS,
    charm_slot_allowed, is_native_charm,
};
use dof100_domain::{
    EquipmentInstance, ExpectedNativeSlot, ItemId, NativeBagError, NativeBagState,
    NativeMoveRequest, NativeSlotIdentity, NativeStack, original_title_metadata,
};
use std::num::NonZeroU64;

fn id(value: u64) -> ItemId {
    ItemId::new(value).unwrap()
}

fn instance(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn charm(item: u64, serial: u64) -> CharmSlot {
    CharmSlot {
        identity: NativeSlotIdentity {
            item: id(item),
            quantity: 1,
            instance: Some(instance(serial)),
        },
        records: R::ConfirmedAbsent,
    }
}

fn request(bag: &CharmBagProjection, from: u16, to: u16, quantity: u32) -> NativeMoveRequest {
    let position = |slot| ExpectedNativeSlot {
        slot,
        identity: bag.charm_at(slot).map(|c| c.identity),
    };
    NativeMoveRequest {
        source: position(from),
        destination: position(to),
        quantity,
    }
}

#[test]
fn exact_frozen_catalog_and_restricted_durable_representation() {
    let expected: [u32; 13] = [
        400360007, 400360011, 400360012, 400360018, 400360019, 400360020, 400360021, 400360022,
        400360023, 400360024, 400360025, 400360026, 400360027,
    ];
    assert_eq!(NATIVE_CHARM_IDS, expected);
    for template in 400360006..=400360028 {
        let item = id(u64::from(template));
        assert_eq!(is_native_charm(item), expected.contains(&template));
        if is_native_charm(item) {
            let pair = charm(u64::from(template), 1);
            assert!(CharmBagProjection::new(0, [(9, pair)], [], [], instance(2)).is_ok());
            // V4 may restore this exact known instance; this is not a C19 or grant permit.
            let native = NativeBagState::restore(
                0,
                vec![NativeStack {
                    slot: 9,
                    item,
                    quantity: 1,
                }],
                [],
                [EquipmentInstance {
                    slot: 9,
                    id: instance(1),
                }],
                instance(2),
            )
            .unwrap();
            assert_eq!(native.slot_identity(9), Some(pair.identity));
            let rules = dof100_domain::InventoryRules::new(8, [(item, 1)]).unwrap();
            let mut role = dof100_domain::Character::restore_with_inventory(
                dof100_domain::CharacterId::new(1).unwrap(),
                dof100_domain::AccountId::new(1).unwrap(),
                "synthetic charm".into(),
                1,
                0,
                dof100_domain::Inventory::from_counts(&rules, [(item, 1)]).unwrap(),
            )
            .unwrap();
            role.initialize_native_bag(native).unwrap();
            let before = role.clone();
            assert_eq!(
                role.move_native_bag(NativeMoveRequest {
                    source: ExpectedNativeSlot {
                        slot: 9,
                        identity: Some(pair.identity),
                    },
                    destination: ExpectedNativeSlot {
                        slot: 10,
                        identity: None,
                    },
                    quantity: 1,
                }),
                Err(NativeBagError::UnsupportedItem),
            );
            assert_eq!(before, role);
            assert!(original_title_metadata(item).is_none());
            assert!(dof100_domain::SeriaOffer::lookup(template).is_err());
        } else {
            assert_eq!(
                NativeBagState::restore(
                    0,
                    vec![NativeStack {
                        slot: 9,
                        item,
                        quantity: 1,
                    }],
                    [],
                    [EquipmentInstance {
                        slot: 9,
                        id: instance(1),
                    }],
                    instance(2),
                ),
                Err(NativeBagError::UnsupportedItem),
            );
        }
    }
    assert!(!is_native_charm(id(100060745)));
    assert!(!is_native_charm(id(u64::MAX)));
}

#[test]
fn six_quick_slots_and_three_actual_equipment_expansions() {
    for extra in [0, 8, 16, 24] {
        for slot in 0..=65 {
            assert_eq!(
                charm_slot_allowed(extra, slot),
                (3..=8).contains(&slot) || (9..=40 + extra).contains(&slot),
            );
        }
        let c = charm(400360007, 1);
        let bag = CharmBagProjection::new(extra, [(3, c)], [], [], instance(2)).unwrap();
        let final_slot = 40 + extra;
        let moved = bag.plan_exchange(request(&bag, 3, final_slot, 1)).unwrap();
        assert_eq!(moved.charm_at(final_slot), Some(c));
        assert_eq!(moved.charm_at(3), None);
        assert_eq!(
            bag.plan_exchange(request(&bag, 3, final_slot + 1, 1)),
            Err(E::InvalidSlot),
        );
        assert_eq!(
            moved
                .plan_exchange(request(&moved, final_slot, 3, 0))
                .unwrap(),
            bag
        );
    }
    assert!(!charm_slot_allowed(1, 9));
    assert_eq!(
        CharmBagProjection::new(1, [], [], [], instance(1)),
        Err(E::InvalidExpansion),
    );
}

#[test]
fn two_equal_templates_exchange_instances_without_merging_or_reallocation() {
    let a = charm(400360007, 1);
    let b = charm(400360007, 2);
    let unrelated = charm(400360011, 3);
    let bag = CharmBagProjection::new(
        0,
        [(3, a), (9, b), (10, unrelated)],
        [11],
        [12],
        instance(4),
    )
    .unwrap();
    let moved = bag.plan_exchange(request(&bag, 3, 9, 1)).unwrap();
    assert_eq!(moved.charm_at(3), Some(b));
    assert_eq!(moved.charm_at(9), Some(a));
    assert_eq!(moved.charm_at(10), Some(unrelated));
    assert_eq!(moved.next_instance(), instance(4));
    assert_eq!(bag.charm_at(3), Some(a));
    assert_eq!(
        moved.plan_exchange(request(&bag, 3, 9, 1)),
        Err(E::IdentityMismatch),
    );
    assert_eq!(
        moved.plan_exchange(request(&moved, 3, 11, 0)),
        Err(E::OccupiedByUnsupportedItem),
    );
    assert_eq!(
        moved.plan_exchange(request(&moved, 3, 12, 0)),
        Err(E::LockedSlot),
    );
    assert_eq!(
        moved.plan_exchange(request(&moved, 3, 9, 2)),
        Err(E::InvalidQuantity),
    );
    assert_eq!(moved.plan_exchange(request(&moved, 3, 9, 0)).unwrap(), bag);
}

#[test]
fn missing_or_duplicate_instance_and_malformed_stack_fail_closed() {
    let c = charm(400360007, 1);
    let mut missing = c;
    missing.identity.instance = None;
    let mut stacked = c;
    stacked.identity.quantity = 2;
    assert_eq!(
        CharmBagProjection::new(0, [(9, missing)], [], [], instance(2)),
        Err(E::InvalidInstance),
    );
    assert_eq!(
        CharmBagProjection::new(0, [(9, stacked)], [], [], instance(2)),
        Err(E::InvalidQuantity),
    );
    assert_eq!(
        CharmBagProjection::new(0, [(9, c), (10, c)], [], [], instance(2)),
        Err(E::InvalidInstance),
    );
    assert_eq!(
        CharmBagProjection::new(0, [(9, c), (9, charm(400360011, 2))], [], [], instance(3)),
        Err(E::DuplicateSlot),
    );
    assert_eq!(
        CharmBagProjection::new(0, [(9, c)], [9], [], instance(2)),
        Err(E::DuplicateSlot),
    );
    assert_eq!(
        CharmBagProjection::new(0, [(9, c)], [], [10, 10], instance(2)),
        Err(E::DuplicateLock),
    );
    assert_eq!(
        CharmBagProjection::new(0, [(9, c)], [], [], instance(1)),
        Err(E::InvalidInstance),
    );
    assert_eq!(
        CharmBagProjection::new(0, [(9, charm(400360008, 1))], [], [], instance(2)),
        Err(E::UnsupportedItem),
    );
}

#[test]
fn unknown_records_on_either_side_stop_planning_and_locks_never_move() {
    let c = charm(400360007, 1);
    for records in [R::Unknown, R::PresentUnsupported] {
        let unknown = CharmSlot {
            records,
            ..charm(400360011, 2)
        };
        let bag = CharmBagProjection::new(0, [(3, c), (9, unknown)], [], [], instance(3)).unwrap();
        assert_eq!(
            bag.plan_exchange(request(&bag, 3, 9, 1)),
            Err(E::RecordScopeRequired),
        );
        assert_eq!(
            bag.plan_exchange(request(&bag, 9, 10, 0)),
            Err(E::RecordScopeRequired),
        );
        assert_eq!(bag.charm_at(9), Some(unknown));
        assert_eq!(bag.charm_at(3), Some(c));
    }
    for locked in [3, 9] {
        let bag = CharmBagProjection::new(0, [(3, c)], [], [locked], instance(2)).unwrap();
        assert_eq!(
            bag.plan_exchange(request(&bag, 3, 9, 0)),
            Err(E::LockedSlot),
        );
        assert_eq!(bag.charm_at(3), Some(c));
        assert_eq!(bag.charm_at(9), None);
    }
}

#[test]
fn occupied_capacity_cannot_be_bypassed_by_reverse_move() {
    let c = charm(400360007, 1);
    let blocked = (3..=40).filter(|slot| *slot != 3);
    let bag = CharmBagProjection::new(0, [(3, c)], blocked, [], instance(2)).unwrap();
    for slot in 4..=40 {
        assert_eq!(
            bag.plan_exchange(request(&bag, 3, slot, 1)),
            Err(E::OccupiedByUnsupportedItem),
        );
        assert_eq!(
            bag.plan_exchange(request(&bag, slot, 3, 0)),
            Err(E::OccupiedByUnsupportedItem),
        );
    }
    assert_eq!(
        bag.plan_exchange(request(&bag, 3, 41, 1)),
        Err(E::InvalidSlot),
    );
    let empty = CharmBagProjection::new(0, [], [], [], instance(1)).unwrap();
    assert_eq!(
        empty.plan_exchange(request(&empty, 3, 9, 0)),
        Err(E::EmptySlots),
    );
    assert_eq!(
        empty.plan_exchange(request(&empty, 3, 3, 0)),
        Err(E::SameSlot),
    );
    assert_eq!(bag.charm_at(3), Some(c));
}
