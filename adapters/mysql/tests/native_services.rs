//! Real native bag/fixed-title typed services on an explicit isolated MySQL v1 fixture.
#![cfg(unix)]
use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, FatigueDay,
    FatigueState, Inventory, InventoryRules, ItemId, NATIVE_SORT_MERGE_MATERIALS, NativeBagState,
    NativeDragTripleEvidence, NativeMaterialDragProof, NativeMaterialDragRequest,
    NativeMaterialTripleEvidence, NativeMoveRequest, NativeSlotIdentity, NativeSortEvidence,
    NativeSortRequest, NativeStack, NativeTitleInstance, NativeWearState, QuestCatalog, SeriaOffer,
    TITLE_ACTOR_SLOT, TITLE_ITEM, TitleBagPosition, TitleExchangeRequest, TitleRecordEvidence,
    TrustedTitleRecordProjection,
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{
    ErrorCode as E, NativeMaterialDragContext, NativeMaterialDragResult, NativeMaterialDragService,
    NativeMaterialSortResult, NativeMaterialSortService, NativeMoveContext, NativeMoveService,
    NativeSortContext, NativeSortResult, NativeSortService, NativeWearContext, NativeWearService,
    TrustedNativeMaterialDragEvidence, TrustedNativeMaterialMergeEvidence,
    TrustedNativeSortEvidence,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterNativeWearRepository, CharacterRepository,
    CharacterVersion, MemoryCharacterRepository, VersionedCharacter,
};
use std::{num::NonZeroU64, path::Path, sync::Barrier};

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
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit)),
    )
    .unwrap()
}
fn config() -> SyntheticMysqlConfig {
    let hex =
        std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit disposable v1 fixture marker");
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
fn title(n: u64) -> NativeTitleInstance {
    NativeTitleInstance {
        item: item(TITLE_ITEM),
        instance: nz(n),
    }
}
fn role(n: u64) -> Character {
    let mut c = Character::restore_with_inventory(
        id(n),
        owner(201),
        format!("synthetic native {n}"),
        100,
        99,
        Inventory::from_counts(&rules(), [(item(TITLE_ITEM), 2), (item(1106), 7)]).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(
            0,
            vec![
                stack(9, TITLE_ITEM, 1),
                stack(10, TITLE_ITEM, 1),
                stack(65, 1106, 7),
            ],
            [11],
            [instance(9, 1), instance(10, 2)],
            nz(4),
        )
        .unwrap(),
    )
    .unwrap();
    // Two carried instances plus distinct worn instance, for an explicitly synthetic world.
    c.initialize_native_wear(NativeWearState::restore(Some(title(3)), false).unwrap())
        .unwrap();
    c.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
    )
    .unwrap();
    c
}
const SORT_POTIONS: NativeSortRequest = NativeSortRequest {
    list: 0,
    category: 2,
    order: 0,
};
const SORT_MATERIALS: NativeSortRequest = NativeSortRequest {
    list: 0,
    category: 3,
    order: 0,
};

fn sort_role(n: u64, duplicate: bool) -> Character {
    let mut stacks = vec![
        stack(72, 1112, 2),
        stack(67, 1113, 8),
        stack(104, 1106, 7),
        stack(70, 1106, 3),
        stack(3, 1114, 4),
        stack(9, TITLE_ITEM, 1),
        stack(123, 2680314, 10),
        stack(124, 2680313, 4),
        stack(128, 2680313, 9),
    ];
    if duplicate {
        stacks.push(stack(129, 2680313, 1));
    }
    let mut counts = std::collections::BTreeMap::<ItemId, u64>::new();
    for row in &stacks {
        *counts.entry(row.item).or_default() += row.quantity;
    }
    let mut c = Character::restore_with_inventory(
        id(n),
        owner(203),
        format!("synthetic sort {n}"),
        100,
        99,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(8, stacks, [65, 67, 121, 124], [instance(9, 1)], nz(3)).unwrap(),
    )
    .unwrap();
    c.initialize_native_wear(NativeWearState::restore(Some(title(2)), false).unwrap())
        .unwrap();
    c.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
    )
    .unwrap();
    c
}

fn merge_role(n: u64, template: u32, first: u64, second: u64) -> Character {
    let stacks = vec![
        stack(121, template, first),
        stack(3, 1106, 2),
        stack(122, template, second),
        stack(124, template, 6),
        stack(9, TITLE_ITEM, 1),
    ];
    let mut counts = std::collections::BTreeMap::<ItemId, u64>::new();
    for row in &stacks {
        *counts.entry(row.item).or_default() += row.quantity;
    }
    let mut c = Character::restore_with_inventory(
        id(n),
        owner(204),
        format!("synthetic merge {n}"),
        100,
        99,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(8, stacks, [123, 124], [instance(9, 1)], nz(3)).unwrap(),
    )
    .unwrap();
    c.initialize_native_wear(NativeWearState::restore(Some(title(2)), false).unwrap())
        .unwrap();
    c.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
    )
    .unwrap();
    c
}

fn merge_original(
    store: &impl CharacterRepository,
    row: &VersionedCharacter,
) -> Result<NativeMaterialSortResult, E> {
    NativeMaterialSortService::new(store).sort_merge_trusted(
        row.state.owner(),
        NativeSortContext {
            selected: Some(version(row)),
            current_player: true,
            town: true,
        },
        SORT_MATERIALS,
        Some(TrustedNativeMaterialMergeEvidence {
            scope: TrustedNativeSortEvidence {
                character: version(row),
                category: SORT_MATERIALS.supported_category().unwrap(),
                metadata: NativeSortEvidence::ConfirmedAbsent,
                references: NativeSortEvidence::ConfirmedAbsent,
            },
            triples: NativeMaterialTripleEvidence::ConfirmedExact,
        }),
    )
}

fn drag_original(
    store: &impl CharacterRepository,
    row: &VersionedCharacter,
) -> Result<NativeMaterialDragResult, E> {
    let movement = move_request(row, 121, 122, 0);
    let request = NativeMaterialDragRequest {
        source_list: 0,
        destination_list: 0,
        movement,
    };
    NativeMaterialDragService::new(store).drag_trusted(
        row.state.owner(),
        NativeMaterialDragContext {
            selected: Some(version(row)),
            current_player: true,
            town: true,
        },
        request,
        Some(TrustedNativeMaterialDragEvidence {
            character: version(row),
            proof: NativeMaterialDragProof {
                source: movement.source,
                destination: movement.destination,
                metadata: NativeSortEvidence::ConfirmedAbsent,
                references: NativeSortEvidence::ConfirmedAbsent,
                unknown_container_fields: NativeSortEvidence::ConfirmedAbsent,
                source_triple: NativeDragTripleEvidence::ConfirmedExact,
                destination_triple: NativeDragTripleEvidence::ConfirmedExact,
            },
        }),
    )
}

fn assert_material_drag(
    row: &VersionedCharacter,
    template: u32,
    initial: (u64, u64),
    expected: (u64, u64),
    revision: u64,
) {
    let before = merge_role(row.state.id().get(), template, initial.0, initial.1);
    assert_eq!(row.state.inventory(), before.inventory());
    assert_eq!(row.state.gold(), before.gold());
    assert_eq!(row.state.quests(), before.quests());
    assert_eq!(row.state.native_wear(), before.native_wear());
    assert_eq!(row.state.fatigue(), before.fatigue());
    let bag = row.state.native_bag().unwrap();
    let previous = before.native_bag().unwrap();
    assert_eq!(bag.next_instance(), previous.next_instance());
    assert_eq!(
        bag.locked_slots().collect::<Vec<_>>(),
        previous.locked_slots().collect::<Vec<_>>()
    );
    assert_eq!(
        bag.equipment_instances().collect::<Vec<_>>(),
        previous.equipment_instances().collect::<Vec<_>>()
    );
    let mut actual = vec![
        stack(3, 1106, 2),
        stack(124, template, 6),
        stack(9, TITLE_ITEM, 1),
    ];
    if expected.0 > 0 {
        actual.push(stack(121, template, expected.0));
    }
    actual.push(stack(122, template, expected.1));
    assert_eq!(bag.stacks(), actual.as_slice());
    bag.verify_inventory(row.state.inventory()).unwrap();
    assert_eq!(row.revision, revision);
}

fn assert_material_merge(row: &VersionedCharacter, template: u32, first: u64, second: u64) {
    let before = merge_role(row.state.id().get(), template, first, second);
    assert_eq!(row.state.inventory(), before.inventory());
    assert_eq!(row.state.gold(), before.gold());
    assert_eq!(row.state.quests(), before.quests());
    assert_eq!(row.state.native_wear(), before.native_wear());
    assert_eq!(row.state.fatigue(), before.fatigue());
    let bag = row.state.native_bag().unwrap();
    let previous = before.native_bag().unwrap();
    assert_eq!(bag.next_instance(), previous.next_instance());
    assert_eq!(
        bag.locked_slots().collect::<Vec<_>>(),
        previous.locked_slots().collect::<Vec<_>>()
    );
    assert_eq!(
        bag.equipment_instances().collect::<Vec<_>>(),
        previous.equipment_instances().collect::<Vec<_>>()
    );
    let sum = first + second;
    let mut actual = vec![
        stack(3, 1106, 2),
        stack(124, template, 6),
        stack(9, TITLE_ITEM, 1),
        stack(121, template, sum.min(1000)),
    ];
    if sum > 1000 {
        actual.push(stack(122, template, sum - 1000));
    }
    assert_eq!(bag.stacks(), actual.as_slice());
    bag.verify_inventory(row.state.inventory()).unwrap();
    assert_eq!(row.revision, 1);
}

fn sort_original(
    store: &impl CharacterRepository,
    row: &VersionedCharacter,
    request: NativeSortRequest,
) -> Result<NativeSortResult, E> {
    NativeSortService::new(store).sort_trusted(
        row.state.owner(),
        NativeSortContext {
            selected: Some(version(row)),
            current_player: true,
            town: true,
        },
        request,
        Some(TrustedNativeSortEvidence {
            character: version(row),
            category: request.supported_category().unwrap(),
            metadata: NativeSortEvidence::ConfirmedAbsent,
            references: NativeSortEvidence::ConfirmedAbsent,
        }),
    )
}

fn assert_sort_conserved(row: &VersionedCharacter) {
    let before = sort_role(row.state.id().get(), false);
    assert_eq!(row.state.inventory(), before.inventory());
    assert_eq!(row.state.gold(), before.gold());
    assert_eq!(row.state.quests(), before.quests());
    assert_eq!(row.state.native_wear(), before.native_wear());
    assert_eq!(row.state.fatigue(), before.fatigue());
    let bag = row.state.native_bag().unwrap();
    let old = before.native_bag().unwrap();
    assert_eq!(bag.next_instance(), old.next_instance());
    assert_eq!(
        bag.locked_slots().collect::<Vec<_>>(),
        old.locked_slots().collect::<Vec<_>>()
    );
    assert_eq!(
        bag.equipment_instances().collect::<Vec<_>>(),
        old.equipment_instances().collect::<Vec<_>>()
    );
    assert_eq!(
        bag.stacks()
            .iter()
            .map(|s| (s.item, s.quantity))
            .collect::<Vec<_>>(),
        old.stacks()
            .iter()
            .map(|s| (s.item, s.quantity))
            .collect::<Vec<_>>()
    );
    bag.verify_inventory(row.state.inventory()).unwrap();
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
fn worn(row: &VersionedCharacter) -> Option<NativeTitleInstance> {
    row.state.native_wear().unwrap().title()
}
fn move_request(row: &VersionedCharacter, a: u16, b: u16, q: u32) -> NativeMoveRequest {
    NativeMoveRequest {
        source: position(row, a),
        destination: position(row, b),
        quantity: q,
    }
}
fn move_context(row: &VersionedCharacter) -> NativeMoveContext {
    NativeMoveContext {
        owner: row.state.owner(),
        character: row.state.id(),
    }
}
fn wear_context(row: &VersionedCharacter) -> NativeWearContext {
    NativeWearContext {
        owner: row.state.owner(),
        character: row.state.id(),
    }
}
fn wear_request(row: &VersionedCharacter, slot: u16) -> TitleExchangeRequest {
    TitleExchangeRequest {
        bag: TitleBagPosition::Explicit(position(row, slot)),
        actor_slot: TITLE_ACTOR_SLOT,
        expected_worn: worn(row),
        count: 1,
    }
}
fn evidence(row: &VersionedCharacter, slot: u16) -> TrustedTitleRecordProjection {
    // Our own fixture has no external records or skill switch references; never infer from V4 absence.
    TrustedTitleRecordProjection {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        bag: position(row, slot),
        worn: worn(row),
        equipment_records: TitleRecordEvidence::ConfirmedAbsent,
        skill_switch_records: TitleRecordEvidence::ConfirmedAbsent,
    }
}
fn do_move(
    store: &impl CharacterNativeBagRepository,
    row: &VersionedCharacter,
    a: u16,
    b: u16,
    q: u32,
) -> Result<dof100_storage::NativeMoveReceipt, E> {
    NativeMoveService::new(store).move_trusted(
        row.state.owner(),
        version(row),
        move_context(row),
        move_request(row, a, b, q),
    )
}
fn do_wear(
    store: &impl CharacterNativeWearRepository,
    rules: &InventoryRules,
    row: &VersionedCharacter,
    slot: u16,
) -> Result<dof100_storage::TitleExchangeReceipt, E> {
    NativeWearService::new(store, rules).exchange_original_trusted(
        row.state.owner(),
        version(row),
        wear_context(row),
        wear_request(row, slot),
        Some(evidence(row, slot)),
    )
}
fn assert_conserved(row: &VersionedCharacter) {
    let initial = role(row.state.id().get());
    assert_eq!(row.state.gold(), initial.gold());
    assert_eq!(row.state.fatigue(), initial.fatigue());
    assert_eq!(row.state.quests(), initial.quests());
    let bag = row.state.native_bag().unwrap();
    let wear = row.state.native_wear().unwrap();
    bag.verify_inventory(row.state.inventory()).unwrap();
    wear.verify_bag(bag).unwrap();
    assert_eq!(bag.next_instance(), nz(4));
    assert_eq!(bag.locked_slots().collect::<Vec<_>>(), vec![11]);
    assert_eq!(row.state.inventory().quantity(item(1106)), 7);
    assert_eq!(
        row.state.inventory().quantity(item(TITLE_ITEM)) + u64::from(wear.title().is_some()),
        3
    );
    let mut all: Vec<_> = bag
        .equipment_instances()
        .map(|i| i.id)
        .chain(wear.title().map(|t| t.instance))
        .collect();
    all.sort();
    assert_eq!(all, vec![nz(1), nz(2), nz(3)]);
}

#[test]
fn synthetic_fixture_has_exact_native_service_rules_without_database() {
    let rules = rules();
    let store = MemoryCharacterRepository::default();
    let row = store.create(role(6000)).unwrap();
    let moved = do_move(&store, &row, 9, 10, 1).unwrap().character;
    let split = do_move(&store, &moved, 65, 66, 2).unwrap().character;
    assert_eq!(slot(&split, 9).unwrap().instance, Some(nz(2)));
    assert_eq!(slot(&split, 66).unwrap().quantity, 2);
    assert_conserved(&split);
    let row = store.create(role(7000)).unwrap();
    assert_eq!(do_wear(&store, &rules, &row, 11), Err(E::ItemLocked));
    let swapped = do_wear(&store, &rules, &row, 9).unwrap().character;
    let auto = TitleExchangeRequest {
        bag: TitleBagPosition::AutoUnequip,
        actor_slot: TITLE_ACTOR_SLOT,
        expected_worn: worn(&swapped),
        count: 1,
    };
    let out = NativeWearService::new(&store, &rules)
        .exchange_original_trusted(
            owner(201),
            version(&swapped),
            wear_context(&swapped),
            auto,
            Some(evidence(&swapped, 12)),
        )
        .unwrap();
    assert_eq!(out.outcome.bag.slot, 12);
    assert_eq!(worn(&out.character), None);
    assert_conserved(&out.character);
}
#[test]
#[ignore = "requires fresh authorized synthetic v1 fixture dedicated to native bag/title service tests"]
fn mysql84_v1_native_services_atomic_contract() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let initial = store.create(role(6000)).unwrap();
    let svc = NativeMoveService::new(&store);
    assert_eq!(
        svc.move_trusted(
            owner(202),
            version(&initial),
            move_context(&initial),
            move_request(&initial, 9, 10, 1)
        ),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(do_move(&store, &initial, 9, 11, 1), Err(E::ItemLocked));
    let mut forged = move_request(&initial, 9, 10, 1);
    forged.destination.identity = forged.source.identity;
    assert_eq!(
        svc.move_trusted(
            owner(201),
            version(&initial),
            move_context(&initial),
            forged
        ),
        Err(E::Conflict)
    );
    assert_eq!(read(&other, &initial), initial);
    let moved = do_move(&store, &initial, 9, 10, 1).unwrap();
    let r = read(&other, &initial);
    assert_eq!(moved.character, r);
    assert_eq!(
        (
            r.revision,
            slot(&r, 9).unwrap().instance,
            slot(&r, 10).unwrap().instance
        ),
        (1, Some(nz(2)), Some(nz(1)))
    );
    assert_eq!(worn(&r), Some(title(3)));
    assert_eq!(do_move(&store, &initial, 9, 10, 1), Err(E::Conflict));
    let split = do_move(&store, &r, 65, 66, 2).unwrap().character;
    assert_eq!(
        (
            split.revision,
            slot(&split, 65).unwrap().quantity,
            slot(&split, 66).unwrap().quantity
        ),
        (2, 5, 2)
    );
    assert_eq!(read(&other, &initial), split);
    assert_conserved(&split);

    let initial = store.create(role(7000)).unwrap();
    let svc = NativeWearService::new(&store, &rules);
    assert_eq!(
        svc.exchange_original_trusted(
            owner(201),
            version(&initial),
            wear_context(&initial),
            wear_request(&initial, 9),
            None
        ),
        Err(E::EligibilityRequired)
    );
    let mut unknown = evidence(&initial, 9);
    unknown.equipment_records = TitleRecordEvidence::Unknown;
    assert_eq!(
        svc.exchange_original_trusted(
            owner(201),
            version(&initial),
            wear_context(&initial),
            wear_request(&initial, 9),
            Some(unknown)
        ),
        Err(E::EligibilityRequired)
    );
    assert_eq!(
        svc.exchange_original_trusted(
            owner(202),
            version(&initial),
            wear_context(&initial),
            wear_request(&initial, 9),
            Some(evidence(&initial, 9))
        ),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(do_wear(&store, &rules, &initial, 11), Err(E::ItemLocked));
    assert_eq!(read(&other, &initial), initial);

    let swapped = do_wear(&store, &rules, &initial, 9).unwrap();
    let r = read(&other, &initial);
    assert_eq!(swapped.character, r);
    assert_eq!(swapped.outcome.worn, Some(title(1)));
    assert_eq!(
        (r.revision, worn(&r), slot(&r, 9).unwrap().instance),
        (1, Some(title(1)), Some(nz(3)))
    );
    assert_eq!(do_wear(&store, &rules, &initial, 9), Err(E::Conflict));
    let auto = TitleExchangeRequest {
        bag: TitleBagPosition::AutoUnequip,
        actor_slot: TITLE_ACTOR_SLOT,
        expected_worn: worn(&r),
        count: 1,
    };
    let out = svc
        .exchange_original_trusted(
            owner(201),
            version(&r),
            wear_context(&r),
            auto,
            Some(evidence(&r, 12)),
        )
        .unwrap();
    assert_eq!(out.outcome.bag.slot, 12);
    assert_eq!(out.character.revision, 2);
    assert_eq!(worn(&out.character), None);
    assert_eq!(slot(&out.character, 12).unwrap().instance, Some(nz(1)));
    assert_eq!(read(&other, &initial), out.character);
    assert_conserved(&out.character);

    let initial = store.create(role(8000)).unwrap();
    let gate = Barrier::new(2);
    let (moved, worn_result) = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            do_move(&store, &initial, 9, 10, 1)
        });
        let b = s.spawn(|| {
            gate.wait();
            do_wear(&other, &rules, &initial, 9)
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    let observed = read(&other, &initial);
    match (moved, worn_result) {
        (Ok(m), Err(E::Conflict)) => {
            assert_eq!(m.character, observed);
            assert_eq!(slot(&observed, 9).unwrap().instance, Some(nz(2)));
            assert_eq!(worn(&observed), Some(title(3)));
        }
        (Err(E::Conflict), Ok(w)) => {
            assert_eq!(w.character, observed);
            assert_eq!(slot(&observed, 9).unwrap().instance, Some(nz(3)));
            assert_eq!(worn(&observed), Some(title(1)));
        }
        unexpected => panic!("unexpected concurrent native result {unexpected:?}"),
    }
    assert_eq!(observed.revision, 1);
    assert_conserved(&observed);

    let rejected = store.create(role(6900)).unwrap();
    assert_eq!(do_move(&store, &rejected, 9, 10, 1), Err(E::Unavailable));
    assert_eq!(read(&other, &rejected), rejected);
    let rejected = store.create(role(7900)).unwrap();
    assert_eq!(do_wear(&store, &rules, &rejected, 9), Err(E::Unavailable));
    assert_eq!(read(&other, &rejected), rejected);

    let unknown = store
        .create(Character::new(id(8999), owner(201), "legacy".into()).unwrap())
        .unwrap();
    let request = NativeMoveRequest {
        source: ExpectedNativeSlot {
            slot: 9,
            identity: None,
        },
        destination: ExpectedNativeSlot {
            slot: 10,
            identity: None,
        },
        quantity: 0,
    };
    assert_eq!(
        NativeMoveService::new(&store).move_trusted(
            owner(201),
            version(&unknown),
            move_context(&unknown),
            request
        ),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &unknown), unknown);
    // Same actual schema/driver/fixture; new sort role IDs do not overlap prior cases.
    let initial = store.create(sort_role(8600, false)).unwrap();
    let sorted = sort_original(&store, &initial, SORT_POTIONS).unwrap();
    assert_eq!(sorted.character().revision, 1);
    assert_eq!(
        sorted
            .moves()
            .iter()
            .map(|m| (m.before.slot, m.destination))
            .collect::<Vec<_>>(),
        vec![(70, 66), (104, 68), (72, 69)]
    );
    assert_eq!(read(&other, &initial), *sorted.character());
    assert_eq!(slot(sorted.character(), 66).unwrap().quantity, 3);
    assert_eq!(slot(sorted.character(), 68).unwrap().quantity, 7);
    assert_eq!(slot(sorted.character(), 67), slot(&initial, 67));
    assert_eq!(slot(sorted.character(), 3), slot(&initial, 3));
    assert_eq!(
        sort_original(&other, &initial, SORT_POTIONS),
        Err(E::Conflict)
    );
    assert!(
        !sort_original(&other, sorted.character(), SORT_POTIONS)
            .unwrap()
            .changed()
    );
    let materials = sort_original(&other, sorted.character(), SORT_MATERIALS).unwrap();
    assert_eq!(materials.character().revision, 2);
    assert_eq!(materials.moves().len(), 1);
    assert_eq!(slot(materials.character(), 122).unwrap().quantity, 9);
    assert_eq!(read(&store, &initial), *materials.character());
    assert_sort_conserved(materials.character());

    let duplicate = store.create(sort_role(8601, true)).unwrap();
    assert_eq!(
        sort_original(&store, &duplicate, SORT_MATERIALS),
        Err(E::InvalidCommand)
    );
    assert_eq!(read(&other, &duplicate), duplicate);
    // 900 is already in the v1 fixture's update-rejection trigger; unused by this isolated stage.
    let rejected = store.create(sort_role(900, false)).unwrap();
    assert_eq!(
        sort_original(&store, &rejected, SORT_POTIONS),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &rejected), rejected);
    let raced = store.create(sort_role(8602, false)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            sort_original(&store, &raced, SORT_POTIONS)
        });
        let b = s.spawn(|| {
            gate.wait();
            sort_original(&other, &raced, SORT_MATERIALS)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let actual = read(&other, &raced);
    assert_eq!(actual.revision, 1);
    assert_eq!(
        results
            .into_iter()
            .find_map(Result::ok)
            .unwrap()
            .character(),
        &actual
    );
    assert_sort_conserved(&actual);
    // The original C# oracle verified these exact four templates as plain/free/cap1000/tab121.
    for (offset, template) in NATIVE_SORT_MERGE_MATERIALS.into_iter().enumerate() {
        let (first, second) = if offset % 2 == 0 { (6, 24) } else { (998, 5) };
        let initial = store
            .create(merge_role(8700 + offset as u64, template, first, second))
            .unwrap();
        assert_eq!(
            sort_original(&store, &initial, SORT_MATERIALS),
            Err(E::InvalidCommand)
        );
        let result = merge_original(&store, &initial).unwrap();
        assert!(result.merged() && result.changed());
        assert_material_merge(result.character(), template, first, second);
        assert_eq!(read(&other, &initial), *result.character());
        assert_eq!(merge_original(&other, &initial), Err(E::Conflict));
        assert!(
            !merge_original(&other, result.character())
                .unwrap()
                .changed()
        );
    }
    // ID1900 has the unchanged existing isolated fixture's UPDATE rejection, unused by this stage.
    let rejected = store.create(merge_role(1900, 2680313, 6, 24)).unwrap();
    assert_eq!(merge_original(&store, &rejected), Err(E::Unavailable));
    assert_eq!(read(&other, &rejected), rejected);
    let raced = store.create(merge_role(8704, 2680314, 998, 5)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            merge_original(&store, &raced)
        });
        let b = s.spawn(|| {
            gate.wait();
            merge_original(&other, &raced)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let actual = read(&other, &raced);
    assert_eq!(
        results
            .into_iter()
            .find_map(Result::ok)
            .unwrap()
            .character(),
        &actual
    );
    assert_material_merge(&actual, 2680314, 998, 5);
    // Separate C19 count0 drag roles; reuse the already-rejected row only for a second
    // atomic failure assertion, never create another role or alter the existing trigger.
    for (offset, template) in NATIVE_SORT_MERGE_MATERIALS.into_iter().enumerate() {
        let (initial, expected, amount) = if offset % 2 == 0 {
            ((6, 24), (0, 30), 6)
        } else {
            ((5, 998), (3, 1000), 2)
        };
        let row = store
            .create(merge_role(
                8800 + offset as u64,
                template,
                initial.0,
                initial.1,
            ))
            .unwrap();
        let result = drag_original(&store, &row).unwrap();
        assert!(result.merged());
        assert_eq!(result.outcome().move_value, amount);
        assert_material_drag(result.character(), template, initial, expected, 1);
        assert_eq!(read(&other, &row), *result.character());
        assert_eq!(drag_original(&other, &row), Err(E::Conflict));
        if expected.0 == 0 {
            assert_eq!(drag_original(&other, result.character()), Err(E::Conflict));
        } else {
            let full = drag_original(&other, result.character()).unwrap();
            assert!(!full.merged());
            assert_eq!(full.outcome().move_value, 0);
            assert_material_drag(full.character(), template, initial, (1000, 3), 2);
            assert_eq!(read(&store, &row), *full.character());
        }
    }
    let blocked = store.load(owner(204), id(1900)).unwrap();
    assert_eq!(
        blocked,
        VersionedCharacter {
            state: merge_role(1900, 2680313, 6, 24),
            revision: 0
        }
    );
    assert_eq!(drag_original(&store, &blocked), Err(E::Unavailable));
    assert_eq!(read(&other, &blocked), blocked);
    let raced = store.create(merge_role(8804, 2680314, 6, 24)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            drag_original(&store, &raced)
        });
        let b = s.spawn(|| {
            gate.wait();
            drag_original(&other, &raced)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let actual = read(&other, &raced);
    assert_eq!(
        results
            .into_iter()
            .find_map(Result::ok)
            .unwrap()
            .character(),
        &actual
    );
    assert_material_drag(&actual, 2680314, (6, 24), (0, 30), 1);
    println!("MYSQL84_V1_NATIVE_SERVICES_CONTRACT_PASS");
}
#[test]
#[ignore = "requires actual restart of the same dedicated native-service v1 fixture"]
fn mysql84_v1_native_services_restart_persistence() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let r = store.load(owner(201), id(6000)).unwrap();
    assert_eq!(
        (
            r.revision,
            slot(&r, 9).unwrap().instance,
            slot(&r, 10).unwrap().instance
        ),
        (2, Some(nz(2)), Some(nz(1)))
    );
    assert_eq!(
        (
            slot(&r, 65).unwrap().quantity,
            slot(&r, 66).unwrap().quantity
        ),
        (5, 2)
    );
    assert_eq!(worn(&r), Some(title(3)));
    assert_conserved(&r);
    let r = store.load(owner(201), id(7000)).unwrap();
    assert_eq!(
        (
            r.revision,
            worn(&r),
            slot(&r, 9).unwrap().instance,
            slot(&r, 12).unwrap().instance
        ),
        (2, None, Some(nz(3)), Some(nz(1)))
    );
    assert_conserved(&r);
    let r = store.load(owner(201), id(8000)).unwrap();
    assert_eq!(r.revision, 1);
    assert!(
        (slot(&r, 9).unwrap().instance == Some(nz(2)) && worn(&r) == Some(title(3)))
            || (slot(&r, 9).unwrap().instance == Some(nz(3)) && worn(&r) == Some(title(1)))
    );
    assert_conserved(&r);
    for n in [6900, 7900] {
        let r = store.load(owner(201), id(n)).unwrap();
        assert_eq!(
            r,
            VersionedCharacter {
                state: role(n),
                revision: 0
            }
        );
    }
    let row = store.load(owner(201), id(7000)).unwrap();
    let old = VersionedCharacter {
        state: role(7000),
        revision: 0,
    };
    assert_eq!(do_wear(&store, &rules, &old, 9), Err(E::Conflict));
    assert_eq!(read(&store, &row), row);
    let sorted = store.load(owner(203), id(8600)).unwrap();
    assert_eq!(sorted.revision, 2);
    assert_eq!(slot(&sorted, 66).unwrap().quantity, 3);
    assert_eq!(slot(&sorted, 68).unwrap().quantity, 7);
    assert_eq!(slot(&sorted, 122).unwrap().quantity, 9);
    assert!(
        !sort_original(&store, &sorted, SORT_POTIONS)
            .unwrap()
            .changed()
    );
    assert!(
        !sort_original(&store, &sorted, SORT_MATERIALS)
            .unwrap()
            .changed()
    );
    assert_eq!(read(&store, &sorted), sorted);
    assert_sort_conserved(&sorted);
    for (n, duplicate) in [(8601, true), (900, false)] {
        assert_eq!(
            store.load(owner(203), id(n)).unwrap(),
            VersionedCharacter {
                state: sort_role(n, duplicate),
                revision: 0
            }
        );
    }
    let raced = store.load(owner(203), id(8602)).unwrap();
    assert_eq!(raced.revision, 1);
    assert!(slot(&raced, 66).is_some() ^ slot(&raced, 122).is_some());
    assert_sort_conserved(&raced);
    for (offset, template) in NATIVE_SORT_MERGE_MATERIALS.into_iter().enumerate() {
        let (first, second) = if offset % 2 == 0 { (6, 24) } else { (998, 5) };
        let row = store.load(owner(204), id(8700 + offset as u64)).unwrap();
        assert_material_merge(&row, template, first, second);
        assert!(!merge_original(&store, &row).unwrap().changed());
        assert_eq!(read(&store, &row), row);
    }
    assert_eq!(
        store.load(owner(204), id(1900)).unwrap(),
        VersionedCharacter {
            state: merge_role(1900, 2680313, 6, 24),
            revision: 0
        }
    );
    assert_material_merge(&store.load(owner(204), id(8704)).unwrap(), 2680314, 998, 5);
    for (offset, template) in NATIVE_SORT_MERGE_MATERIALS.into_iter().enumerate() {
        let row = store.load(owner(204), id(8800 + offset as u64)).unwrap();
        if offset % 2 == 0 {
            assert_material_drag(&row, template, (6, 24), (0, 30), 1);
            assert_eq!(drag_original(&store, &row), Err(E::Conflict));
            assert_eq!(read(&store, &row), row);
        } else {
            assert_material_drag(&row, template, (5, 998), (1000, 3), 2);
        }
    }
    assert_eq!(
        store.load(owner(204), id(1900)).unwrap(),
        VersionedCharacter {
            state: merge_role(1900, 2680313, 6, 24),
            revision: 0
        }
    );
    assert_material_drag(
        &store.load(owner(204), id(8804)).unwrap(),
        2680314,
        (6, 24),
        (0, 30),
        1,
    );
    println!("MYSQL84_V1_NATIVE_SERVICES_RESTART_PASS");
}
