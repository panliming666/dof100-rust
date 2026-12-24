use dof100_domain::{
    AccountId, Character, CharacterId, ExpectedNativeSlot, Inventory, InventoryRules, ItemId,
    NativeBagState, NativeStack, ROGER_MATERIAL_IDS, ROGER_MATERIAL_STACK_LIMIT,
};
use dof100_server::{
    CommittedRogerProduction, Production25ProjectionError as E, RogerProductionContext,
    RogerProductionPhase, RogerProductionRequest, RogerProductionService,
    TrustedProduction25Projection,
};
use dof100_storage::{CharacterRepository, CharacterVersion, MemoryCharacterRepository};
use dof100_wire::{Production25Debit, Production25Reply};
use std::num::NonZeroU64;

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn produce() -> (CommittedRogerProduction, TrustedProduction25Projection) {
    let rules = InventoryRules::new(
        128,
        ROGER_MATERIAL_IDS
            .into_iter()
            .map(|n| (item(n), ROGER_MATERIAL_STACK_LIMIT)),
    )
    .unwrap();
    let store = MemoryCharacterRepository::default();
    let mut row = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成投影".into(),
        1,
        1000,
        Inventory::from_counts(&rules, [(item(3030), 6), (item(3134), 2)]).unwrap(),
    )
    .unwrap();
    row.initialize_native_bag(
        NativeBagState::restore(
            0,
            vec![
                NativeStack {
                    slot: 121,
                    item: item(3030),
                    quantity: 2,
                },
                NativeStack {
                    slot: 122,
                    item: item(3030),
                    quantity: 4,
                },
                NativeStack {
                    slot: 123,
                    item: item(3134),
                    quantity: 2,
                },
            ],
            [],
            [],
            NonZeroU64::new(1).unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    let row = store.create(row).unwrap();
    let receipt = RogerProductionService::new(&store, &rules)
        .produce_trusted(
            owner(1),
            RogerProductionContext {
                selected: Some(CharacterVersion {
                    owner: owner(1),
                    id: id(1),
                    revision: row.revision,
                }),
                current_player: true,
                phase: RogerProductionPhase::Town,
                dead: false,
                special_run: 0,
                special_party: 0,
                raid: false,
                town: 40,
                area: 3,
                job: Some(15),
            },
            RogerProductionRequest {
                recipe: 5057,
                quantity: 5,
            },
        )
        .unwrap();
    let saved = store.load(owner(1), id(1)).unwrap();
    assert_eq!(&saved, receipt.character());
    let projection = TrustedProduction25Projection {
        version: CharacterVersion {
            owner: owner(1),
            id: id(1),
            revision: saved.revision,
        },
        position: ExpectedNativeSlot {
            slot: 123,
            identity: saved.state.native_bag().unwrap().slot_identity(123),
        },
        opaque: [0xA5; 143], // 明确的合成可信测试属性，不是实际材料默认属性。
    };
    (receipt, projection)
}
#[test]
fn exact_committed_receipt_projection_preserves_gain_delta_not_stack_total() {
    let (receipt, p) = produce();
    assert_eq!(receipt.resulting_stack().quantity, 7);
    assert_eq!(receipt.gained().quantity, 5);
    let reply = receipt.plan_production25_reply(Some(&p)).unwrap();
    let Production25Reply::Accepted(ref body) = reply else {
        panic!("expected success");
    };
    assert_eq!(
        body.debits(),
        &[
            Production25Debit {
                slot: 121,
                quantity: 2
            },
            Production25Debit {
                slot: 122,
                quantity: 3
            },
            Production25Debit {
                slot: 0,
                quantity: 250
            },
        ]
    );
    let row = body.reward();
    assert_eq!((row.slot, row.template, row.quantity), (123, 3134, 5));
    assert_eq!(row.attributes, p.opaque);
    assert_eq!(Production25Reply::decode(&reply.encode()).unwrap(), reply);
    assert_eq!(receipt.character().revision, 1);
    assert_eq!(receipt.character().state.gold(), 750);
}
#[test]
fn missing_projection_other_version_or_wrong_complete_identity_fail_closed() {
    let (receipt, p) = produce();
    assert_eq!(
        receipt.plan_production25_reply(None),
        Err(E::MissingProjection)
    );
    for version in [
        CharacterVersion {
            owner: owner(2),
            ..p.version
        },
        CharacterVersion {
            id: id(2),
            ..p.version
        },
        CharacterVersion {
            revision: 0,
            ..p.version
        },
        CharacterVersion {
            revision: 2,
            ..p.version
        },
    ] {
        assert_eq!(
            receipt.plan_production25_reply(Some(&TrustedProduction25Projection {
                version,
                ..p.clone()
            })),
            Err(E::VersionMismatch)
        );
    }
    let wrong = receipt
        .character()
        .state
        .native_bag()
        .unwrap()
        .slot_identity(122);
    for position in [
        ExpectedNativeSlot {
            slot: 122,
            ..p.position
        },
        ExpectedNativeSlot {
            slot: 123,
            identity: None,
        },
        ExpectedNativeSlot {
            slot: 123,
            identity: wrong,
        },
    ] {
        assert_eq!(
            receipt.plan_production25_reply(Some(&TrustedProduction25Projection {
                position,
                ..p.clone()
            })),
            Err(E::IdentityMismatch)
        );
    }
}
