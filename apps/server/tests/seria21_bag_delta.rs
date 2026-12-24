use dof100_domain::{
    AccountId, COLORLESS_SLOT, Character, CharacterId, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeStack, SeriaOffer, SeriaRoom, TITLE_ITEM,
};
use dof100_server::{
    CommittedSeria21, ErrorCode, Seria21BagDeltaError as E, Seria21Context, Seria21DeltaAttributes,
    Seria21Phase, Seria21Service, TrustedSeria21BagDeltaProjection,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, VersionedCharacter,
};
use dof100_wire::{InventoryNotification, InventoryRow153, Seria21Reply, Seria21Request};
use std::{collections::BTreeMap, num::NonZeroU64};

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn stack(slot: u16, template: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(template),
        quantity,
    }
}
fn rules() -> InventoryRules {
    InventoryRules::new(
        128,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit))
            .chain([(item(3037), i32::MAX as u64)]),
    )
    .unwrap()
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn role(gold: u64, rows: Vec<NativeStack>, locks: Vec<u16>) -> Character {
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for row in &rows {
        *counts.entry(row.item).or_default() += row.quantity;
    }
    let mut role = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成变更".into(),
        1,
        gold,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    role.initialize_native_bag(
        NativeBagState::restore(0, rows, locks, [], NonZeroU64::MIN).unwrap(),
    )
    .unwrap();
    role
}
fn context(row: &VersionedCharacter) -> Seria21Context {
    Seria21Context {
        selected: Some(version(row)),
        current_player: true,
        phase: Seria21Phase::Town,
        room: SeriaRoom {
            npc: 2,
            shop: 15,
            town: 38,
            area: 1,
            special_run: 0,
            special_party: 0,
            raid_channel: false,
        },
    }
}
fn buy(
    gold: u64,
    rows: Vec<NativeStack>,
    sku: u32,
    quantity: u32,
) -> (VersionedCharacter, CommittedSeria21) {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(role(gold, rows, vec![])).unwrap();
    let committed = Seria21Service::new(&store, &rules())
        .buy_trusted(
            owner(1),
            context(&initial),
            Seria21Request {
                item: sku,
                quantity,
            },
        )
        .unwrap();
    assert_eq!(store.load(owner(1), id(1)).unwrap(), *committed.character());
    assert_eq!(committed.before_version(), version(&initial));
    (initial, committed)
}
fn projection(r: &CommittedSeria21) -> TrustedSeria21BagDeltaProjection {
    TrustedSeria21BagDeltaProjection {
        before: r.before_version(),
        after: version(r.character()),
        complete_changes_verified: true,
        cera: 321,
        // Explicit synthetic trusted evidence; no default actual item attributes.
        rows: r
            .bag_changes()
            .iter()
            .rev()
            .map(|change| Seria21DeltaAttributes {
                position: change.after,
                opaque: if change.after.identity.is_some() {
                    [0xa5; 143]
                } else {
                    [0; 143]
                },
            })
            .collect(),
    }
}
fn as_row(update: &InventoryNotification) -> &InventoryRow153 {
    let InventoryNotification::BagDelta(row) = update else {
        panic!("expected main bag delta");
    };
    row
}

#[test]
fn gold_purchase_changed_rows_and_reward_same_actual_total_title_has_instance() {
    let (before, receipt) = buy(300, vec![stack(65, 1106, 7), stack(66, 1107, 1)], 1106, 2);
    let changes = receipt.bag_changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].before.identity,
        before.state.native_bag().unwrap().slot_identity(65)
    );
    assert_eq!(changes[0].after.identity.unwrap().quantity, 9);
    let p = projection(&receipt);
    let parts = receipt.plan_reply_bag_deltas_and_gold(Some(&p)).unwrap();
    assert_eq!(parts.bag_deltas().len(), 1);
    let row = as_row(&parts.bag_deltas()[0]);
    let Seria21Reply::Accepted(accepted) = parts.purchase_and_gold().purchase() else {
        panic!("expected purchase success");
    };
    assert_eq!(row, accepted.reward());
    assert_eq!(row.quantity, 9);
    assert_eq!(row.attributes, [0xa5; 143]);
    assert_eq!(parts.purchase_and_gold().gold().total_gold(), 100);
    let (_, title) = buy(10, vec![], TITLE_ITEM, 1);
    let p = projection(&title);
    assert!(p.rows[0].position.identity.unwrap().instance.is_some());
    let parts = title.plan_reply_bag_deltas_and_gold(Some(&p)).unwrap();
    assert_eq!(as_row(&parts.bag_deltas()[0]).template, TITLE_ITEM);
    let mut wrong = p.clone();
    wrong.rows[0].position.identity.as_mut().unwrap().instance = None;
    assert_eq!(
        title.plan_reply_bag_deltas_and_gold(Some(&wrong)),
        Err(E::IdentityMismatch)
    );
}

#[test]
fn crystal_exchange_ascends_slots_uses_absolute_remaining_and_exact_clear() {
    for colorless in [10, 11] {
        let (_, receipt) = buy(
            500,
            vec![stack(COLORLESS_SLOT, 3037, colorless), stack(363, 3033, 4)],
            3033,
            2,
        );
        let p = projection(&receipt); // deliberately reverse-order supplied evidence.
        let parts = receipt.plan_reply_bag_deltas_and_gold(Some(&p)).unwrap();
        assert_eq!(parts.bag_deltas().len(), 2);
        let gain = as_row(&parts.bag_deltas()[0]);
        let debit = as_row(&parts.bag_deltas()[1]);
        assert_eq!((gain.slot, gain.template, gain.quantity), (363, 3033, 6));
        assert_eq!(debit.slot, COLORLESS_SLOT);
        if colorless == 10 {
            assert_eq!(*debit, InventoryRow153::cleared(COLORLESS_SLOT));
        } else {
            assert_eq!((debit.template, debit.quantity), (3037, 1));
            assert_eq!(debit.attributes, [0xa5; 143]);
        }
        for delta in parts.bag_deltas() {
            let raw = delta.encode().unwrap();
            assert_eq!(raw.len(), 156);
            assert_eq!(
                InventoryNotification::decode(delta.key(), &raw).unwrap(),
                *delta
            );
        }
        assert_eq!(parts.purchase_and_gold().gold().total_gold(), 500);
    }
}

#[test]
fn incomplete_wrong_duplicate_extra_or_uncertain_attribute_projection_rejected() {
    let (_, receipt) = buy(500, vec![stack(COLORLESS_SLOT, 3037, 10)], 3033, 2);
    let p = projection(&receipt);
    assert_eq!(
        receipt.plan_reply_bag_deltas_and_gold(None),
        Err(E::MissingProjection)
    );
    for stale in [
        TrustedSeria21BagDeltaProjection {
            before: p.after,
            ..p.clone()
        },
        TrustedSeria21BagDeltaProjection {
            after: p.before,
            ..p.clone()
        },
        TrustedSeria21BagDeltaProjection {
            after: CharacterVersion {
                owner: owner(2),
                ..p.after
            },
            ..p.clone()
        },
    ] {
        assert_eq!(
            receipt.plan_reply_bag_deltas_and_gold(Some(&stale)),
            Err(E::VersionMismatch)
        );
    }
    let mut missing = p.clone();
    missing.rows.pop();
    let mut extra = p.clone();
    extra.rows.push(p.rows[0].clone());
    let mut duplicate = p.clone();
    duplicate.rows[1] = duplicate.rows[0].clone();
    let mut wrong_slot = p.clone();
    wrong_slot.rows[0].position = ExpectedNativeSlot {
        slot: 70,
        identity: None,
    };
    for bad in [
        TrustedSeria21BagDeltaProjection {
            complete_changes_verified: false,
            ..p.clone()
        },
        missing,
        extra,
        duplicate,
        wrong_slot,
    ] {
        assert_eq!(
            receipt.plan_reply_bag_deltas_and_gold(Some(&bad)),
            Err(E::IncompleteChanges)
        );
    }
    let mut wrong_identity = p.clone();
    wrong_identity.rows[1].position.identity = None;
    assert_eq!(
        receipt.plan_reply_bag_deltas_and_gold(Some(&wrong_identity)),
        Err(E::IdentityMismatch)
    );
    let mut nonzero_clear = p.clone();
    nonzero_clear.rows[0].opaque[0] = 1;
    assert_eq!(
        receipt.plan_reply_bag_deltas_and_gold(Some(&nonzero_clear)),
        Err(E::AttributeMismatch)
    );
    let mut bad_cera = p;
    bad_cera.cera = i32::MAX as u32 + 1;
    assert!(matches!(
        receipt.plan_reply_bag_deltas_and_gold(Some(&bad_cera)),
        Err(E::Purchase(_))
    ));
}

#[test]
fn locked_and_unauthorized_purchase_yields_no_sealed_delta_and_no_mutation() {
    let store = MemoryCharacterRepository::default();
    let before = store
        .create(role(
            500,
            vec![stack(COLORLESS_SLOT, 3037, 10)],
            vec![COLORLESS_SLOT],
        ))
        .unwrap();
    let rules = rules();
    let service = Seria21Service::new(&store, &rules);
    let request = Seria21Request {
        item: 3033,
        quantity: 2,
    };
    assert_eq!(
        service.buy_trusted(owner(1), context(&before), request),
        Err(ErrorCode::ItemLocked)
    );
    assert_eq!(
        service.buy_trusted(owner(2), context(&before), request),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), before);
}
