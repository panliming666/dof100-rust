use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow,
        SharedMaterialScope,
    },
};
use dof100_server::{PreparedSharedMaterialView, SharedMaterialProjectionError};
use dof100_wire::{InventoryNotification, InventoryRow153, MainBag13, MessageKey, WireError};
use std::num::NonZeroU64;

// Unchanged actual C# synthetic oracle bodies, both exact 617B.
const CAPTURE: &str = concat!(
    "0000000400000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000010001000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "00000000000000000000006f01dd0b00000a0000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "00000000000000000000000000007101931d9a00010000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
    "0000000000000000000000000000000000",
);

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}

fn actor(role: u64, generation: u64, revision: u64) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: SharedMaterialScope {
            realm: NativeRealmKey::new(nz(1)),
            owner: AccountId::new(2).unwrap(),
            revision: 7,
        },
        role: CharacterId::new(role).unwrap(),
        role_revision: revision,
        selection_generation: nz(generation),
    }
}

fn pool(a: SharedMaterialActorScope) -> SharedMaterialBalances {
    let counts = [0, 0, 0, 0, 10, 0, 1, 0, 0, 0, 0, 0];
    let rows: [SharedMaterialRow; 12] = std::array::from_fn(|i| SharedMaterialRow {
        item: SharedMaterialKind::ALL[i].item(),
        quantity: counts[i],
    });
    SharedMaterialBalances::restore_complete(a.account, &rows).unwrap()
}

fn row(slot: u16, template: u32, quantity: u32) -> InventoryRow153 {
    InventoryRow153 {
        slot,
        template,
        quantity,
        attributes: [0; 143],
    }
}

#[test]
fn actual_csharp_main_bag_617_exact_on_both_roles() {
    let expected: Vec<u8> = CAPTURE
        .as_bytes()
        .chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect();
    assert_eq!(expected.len(), 617);
    assert_eq!(&expected[..5], &[0, 0, 0, 4, 0]);
    let first = actor(1, 3, 25);
    let sibling = actor(2, 4, 0);
    let balances = pool(first);
    for a in [first, sibling] {
        let view = PreparedSharedMaterialView::new(&balances, a, Some(a), true).unwrap();
        let non_pool = MainBag13::new(0, vec![row(0, 0, 0), row(1, 1, 0)]).unwrap();
        let notification = view.project_main_bag(Some(a), true, &non_pool).unwrap();
        assert_eq!(
            notification.key(),
            MessageKey {
                class: 0,
                opcode: 13
            }
        );
        assert_eq!(notification.encode().unwrap(), expected);
        assert_eq!(
            InventoryNotification::decode(notification.key(), &expected).unwrap(),
            notification
        );
        let InventoryNotification::MainBag(bag) = notification else {
            panic!("expected main bag");
        };
        assert_eq!(
            bag.rows(),
            [
                row(0, 0, 0),
                row(1, 1, 0),
                row(367, 3037, 10),
                row(369, 10100115, 1),
            ]
        );
    }
    assert_eq!(balances, pool(first));
}

#[test]
fn synthetic_siblings_preserve_distinct_ordinary_rows_and_one_pool() {
    let first = actor(1, 3, 25);
    let sibling = actor(2, 4, 0);
    let balances = pool(first);
    let mut a_item = row(9, 400180181, 1);
    a_item.attributes[1] = 32;
    a_item.attributes[142] = 7;
    let mut b_item = row(121, 2680313, 4);
    b_item.attributes[2] = 9;
    let mut b_gold = row(0, 0, 300);
    b_gold.attributes[5] = 7;
    let a_bag = MainBag13::new(0, vec![row(0, 0, 12), row(1, 1, 7), a_item]).unwrap();
    let b_bag = MainBag13::new(8, vec![b_gold, row(1, 1, 99), b_item]).unwrap();
    let mut encoded = Vec::new();
    for (a, non_pool) in [(first, a_bag), (sibling, b_bag)] {
        let view = PreparedSharedMaterialView::new(&balances, a, Some(a), true).unwrap();
        let notification = view.project_main_bag(Some(a), true, &non_pool).unwrap();
        let bytes = notification.encode().unwrap();
        assert_eq!(
            InventoryNotification::decode(notification.key(), &bytes).unwrap(),
            notification
        );
        let InventoryNotification::MainBag(bag) = notification else {
            panic!("expected main bag");
        };
        assert_eq!(bag.extra_slots(), non_pool.extra_slots());
        assert_eq!(&bag.rows()[..3], non_pool.rows());
        assert_eq!(
            &bag.rows()[3..],
            &[row(367, 3037, 10), row(369, 10100115, 1)]
        );
        encoded.push(bytes);
    }
    assert_ne!(encoded[0], encoded[1]);
    assert_eq!(&encoded[0][5 + 3 * 153..], &encoded[1][5 + 3 * 153..]);
}

#[test]
fn rejects_unknown_or_stale_observations_and_legacy_mirror() {
    type E = SharedMaterialProjectionError;
    let a = actor(1, 3, 25);
    let sibling = actor(2, 4, 0);
    let balances = pool(a);
    let bag = MainBag13::new(0, vec![row(0, 0, 0), row(1, 1, 0)]).unwrap();
    assert_eq!(
        PreparedSharedMaterialView::new(&balances, a, Some(a), false),
        Err(E::UnverifiedPlainRows)
    );
    assert_eq!(
        PreparedSharedMaterialView::new(&balances, a, None, true),
        Err(E::WrongCurrentScope)
    );
    let view = PreparedSharedMaterialView::new(&balances, a, Some(a), true).unwrap();
    assert_eq!(
        view.project_main_bag(Some(a), false, &bag),
        Err(E::IncompleteNonPool)
    );
    for current in [
        None,
        Some(sibling),
        Some(actor(1, 3, 26)),
        Some(SharedMaterialActorScope {
            account: SharedMaterialScope {
                revision: 8,
                ..a.account
            },
            ..a
        }),
    ] {
        assert_eq!(
            view.project_main_bag(current, true, &bag),
            Err(E::WrongCurrentScope)
        );
    }
    for mirror in [row(121, 3262, 3), row(367, 3037, 10), row(367, 2680313, 1)] {
        let invalid = MainBag13::new(0, vec![row(0, 0, 0), row(1, 1, 0), mirror]).unwrap();
        assert_eq!(
            view.project_main_bag(Some(a), true, &invalid),
            Err(E::Wire(WireError::InvalidBodyValue))
        );
    }
}
