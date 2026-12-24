use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeStack, NativeTitleInstance, NativeWearState,
    TITLE_ITEM,
};
use dof100_server::{
    AccountCargoContext, AccountCargoPhase, AccountCargoService, CommittedAccountCargo,
    InventorySyncError as E, ProjectedBagAttributes, ProjectedWornAttributes,
    TrustedInventoryProjection,
};
use dof100_storage::{
    AccountCargoOpenRequest, AccountCargoRepository, AccountCargoVersion, CharacterRepository,
    CharacterVersion, MemoryCharacterRepository, VersionedCharacter,
};
use dof100_wire::{AccountCargo305Reply, InventoryNotification};
use std::num::NonZeroU64;

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn stack(slot: u16, n: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity,
    }
}
fn ver(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn role() -> Character {
    let rules =
        InventoryRules::new(128, [(item(TITLE_ITEM), 1), (item(1106), i32::MAX as u64)]).unwrap();
    let mut c = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成开通".into(),
        60,
        150000,
        Inventory::from_counts(&rules, [(item(TITLE_ITEM), 2), (item(1106), 3)]).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(
            8,
            vec![
                stack(65, 1106, 3),
                stack(10, TITLE_ITEM, 1),
                stack(9, TITLE_ITEM, 1),
            ],
            [65],
            [
                EquipmentInstance { slot: 9, id: nz(1) },
                EquipmentInstance {
                    slot: 10,
                    id: nz(2),
                },
            ],
            nz(3),
        )
        .unwrap(),
    )
    .unwrap();
    c.initialize_native_wear(NativeWearState::empty()).unwrap();
    c
}
fn open(state: Character) -> CommittedAccountCargo {
    let store = MemoryCharacterRepository::default();
    let header = store.initialize_uncreated_account_cargo(owner(1)).unwrap();
    let before = store.create(state).unwrap();
    let context = AccountCargoContext {
        selected: Some(ver(&before)),
        phase: AccountCargoPhase::Town,
    };
    let service = AccountCargoService::new(&store);
    let before_header = service.read_header_trusted(owner(1), context).unwrap();
    assert_eq!(before_header.header.capacity, 0);
    let receipt = service
        .open_trusted(
            owner(1),
            context,
            AccountCargoOpenRequest {
                character: ver(&before),
                cargo: AccountCargoVersion {
                    owner: owner(1),
                    revision: header.revision,
                },
            },
        )
        .unwrap();
    assert_eq!(
        store.load(owner(1), id(1)).unwrap(),
        receipt.receipt().character
    );
    assert_eq!(
        store.load_account_cargo(owner(1)).unwrap(),
        receipt.receipt().cargo
    );
    assert_eq!(
        receipt.receipt().character.state.gold(),
        before.state.gold() - 100000
    );
    assert_eq!(
        receipt.receipt().character.state.inventory(),
        before.state.inventory()
    );
    assert_eq!(
        receipt.receipt().character.state.native_bag(),
        before.state.native_bag()
    );
    receipt
}
fn projection(receipt: &CommittedAccountCargo) -> TrustedInventoryProjection {
    let row = &receipt.receipt().character;
    let bag = row.state.native_bag().unwrap();
    TrustedInventoryProjection {
        version: ver(row),
        wallet1: 1234, // 独立可信合成道具1数量，不是Cera或推测值。
        wallet0_attributes: [0xB0; 143],
        wallet1_attributes: [0xB1; 143],
        bag: bag
            .stacks()
            .iter()
            .map(|s| ProjectedBagAttributes {
                position: ExpectedNativeSlot {
                    slot: s.slot,
                    identity: bag.slot_identity(s.slot),
                },
                opaque: [s.slot as u8; 143],
            })
            .collect(),
        worn_title: None,
    }
}
#[test]
fn actual_committed_role_after_c305_wallet_and_exact_instances_in_main_n13() {
    let opened = open(role());
    assert_eq!(opened.plan_open305_reply(), AccountCargo305Reply::Accepted);
    assert_eq!(opened.header_projection().capacity, 1);
    let mut p = projection(&opened);
    // 上游投影顺序不应改变原版按槽排序的输出。
    p.bag.reverse();
    let out = opened.plan_open305_main_bag(Some(&p)).unwrap();
    let InventoryNotification::MainBag(ref main) = out else {
        panic!("main bag only")
    };
    assert_eq!(main.extra_slots(), 8);
    let rows = main.rows();
    assert_eq!(rows.len(), 5);
    for (idx, slot, template, quantity, attr) in [
        (0, 0, 0, 50000, 0xB0),
        (1, 1, 1, 1234, 0xB1),
        (2, 9, TITLE_ITEM, 1, 9),
        (3, 10, TITLE_ITEM, 1, 10),
        (4, 65, 1106, 3, 65),
    ] {
        let r = &rows[idx];
        assert_eq!((r.slot, r.template, r.quantity), (slot, template, quantity));
        assert_eq!(r.attributes, [attr; 143]);
    }
    let bytes = out.encode().unwrap();
    assert_eq!(bytes[0], 0);
    assert_eq!(InventoryNotification::decode(out.key(), &bytes), Ok(out));
}
#[test]
fn missing_cross_account_cross_role_or_old_version_projection_rejected() {
    let opened = open(role());
    let p = projection(&opened);
    assert_eq!(
        opened.plan_open305_main_bag(None),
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
            revision: 0,
            ..p.version
        },
        CharacterVersion {
            revision: 2,
            ..p.version
        },
    ] {
        assert_eq!(
            opened.plan_open305_main_bag(Some(&TrustedInventoryProjection {
                version,
                ..p.clone()
            })),
            Err(E::VersionMismatch)
        );
    }
}
#[test]
fn incomplete_duplicate_extra_identity_and_same_template_instance_swap_rejected() {
    let opened = open(role());
    let p = projection(&opened);
    let mut missing = p.clone();
    missing.bag.pop();
    assert_eq!(
        opened.plan_open305_main_bag(Some(&missing)),
        Err(E::IncompleteProjection)
    );
    let mut duplicate = p.clone();
    duplicate.bag.push(duplicate.bag[0].clone());
    assert_eq!(
        opened.plan_open305_main_bag(Some(&duplicate)),
        Err(E::DuplicatePosition)
    );
    let mut extra = p.clone();
    extra.bag.push(ProjectedBagAttributes {
        position: ExpectedNativeSlot {
            slot: 66,
            identity: None,
        },
        opaque: [1; 143],
    });
    assert_eq!(
        opened.plan_open305_main_bag(Some(&extra)),
        Err(E::IncompleteProjection)
    );
    let mut swapped = p.clone();
    let bag = opened.receipt().character.state.native_bag().unwrap();
    swapped
        .bag
        .iter_mut()
        .find(|p| p.position.slot == 9)
        .unwrap()
        .position
        .identity = bag.slot_identity(10);
    assert_eq!(
        opened.plan_open305_main_bag(Some(&swapped)),
        Err(E::IdentityMismatch)
    );
    let mut worn = p;
    worn.worn_title = Some(ProjectedWornAttributes {
        item: NativeTitleInstance {
            item: item(TITLE_ITEM),
            instance: nz(1),
        },
        opaque: [2; 143],
    });
    assert_eq!(
        opened.plan_open305_main_bag(Some(&worn)),
        Err(E::IdentityMismatch)
    );
}
#[test]
fn old_role_without_native_slots_has_receipt_but_cannot_generate_fake_n13() {
    let opened = open(Character::restore(id(1), owner(1), "旧角色".into(), 60, 100000).unwrap());
    let p = TrustedInventoryProjection {
        version: ver(&opened.receipt().character),
        wallet1: 0,
        wallet0_attributes: [0; 143],
        wallet1_attributes: [0; 143],
        bag: vec![],
        worn_title: None,
    };
    assert_eq!(opened.plan_open305_reply(), AccountCargo305Reply::Accepted);
    assert_eq!(opened.plan_open305_main_bag(Some(&p)), Err(E::MissingState));
    assert_eq!(opened.header_projection().capacity, 1);
}
