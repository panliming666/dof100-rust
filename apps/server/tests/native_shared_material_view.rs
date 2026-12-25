use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow,
        SharedMaterialScope,
    },
};
use dof100_server::{PreparedSharedMaterialView, SharedMaterialProjectionError};
use dof100_wire::{
    InventoryNotification, InventoryRow153, MainBag13, NATIVE_FIXED_MATERIAL_WIRE_SLOTS, WireError,
};
use std::num::NonZeroU64;

type E = SharedMaterialProjectionError;
type K = SharedMaterialKind;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn actor() -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: SharedMaterialScope {
            realm: NativeRealmKey::new(nz(1)),
            owner: AccountId::new(2).unwrap(),
            revision: 7,
        },
        role: CharacterId::new(3).unwrap(),
        role_revision: 12,
        selection_generation: nz(13),
    }
}

fn balances(snapshot: SharedMaterialActorScope, counts: [u32; 12]) -> SharedMaterialBalances {
    let complete: [SharedMaterialRow; 12] = std::array::from_fn(|index| SharedMaterialRow {
        item: K::ALL[index].item(),
        quantity: u64::from(counts[index]),
    });
    SharedMaterialBalances::restore_complete(snapshot.account, &complete).unwrap()
}

fn row(slot: u16, template: u32, quantity: u32) -> InventoryRow153 {
    InventoryRow153 {
        slot,
        template,
        quantity,
        attributes: [0; 143],
    }
}

fn non_pool() -> MainBag13 {
    let mut other = row(121, 2680313, 4);
    other.attributes[2] = 7;
    MainBag13::new(8, vec![row(0, 0, 500), row(1, 1, 6), other]).unwrap()
}

#[test]
fn exact_domain_mapping_and_two_role_views_same_account_without_second_balance() {
    assert_eq!(
        K::ALL.map(|kind| (kind.slot(), kind.item())),
        NATIVE_FIXED_MATERIAL_WIRE_SLOTS
    );
    let a = actor();
    let counts = [1, 2, 0, 4, 5, 0, 7, 8, 9, 0, 11, 12];
    let pool = balances(a, counts);
    let other_role = SharedMaterialActorScope {
        role: CharacterId::new(4).unwrap(),
        role_revision: 1,
        selection_generation: nz(14),
        ..a
    };
    for who in [a, other_role] {
        let prepared = PreparedSharedMaterialView::new(&pool, who, Some(who), true).unwrap();
        assert_eq!(prepared.actor(), who);
        let original = non_pool();
        let result = prepared
            .project_main_bag(Some(who), true, &original)
            .unwrap();
        let InventoryNotification::MainBag(projected) = result else {
            panic!("expected existing main bag");
        };
        assert_eq!(projected.extra_slots(), original.extra_slots());
        assert_eq!(&projected.rows()[..3], original.rows());
        let expected: Vec<_> = NATIVE_FIXED_MATERIAL_WIRE_SLOTS
            .into_iter()
            .zip(counts)
            .filter(|(_, count)| *count > 0)
            .map(|((slot, template), count)| row(slot, template, count))
            .collect();
        assert_eq!(&projected.rows()[3..], &expected);
    }
    assert_eq!(pool, balances(a, counts));
}

#[test]
fn actual_mapping_preserves_explicit_zero_delta_and_other_role_switch_needs_full_view() {
    let a = actor();
    let mut initial = [0; 12];
    initial[0] = 7;
    initial[4] = 10;
    let before_value = balances(a, initial);
    let before = PreparedSharedMaterialView::new(&before_value, a, Some(a), true).unwrap();
    let later = SharedMaterialActorScope {
        account: SharedMaterialScope {
            revision: 8,
            ..a.account
        },
        ..a
    };
    initial[0] = 0;
    initial[4] = 11;
    let later_value = balances(later, initial);
    let after = PreparedSharedMaterialView::new(&later_value, later, Some(later), true).unwrap();
    assert_eq!(
        after.changed_deltas(&before, Some(later)).unwrap(),
        [
            InventoryNotification::BagDelta(InventoryRow153::cleared(363)),
            InventoryNotification::BagDelta(row(367, 3037, 11)),
        ]
    );
    let switched = SharedMaterialActorScope {
        selection_generation: nz(14),
        ..later
    };
    let view =
        PreparedSharedMaterialView::new(&later_value, switched, Some(switched), true).unwrap();
    assert_eq!(
        view.changed_deltas(&before, Some(switched)),
        Err(E::WrongCurrentScope)
    );
    assert!(
        view.project_main_bag(Some(switched), true, &non_pool())
            .is_ok()
    );
    assert_eq!(
        after.changed_deltas(&before, Some(a)),
        Err(E::WrongCurrentScope)
    );
    assert_eq!(
        before.changed_deltas(&after, Some(a)),
        Err(E::Wire(WireError::InvalidBodyValue))
    );
    for switched_scope in [
        SharedMaterialActorScope {
            account: SharedMaterialScope {
                realm: NativeRealmKey::new(nz(2)),
                ..later.account
            },
            ..later
        },
        SharedMaterialActorScope {
            account: SharedMaterialScope {
                owner: AccountId::new(9).unwrap(),
                ..later.account
            },
            ..later
        },
        SharedMaterialActorScope {
            role: CharacterId::new(4).unwrap(),
            ..later
        },
    ] {
        let value = balances(switched_scope, initial);
        let view =
            PreparedSharedMaterialView::new(&value, switched_scope, Some(switched_scope), true)
                .unwrap();
        assert_eq!(
            view.changed_deltas(&before, Some(switched_scope)),
            Err(E::WrongCurrentScope)
        );
    }
}

#[test]
fn wrong_realm_owner_generation_or_unknown_metadata_fails_closed() {
    let a = actor();
    let pool = balances(a, [0; 12]);
    assert_eq!(
        PreparedSharedMaterialView::new(&pool, a, None, true),
        Err(E::WrongCurrentScope)
    );
    assert_eq!(
        PreparedSharedMaterialView::new(&pool, a, Some(a), false),
        Err(E::UnverifiedPlainRows)
    );
    for wrong in [
        SharedMaterialActorScope {
            account: SharedMaterialScope {
                realm: NativeRealmKey::new(nz(2)),
                ..a.account
            },
            ..a
        },
        SharedMaterialActorScope {
            account: SharedMaterialScope {
                owner: AccountId::new(99).unwrap(),
                ..a.account
            },
            ..a
        },
        SharedMaterialActorScope {
            account: SharedMaterialScope {
                revision: 8,
                ..a.account
            },
            ..a
        },
        SharedMaterialActorScope {
            role: CharacterId::new(4).unwrap(),
            ..a
        },
        SharedMaterialActorScope {
            selection_generation: nz(14),
            ..a
        },
        SharedMaterialActorScope {
            role_revision: 13,
            ..a
        },
    ] {
        assert_eq!(
            PreparedSharedMaterialView::new(&pool, a, Some(wrong), true),
            Err(E::WrongCurrentScope)
        );
    }
    let newer = SharedMaterialActorScope {
        account: SharedMaterialScope {
            revision: 8,
            ..a.account
        },
        ..a
    };
    assert_eq!(
        PreparedSharedMaterialView::new(&pool, newer, Some(newer), true),
        Err(E::WrongCurrentScope)
    );
    let view = PreparedSharedMaterialView::new(&pool, a, Some(a), true).unwrap();
    assert_eq!(
        view.project_main_bag(Some(a), false, &non_pool()),
        Err(E::IncompleteNonPool)
    );
    assert_eq!(
        view.project_main_bag(None, true, &non_pool()),
        Err(E::WrongCurrentScope)
    );
    let stale_mirror =
        MainBag13::new(0, vec![row(0, 0, 0), row(1, 1, 0), row(121, 3262, 5)]).unwrap();
    assert_eq!(
        view.project_main_bag(Some(a), true, &stale_mirror),
        Err(E::Wire(WireError::InvalidBodyValue))
    );
}
