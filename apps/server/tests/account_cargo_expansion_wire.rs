use dof100_domain::{
    AccountId, Character, CharacterId, ExpectedNativeSlot, Inventory, InventoryRules, ItemId,
    NativeBagState, NativeStack,
};
use dof100_server::{
    AccountCargoContext, AccountCargoExpansionService, AccountCargoPhase, AccountCargoService,
    CommittedAccountCargoExpansion, ErrorCode, ExpansionCeraEvidence, InventorySyncError as E,
    ProjectedBagAttributes, TrustedExpansionCeraEvidence, TrustedInventoryProjection,
};
use dof100_storage::{
    AccountCargoExpansionRequest, AccountCargoOpenRequest, AccountCargoRepository,
    AccountCargoVersion, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    VersionedCharacter,
};
use dof100_wire::{AccountCargo306Reply, InventoryNotification};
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
fn ver(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(row: &VersionedCharacter) -> AccountCargoContext {
    AccountCargoContext {
        selected: Some(ver(row)),
        phase: AccountCargoPhase::Town,
    }
}
fn role() -> Character {
    let rules = InventoryRules::new(128, [(item(1106), i32::MAX as u64)]).unwrap();
    let mut c = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成首次扩容".into(),
        60,
        2_100_123,
        Inventory::from_counts(&rules, [(item(1106), 7)]).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(
            0,
            vec![NativeStack {
                slot: 65,
                item: item(1106),
                quantity: 7,
            }],
            [],
            [],
            NonZeroU64::new(1).unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    c
}
fn expand(state: Character) -> CommittedAccountCargoExpansion {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(state).unwrap();
    let header = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
    let opened = AccountCargoService::new(&store)
        .open_trusted(
            owner(1),
            context(&initial),
            AccountCargoOpenRequest {
                character: ver(&initial),
                cargo: AccountCargoVersion {
                    owner: owner(1),
                    revision: header.revision,
                },
            },
        )
        .unwrap();
    let before = &opened.receipt().character;
    let req = AccountCargoExpansionRequest {
        character: ver(before),
        cargo: opened.header_projection().version,
    };
    let svc = AccountCargoExpansionService::new(&store);
    assert_eq!(
        svc.expand_first_trusted(owner(1), context(before), req, None),
        Err(ErrorCode::EligibilityRequired)
    );
    let committed = svc
        .expand_first_trusted(
            owner(1),
            context(before),
            req,
            Some(TrustedExpansionCeraEvidence {
                character: req.character,
                cargo: req.cargo,
                evidence: ExpansionCeraEvidence::ConfirmedNonnegativeNoMutation,
            }),
        )
        .unwrap();
    assert_eq!(
        store.load(owner(1), id(1)).unwrap(),
        committed.receipt().character
    );
    assert_eq!(
        store.load_account_cargo(owner(1)).unwrap(),
        committed.receipt().cargo
    );
    assert_eq!(
        committed.receipt().character.state.gold(),
        before.state.gold() - 2_000_000
    );
    assert_eq!(
        committed.receipt().character.state.inventory(),
        before.state.inventory()
    );
    assert_eq!(
        committed.receipt().character.state.native_bag(),
        before.state.native_bag()
    );
    assert_eq!(committed.header_projection().capacity, 8);
    committed
}
fn projection(r: &CommittedAccountCargoExpansion) -> TrustedInventoryProjection {
    let c = &r.receipt().character;
    let bag = c.state.native_bag().unwrap();
    TrustedInventoryProjection {
        version: ver(c),
        wallet1: 77,
        wallet0_attributes: [0xA0; 143],
        wallet1_attributes: [0xA1; 143],
        bag: bag
            .stacks()
            .iter()
            .map(|s| ProjectedBagAttributes {
                position: ExpectedNativeSlot {
                    slot: s.slot,
                    identity: bag.slot_identity(s.slot),
                },
                opaque: [0x42; 143],
            })
            .collect(),
        worn_title: None,
    }
}
#[test]
fn actual_first_expansion_receipt_exact_reply_and_gold_main_n13() {
    let expanded = expand(role());
    let reply = expanded.plan_expand306_reply();
    assert_eq!(reply, AccountCargo306Reply::Accepted);
    assert_eq!(AccountCargo306Reply::decode(reply.encode()).unwrap(), reply);
    let out = expanded
        .plan_expand306_main_bag(Some(&projection(&expanded)))
        .unwrap();
    let InventoryNotification::MainBag(ref main) = out else {
        panic!("main only")
    };
    assert_eq!(main.rows().len(), 3);
    assert_eq!(
        (main.rows()[0].quantity, main.rows()[1].quantity),
        (123, 77)
    );
    assert_eq!(main.rows()[0].attributes, [0xA0; 143]);
    assert_eq!(
        (
            main.rows()[2].slot,
            main.rows()[2].template,
            main.rows()[2].quantity
        ),
        (65, 1106, 7)
    );
    assert_eq!(main.rows()[2].attributes, [0x42; 143]);
    assert_eq!(
        InventoryNotification::decode(out.key(), &out.encode().unwrap()).unwrap(),
        out
    );
}
#[test]
fn missing_wrong_version_or_actual_slot_projection_cannot_produce_n13() {
    let expanded = expand(role());
    let p = projection(&expanded);
    assert_eq!(
        expanded.plan_expand306_main_bag(None),
        Err(E::IncompleteProjection)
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
            revision: 1,
            ..p.version
        },
    ] {
        assert_eq!(
            expanded.plan_expand306_main_bag(Some(&TrustedInventoryProjection {
                version,
                ..p.clone()
            })),
            Err(E::VersionMismatch)
        );
    }
    let mut bad = p.clone();
    bad.bag[0].position.identity = None;
    assert_eq!(
        expanded.plan_expand306_main_bag(Some(&bad)),
        Err(E::IdentityMismatch)
    );
    let mut missing = p.clone();
    missing.bag.clear();
    assert_eq!(
        expanded.plan_expand306_main_bag(Some(&missing)),
        Err(E::IncompleteProjection)
    );
    let mut duplicate = p;
    duplicate.bag.push(duplicate.bag[0].clone());
    assert_eq!(
        expanded.plan_expand306_main_bag(Some(&duplicate)),
        Err(E::DuplicatePosition)
    );
}
#[test]
fn legacy_role_missing_native_bag_cannot_generate_main_even_with_commit() {
    let expanded =
        expand(Character::restore(id(1), owner(1), "旧角色".into(), 60, 2_100_000).unwrap());
    let p = TrustedInventoryProjection {
        version: ver(&expanded.receipt().character),
        wallet1: 0,
        wallet0_attributes: [0; 143],
        wallet1_attributes: [0; 143],
        bag: vec![],
        worn_title: None,
    };
    assert_eq!(
        expanded.plan_expand306_reply(),
        AccountCargo306Reply::Accepted
    );
    assert_eq!(
        expanded.plan_expand306_main_bag(Some(&p)),
        Err(E::MissingState)
    );
    assert_eq!(expanded.header_projection().capacity, 8);
}
