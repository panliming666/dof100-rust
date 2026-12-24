use dof100_domain::{
    AccountId, COLORLESS_SLOT, Character, CharacterId, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeStack, SeriaOffer, SeriaRoom,
};
use dof100_server::{
    CommittedSeria21, Seria21Context, Seria21Phase, Seria21ProjectionError as E, Seria21Service,
    TrustedSeria21Projection,
};
use dof100_storage::{CharacterRepository, CharacterVersion, MemoryCharacterRepository};
use dof100_wire::{GoldWallet14, Seria21Reply, Seria21Request, WireError};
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
fn buy(gold: u64, rows: Vec<NativeStack>, request: Seria21Request) -> CommittedSeria21 {
    let store = MemoryCharacterRepository::default();
    let rules = rules();
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for row in &rows {
        *counts.entry(row.item).or_default() += row.quantity;
    }
    let mut c = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成".into(),
        1,
        gold,
        Inventory::from_counts(&rules, counts).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(0, rows, [], [], NonZeroU64::new(1).unwrap()).unwrap(),
    )
    .unwrap();
    let initial = store.create(c).unwrap();
    let version = CharacterVersion {
        owner: owner(1),
        id: id(1),
        revision: initial.revision,
    };
    let receipt = Seria21Service::new(&store, &rules)
        .buy_trusted(
            owner(1),
            Seria21Context {
                selected: Some(version),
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
            },
            request,
        )
        .unwrap();
    assert_eq!(store.load(owner(1), id(1)).unwrap(), *receipt.character());
    receipt
}
fn projection(r: &CommittedSeria21) -> TrustedSeria21Projection {
    let row = r.character();
    let slot = r.plan().gained.slot;
    TrustedSeria21Projection {
        version: CharacterVersion {
            owner: owner(1),
            id: id(1),
            revision: row.revision,
        },
        position: ExpectedNativeSlot {
            slot,
            identity: row.state.native_bag().unwrap().slot_identity(slot),
        },
        cera: 321,
        opaque: [0xA5; 143],
    }
}
#[test]
fn actual_c21_postcommit_gold_absolute_and_merged_reward_same_reply_plan() {
    let r = buy(
        300,
        vec![stack(65, 1106, 7)],
        Seria21Request {
            item: 1106,
            quantity: 2,
        },
    );
    let p = projection(&r);
    let parts = r.plan_reply_and_gold_wallet(Some(&p)).unwrap();
    let Seria21Reply::Accepted(accepted) = parts.purchase() else {
        panic!("committed success")
    };
    assert_eq!(
        (accepted.gold(), accepted.cera(), accepted.reward().quantity),
        (100, 321, 9)
    );
    assert_eq!(accepted.reward().attributes, p.opaque);
    assert_eq!(parts.gold().total_gold(), 100);
    assert_eq!(
        GoldWallet14::decode(&parts.gold().encode()).unwrap(),
        parts.gold()
    );
    assert_eq!(parts.purchase(), &r.plan_reply(Some(&p)).unwrap());
}
#[test]
fn zero_after_gold_purchase_and_unchanged_max_after_cube_exchange() {
    let gold = buy(
        100,
        vec![],
        Seria21Request {
            item: 1106,
            quantity: 1,
        },
    );
    let p = projection(&gold);
    assert_eq!(
        gold.plan_reply_and_gold_wallet(Some(&p))
            .unwrap()
            .gold()
            .total_gold(),
        0
    );
    let cube = buy(
        i32::MAX as u64,
        vec![stack(COLORLESS_SLOT, 3037, 10), stack(363, 3033, 4)],
        Seria21Request {
            item: 3033,
            quantity: 2,
        },
    );
    let parts = cube
        .plan_reply_and_gold_wallet(Some(&projection(&cube)))
        .unwrap();
    assert_eq!(parts.gold().total_gold(), i32::MAX as u32);
    assert_eq!(cube.plan().gold_spent, 0);
    assert_eq!(cube.plan().colorless_spent, 10);
    let Seria21Reply::Accepted(accepted) = parts.purchase() else {
        panic!("committed success")
    };
    assert_eq!(accepted.reward().quantity, 6);
    assert_eq!(accepted.gold(), parts.gold().total_gold());
}
#[test]
fn missing_or_old_or_invalid_projection_cannot_plan_pair() {
    let r = buy(
        200,
        vec![],
        Seria21Request {
            item: 1106,
            quantity: 1,
        },
    );
    let p = projection(&r);
    assert_eq!(
        r.plan_reply_and_gold_wallet(None),
        Err(E::MissingProjection)
    );
    let stale = TrustedSeria21Projection {
        version: CharacterVersion {
            revision: 0,
            ..p.version
        },
        ..p.clone()
    };
    assert_eq!(
        r.plan_reply_and_gold_wallet(Some(&stale)),
        Err(E::VersionMismatch)
    );
    let wrong = TrustedSeria21Projection {
        position: ExpectedNativeSlot {
            identity: None,
            ..p.position
        },
        ..p.clone()
    };
    assert_eq!(
        r.plan_reply_and_gold_wallet(Some(&wrong)),
        Err(E::IdentityMismatch)
    );
    let bad_cera = TrustedSeria21Projection {
        cera: i32::MAX as u32 + 1,
        ..p
    };
    assert_eq!(
        r.plan_reply_and_gold_wallet(Some(&bad_cera)),
        Err(E::Wire(WireError::InvalidBodyValue))
    );
}
