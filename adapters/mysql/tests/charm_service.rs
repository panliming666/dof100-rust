//! Trusted native charm exchange against actual V4 snapshots and an isolated v1 fixture.
#![cfg(unix)]

use dof100_domain::native_charm::{
    CharmRecordEvidence, NATIVE_CHARM_IDS, TrustedCharmMoveEvidence,
};
use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, FatigueDay,
    FatigueState, Inventory, InventoryError, InventoryRules, ItemChange, ItemId, NativeBagError,
    NativeBagState, NativeMoveRequest, NativeSlotIdentity, NativeStack, NativeTitleInstance,
    NativeWearError, NativeWearState, Product, ProductCatalog, ProductId, PurchaseError,
    PurchaseLine, QuestCatalog, SeriaOffer, TITLE_ACTOR_SLOT, TITLE_ITEM, TitleBagPosition,
    TitleExchangeRequest,
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{CommittedCharmMove, ErrorCode as E, NativeCharmService};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, SnapshotCodec,
    VersionedCharacter,
};
use std::{num::NonZeroU64, path::Path, sync::Barrier};

const CHARM: u32 = 400360007;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(
        128,
        NATIVE_CHARM_IDS
            .into_iter()
            .map(|n| (item(n), 1))
            .chain(
                SeriaOffer::ITEMS
                    .into_iter()
                    .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit)),
            )
            .chain([(item(3037), i32::MAX as u64)]),
    )
    .unwrap()
}
fn config() -> SyntheticMysqlConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit disposable v1 marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, b) in marker.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlConfig::new(
        Path::new(
            &std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR")
                .expect("explicit isolated Unix socket directory"),
        ),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("dedicated synthetic runtime password"),
        nz(1),
        marker,
    )
    .unwrap()
}
fn stack(slot: u16, n: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity,
    }
}
fn instance(slot: u16, n: u64) -> EquipmentInstance {
    EquipmentInstance { slot, id: nz(n) }
}
fn role(n: u64, first: u16, second: u16) -> Character {
    let mut row = Character::restore_with_inventory(
        id(n),
        owner(601),
        format!("synthetic charm {n}"),
        100,
        42,
        Inventory::from_counts(
            &rules(),
            [
                (item(CHARM), 2),
                (item(TITLE_ITEM), 1),
                (item(1106), 7),
                (item(3037), 5),
            ],
        )
        .unwrap(),
    )
    .unwrap();
    // Explicitly initialized synthetic instances; no original item grant or real attributes.
    row.initialize_native_bag(
        NativeBagState::restore(
            0,
            vec![
                stack(65, 1106, 7),
                stack(first, CHARM, 1),
                stack(3, TITLE_ITEM, 1),
                stack(second, CHARM, 1),
                stack(367, 3037, 5),
            ],
            [12, 367],
            [instance(first, 1), instance(second, 2), instance(3, 3)],
            nz(5),
        )
        .unwrap(),
    )
    .unwrap();
    row.initialize_native_wear(
        NativeWearState::restore(
            Some(NativeTitleInstance {
                item: item(TITLE_ITEM),
                instance: nz(4),
            }),
            false,
        )
        .unwrap(),
    )
    .unwrap();
    row.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(7)]).unwrap(),
    )
    .unwrap();
    row
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn slot(row: &VersionedCharacter, s: u16) -> Option<NativeSlotIdentity> {
    row.state.native_bag().unwrap().slot_identity(s)
}
fn position(row: &VersionedCharacter, s: u16) -> ExpectedNativeSlot {
    ExpectedNativeSlot {
        slot: s,
        identity: slot(row, s),
    }
}
fn request(row: &VersionedCharacter, first: u16, second: u16, quantity: u32) -> NativeMoveRequest {
    NativeMoveRequest {
        source: position(row, first),
        destination: position(row, second),
        quantity,
    }
}
fn evidence(row: &VersionedCharacter, req: NativeMoveRequest) -> TrustedCharmMoveEvidence {
    // Known synthetic fixtures have no equipment/skill-switch records at either affected position.
    TrustedCharmMoveEvidence {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        source: req.source,
        destination: req.destination,
        equipment_records: CharmRecordEvidence::ConfirmedAbsent,
        skill_switch_records: CharmRecordEvidence::ConfirmedAbsent,
    }
}
fn move_charm(
    store: &impl CharacterRepository,
    row: &VersionedCharacter,
    first: u16,
    second: u16,
    quantity: u32,
) -> Result<CommittedCharmMove, E> {
    let req = request(row, first, second, quantity);
    NativeCharmService::new(store).exchange_trusted(
        row.state.owner(),
        version(row),
        req,
        Some(evidence(row, req)),
    )
}
fn assert_state(row: &VersionedCharacter, revision: u64, first: u16, second: u16) {
    // Exact whole candidate including bag row ordering, both instance IDs,
    // unrelated title, locks, aggregate/material balances, fatigue and quest state.
    assert_eq!(
        row,
        &VersionedCharacter {
            state: role(row.state.id().get(), first, second),
            revision
        },
    );
}
fn sequence(store: &impl CharacterRepository, initial: &VersionedCharacter) -> VersionedCharacter {
    let swapped = move_charm(store, initial, 9, 10, 1).unwrap();
    assert_eq!(
        swapped.outcome().source.identity.unwrap().instance,
        Some(nz(2))
    );
    assert_eq!(
        swapped.outcome().destination.identity.unwrap().instance,
        Some(nz(1))
    );
    assert_state(swapped.character(), 1, 10, 9);
    let shifted = move_charm(store, swapped.character(), 9, 13, 0).unwrap();
    assert_eq!(shifted.outcome().source.identity, None);
    assert_eq!(
        shifted.outcome().destination.identity.unwrap().instance,
        Some(nz(2))
    );
    assert_state(shifted.character(), 2, 10, 13);
    shifted.character().clone()
}

#[test]
fn exact_synthetic_charm_fixture_conserves_state_and_v4_roundtrip() {
    let store = MemoryCharacterRepository::default();
    let row = store.create(role(12000, 9, 10)).unwrap();

    // All generic mutation/equip paths must still be closed to the registered charm.
    let mut candidate = row.state.clone();
    assert_eq!(
        candidate.move_native_bag(request(&row, 9, 10, 0)),
        Err(NativeBagError::UnsupportedItem)
    );
    assert_eq!(
        candidate.move_native_bag(request(&row, 13, 9, 0)),
        Err(NativeBagError::UnsupportedItem)
    );
    assert_eq!(
        candidate.apply_inventory_batch(
            &rules(),
            &[ItemChange::Grant {
                item: item(CHARM),
                quantity: 1
            }]
        ),
        Err(InventoryError::NativeSlotStateRequired)
    );
    let product = ProductId::new(1).unwrap();
    let catalog = ProductCatalog::new([Product {
        id: product,
        item: item(CHARM),
        gold_per_unit: 1,
        items_per_unit: 1,
    }])
    .unwrap();
    assert_eq!(
        candidate.purchase(&catalog, &rules(), &[PurchaseLine { product, units: 1 }]),
        Err(PurchaseError::Inventory(
            InventoryError::NativeSlotStateRequired
        ))
    );
    assert_eq!(
        candidate.exchange_native_title(
            row.revision,
            &rules(),
            TitleExchangeRequest {
                bag: TitleBagPosition::Explicit(position(&row, 9)),
                actor_slot: TITLE_ACTOR_SLOT,
                expected_worn: row.state.native_wear().unwrap().title(),
                count: 1,
            },
            None,
        ),
        Err(NativeWearError::UnsupportedItem)
    );
    assert_eq!(candidate, row.state);
    let final_row = sequence(&store, &row);
    assert_eq!(read(&store, &row), final_row);
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = SnapshotCodec::new(nz(1), &rules, &quests);
    assert_eq!(
        codec.decode(&codec.encode(&final_row).unwrap()).unwrap(),
        final_row
    );
}

#[test]
#[ignore = "requires a seventh fresh explicitly authorized synthetic v1 native charm fixture"]
fn mysql84_v1_charm_service_contract() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let row = store.create(role(12000, 9, 10)).unwrap();
    let req = request(&row, 9, 10, 1);
    let proof = evidence(&row, req);
    let svc = NativeCharmService::new(&store);
    assert_eq!(
        svc.exchange_trusted(owner(602), version(&row), req, Some(proof)),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.exchange_trusted(owner(601), version(&row), req, None),
        Err(E::EligibilityRequired)
    );
    for bad in [
        TrustedCharmMoveEvidence {
            equipment_records: CharmRecordEvidence::Unknown,
            ..proof
        },
        TrustedCharmMoveEvidence {
            skill_switch_records: CharmRecordEvidence::PresentUnsupported,
            ..proof
        },
    ] {
        assert_eq!(
            svc.exchange_trusted(owner(601), version(&row), req, Some(bad)),
            Err(E::EligibilityRequired)
        );
    }
    assert_eq!(
        svc.exchange_trusted(
            owner(601),
            version(&row),
            req,
            Some(TrustedCharmMoveEvidence {
                destination: proof.source,
                ..proof
            })
        ),
        Err(E::Conflict)
    );
    assert_eq!(move_charm(&store, &row, 9, 12, 1), Err(E::ItemLocked));
    assert_eq!(move_charm(&store, &row, 9, 3, 1), Err(E::InvalidCommand));
    assert_eq!(move_charm(&store, &row, 9, 10, 2), Err(E::InvalidCommand));
    assert_eq!(read(&other, &row), row);
    let final_row = sequence(&store, &row);
    assert_eq!(read(&other, &row), final_row);
    assert_eq!(move_charm(&store, &row, 9, 10, 1), Err(E::Conflict));

    let row = store.create(role(12100, 9, 10)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            gate.wait();
            move_charm(&store, &row, 9, 11, 1)
        });
        let b = scope.spawn(|| {
            gate.wait();
            move_charm(&other, &row, 9, 13, 1)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let actual = read(&other, &row);
    assert_eq!(
        results
            .into_iter()
            .find_map(Result::ok)
            .unwrap()
            .character(),
        &actual
    );
    let first = if slot(&actual, 11).is_some() { 11 } else { 13 };
    assert_state(&actual, 1, first, 10);

    // Existing synthetic fixture UPDATE trigger denies this exact CAS.
    let rejected = store.create(role(900, 9, 10)).unwrap();
    assert_eq!(move_charm(&store, &rejected, 9, 10, 1), Err(E::Unavailable));
    assert_eq!(read(&other, &rejected), rejected);
    println!("MYSQL84_V1_CHARM_SERVICE_CONTRACT_PASS");
}

#[test]
#[ignore = "requires actual restart of the same seventh synthetic v1 charm fixture"]
fn mysql84_v1_charm_service_restart_persistence() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let row = store.load(owner(601), id(12000)).unwrap();
    assert_state(&row, 2, 10, 13);
    let old = VersionedCharacter {
        state: role(12000, 9, 10),
        revision: 0,
    };
    assert_eq!(move_charm(&store, &old, 9, 10, 1), Err(E::Conflict));
    assert_eq!(read(&store, &row), row);
    let row = store.load(owner(601), id(12100)).unwrap();
    let first = if slot(&row, 11).is_some() { 11 } else { 13 };
    assert_state(&row, 1, first, 10);
    let row = store.load(owner(601), id(900)).unwrap();
    assert_state(&row, 0, 9, 10);
    println!("MYSQL84_V1_CHARM_SERVICE_RESTART_PASS");
}
