use dof100_wire::{
    FixedMaterialProjectionScope, InventoryNotification, InventoryRow153, MainBag13,
    NATIVE_FIXED_MATERIAL_WIRE_SLOTS, PreparedFixedMaterialBagRows, WireError,
};

fn scope() -> FixedMaterialProjectionScope {
    FixedMaterialProjectionScope {
        owner_id: 41,
        role_id: 19,
        account_revision: 7,
        role_revision: 23,
    }
}

fn row(slot: u16, template: u32, quantity: u32) -> InventoryRow153 {
    InventoryRow153 {
        slot,
        template,
        quantity,
        attributes: [0; 143],
    }
}

fn pool(counts: [u32; 12]) -> [InventoryRow153; 12] {
    // Independently specified original CharStore.FixedCubeSlot layout.
    let identities = [
        (363, 3033),
        (364, 3034),
        (365, 3035),
        (366, 3036),
        (367, 3037),
        (368, 3262),
        (369, 10100115),
        (370, 10100116),
        (371, 10099773),
        (372, 10099774),
        (373, 10099775),
        (374, 10158124),
    ];
    assert_eq!(NATIVE_FIXED_MATERIAL_WIRE_SLOTS, identities);
    std::array::from_fn(|i| row(identities[i].0, identities[i].1, counts[i]))
}

fn non_pool() -> MainBag13 {
    let mut other = row(121, 2680313, 5);
    other.attributes[2] = 7;
    MainBag13::new(12, vec![row(0, 0, 123), row(1, 1, 8), other]).unwrap()
}

#[test]
fn full_known_pool_projects_existing_n13_and_keeps_non_pool_rows() {
    let counts = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    let all = pool(counts);
    let prepared = PreparedFixedMaterialBagRows::new(scope(), all.clone()).unwrap();
    let original = non_pool();
    let notification = prepared.project_main_bag(scope(), &original).unwrap();
    let InventoryNotification::MainBag(bag) = &notification else {
        panic!("expected MainBag13");
    };
    assert_eq!(bag.extra_slots(), 12);
    assert_eq!(&bag.rows()[..3], original.rows());
    assert_eq!(&bag.rows()[3..], &all);
    let raw = notification.encode().unwrap();
    assert_eq!(notification.key().opcode, 13);
    assert_eq!(raw.len(), 5 + 153 * 15);
    assert_eq!(&raw[..5], &[0, 12, 0, 15, 0]);
    // Native slot363, item3033, count1; all remaining observed plain bytes zero.
    let at = 5 + 3 * 153;
    assert_eq!(&raw[at..at + 10], &[0x6b, 1, 0xd9, 0x0b, 0, 0, 1, 0, 0, 0]);
    assert_eq!(&raw[at + 10..at + 153], &[0; 143]);
    assert_eq!(
        InventoryNotification::decode(notification.key(), &raw).unwrap(),
        notification
    );
    let zeros = PreparedFixedMaterialBagRows::new(scope(), pool([0; 12])).unwrap();
    assert_eq!(
        zeros.project_main_bag(scope(), &original).unwrap(),
        InventoryNotification::MainBag(original)
    );
}

#[test]
fn exact_count_changes_only_and_known_zero_clears_existing_n14() {
    let mut a = [0; 12];
    a[0] = 10;
    a[5] = 13;
    a[11] = 20;
    let before = PreparedFixedMaterialBagRows::new(scope(), pool(a)).unwrap();
    let later = FixedMaterialProjectionScope {
        account_revision: 8,
        ..scope()
    };
    a[0] = 0;
    a[5] = 17;
    let after = PreparedFixedMaterialBagRows::new(later, pool(a)).unwrap();
    let deltas = after.changed_deltas(&before).unwrap();
    assert_eq!(
        deltas,
        [
            InventoryNotification::BagDelta(InventoryRow153::cleared(363)),
            InventoryNotification::BagDelta(row(368, 3262, 17)),
        ]
    );
    let raw = deltas[0].encode().unwrap();
    assert_eq!(
        &raw[..13],
        &[0, 1, 0, 0x6b, 1, 255, 255, 255, 255, 0, 0, 0, 0]
    );
    assert_eq!(&raw[13..], &[0; 143]);
    assert_eq!(deltas[0].key().opcode, 14);
    let raw = deltas[1].encode().unwrap();
    assert_eq!(
        &raw[..13],
        &[0, 1, 0, 0x70, 1, 0xbe, 0x0c, 0, 0, 17, 0, 0, 0]
    );
    let unchanged = PreparedFixedMaterialBagRows::new(
        FixedMaterialProjectionScope {
            account_revision: 9,
            ..later
        },
        pool(a),
    )
    .unwrap();
    assert!(unchanged.changed_deltas(&after).unwrap().is_empty());
}

#[test]
fn wrong_scope_or_ambiguous_fixed_data_not_merged_or_projected() {
    let f = scope();
    let before = PreparedFixedMaterialBagRows::new(f, pool([0; 12])).unwrap();
    for bad in [
        FixedMaterialProjectionScope { owner_id: 0, ..f },
        FixedMaterialProjectionScope { role_id: 0, ..f },
    ] {
        assert_eq!(
            PreparedFixedMaterialBagRows::new(bad, pool([0; 12])),
            Err(WireError::InvalidBodyValue)
        );
    }
    let mut wrong = pool([0; 12]);
    wrong[0].template = 3034;
    assert_eq!(
        PreparedFixedMaterialBagRows::new(f, wrong),
        Err(WireError::InvalidBodyValue)
    );
    let mut wrong = pool([0; 12]);
    wrong[1].attributes[0] = 1;
    assert_eq!(
        PreparedFixedMaterialBagRows::new(f, wrong),
        Err(WireError::InvalidBodyValue)
    );
    let mut wrong = pool([0; 12]);
    wrong.swap(0, 1);
    assert_eq!(
        PreparedFixedMaterialBagRows::new(f, wrong),
        Err(WireError::InvalidBodyValue)
    );
    for other in [
        row(121, 3262, 5),
        row(122, 3033, 3),
        row(373, 2680313, 2),
        row(363, 3033, 1),
    ] {
        let non_pool = MainBag13::new(0, vec![row(0, 0, 0), row(1, 1, 0), other]).unwrap();
        assert_eq!(
            before.project_main_bag(f, &non_pool),
            Err(WireError::InvalidBodyValue)
        );
    }
    let later = FixedMaterialProjectionScope {
        account_revision: 8,
        ..f
    };
    assert_eq!(
        before.project_main_bag(later, &non_pool()),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        FixedMaterialProjectionScope {
            owner_id: 42,
            ..later
        },
        FixedMaterialProjectionScope {
            role_id: 20,
            ..later
        },
        FixedMaterialProjectionScope {
            account_revision: 7,
            ..later
        },
        FixedMaterialProjectionScope {
            account_revision: 6,
            ..later
        },
        FixedMaterialProjectionScope {
            role_revision: 22,
            ..later
        },
    ] {
        let observed = PreparedFixedMaterialBagRows::new(bad, pool([1; 12])).unwrap();
        assert_eq!(
            observed.changed_deltas(&before),
            Err(WireError::InvalidBodyValue)
        );
    }
}
