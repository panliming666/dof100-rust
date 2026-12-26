use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, Inventory, InventoryError,
    InventoryRules, ItemChange, ItemId, NativeBagError, NativeBagState, NativeBagView, NativeStack,
    Product, ProductCatalog, ProductId, PurchaseError, PurchaseLine, QuestCatalog, QuestDefinition,
    QuestError, QuestId, QuestSignal, QuestStep, SeriaOffer, SeriaRoom, VerifiedQuestEvent,
};
#[cfg(unix)]
use dof100_domain::{FatigueDay, FatigueState};
use dof100_server::{ErrorCode, SeriaShopContext, SeriaShopService};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    NativeBagTransactionError, StoreError, VersionedCharacter,
};
use std::{
    collections::BTreeMap,
    num::NonZeroU64,
    sync::{Arc, Barrier},
    thread,
};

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
fn stack(slot: u16, n: u32, qty: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity: qty,
    }
}
fn rules(cap: u32) -> InventoryRules {
    InventoryRules::new(
        cap,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit))
            .chain([(item(3037), i32::MAX as u64)]),
    )
    .unwrap()
}
fn bag(
    stacks: Vec<NativeStack>,
    locks: Vec<u16>,
    instances: Vec<EquipmentInstance>,
    next: u64,
) -> Result<NativeBagState, NativeBagError> {
    NativeBagState::restore(0, stacks, locks, instances, nz(next))
}
fn state(n: u64, who: u64, gold: u64, stacks: &[NativeStack], rules: &InventoryRules) -> Character {
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for s in stacks {
        *counts.entry(s.item).or_default() += s.quantity;
    }
    Character::restore_with_inventory(
        id(n),
        owner(who),
        format!("原生{n}"),
        1,
        gold,
        Inventory::from_counts(rules, counts).unwrap(),
    )
    .unwrap()
}
fn k(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(row: &VersionedCharacter) -> SeriaShopContext {
    SeriaShopContext {
        owner: row.state.owner(),
        character: row.state.id(),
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
fn read<R: CharacterRepository>(store: &R, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn quest_catalog() -> QuestCatalog {
    QuestCatalog::new([QuestDefinition {
        id: QuestId::new(1).unwrap(),
        prerequisites: vec![],
        steps: vec![QuestStep {
            signal: QuestSignal::NpcDialogue(nz(1)),
            materials: vec![],
            rewards: vec![(item(1106), 1)],
            reward_gold: 5,
        }],
    }])
    .unwrap()
}

#[test]
fn legacy_none_cannot_be_assumed_or_initialized_with_mismatching_slots() {
    let store = MemoryCharacterRepository::default();
    let rules = rules(128);
    let stacks = vec![stack(367, 3037, 10)];
    let initial = store.create(state(1, 1, 1000, &stacks, &rules)).unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    assert_eq!(
        svc.buy_native_trusted(owner(1), k(&initial), context(&initial), 3033, 1),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(
        store.initialize_native_bag(k(&initial), NativeBagState::empty()),
        Err(NativeBagTransactionError::Domain(
            NativeBagError::QuantityMismatch
        ))
    );
    assert_eq!(read(&store, &initial), initial);
    let native = bag(stacks, vec![363], vec![], 1).unwrap();
    let initialized = store
        .initialize_native_bag(k(&initial), native.clone())
        .unwrap();
    assert_eq!(initialized.state.native_bag(), Some(&native));
    assert_eq!(initialized.revision, 1);
    assert_eq!(
        store.initialize_native_bag(k(&initialized), native),
        Err(NativeBagTransactionError::Domain(
            NativeBagError::AlreadyInitialized
        ))
    );
    assert_eq!(
        store.save(initialized.revision, initial.state),
        Err(StoreError::NativeStateWouldBeLost)
    );
}

#[test]
fn native_slots_validate_types_quantity_locks_and_unique_equipment_ids() {
    for (stacks, locks, instances, next, error) in [
        (
            vec![stack(121, 3037, 1)],
            vec![],
            vec![],
            1,
            NativeBagError::InvalidSlot,
        ),
        (
            vec![stack(65, 2680313, 1)],
            vec![],
            vec![],
            1,
            NativeBagError::InvalidSlot,
        ),
        (
            vec![stack(121, 2680313, 1001)],
            vec![],
            vec![],
            1,
            NativeBagError::InvalidQuantity,
        ),
        (
            vec![stack(65, 123, 1)],
            vec![],
            vec![],
            1,
            NativeBagError::UnsupportedItem,
        ),
        (
            vec![stack(65, 1106, 1), stack(65, 1107, 1)],
            vec![],
            vec![],
            1,
            NativeBagError::DuplicateSlot,
        ),
        (
            vec![],
            vec![65, 65],
            vec![],
            1,
            NativeBagError::DuplicateLock,
        ),
        (vec![], vec![200], vec![], 1, NativeBagError::InvalidSlot),
        (
            vec![stack(9, 400330062, 1)],
            vec![],
            vec![],
            1,
            NativeBagError::InvalidInstance,
        ),
        (
            vec![stack(9, 400330062, 1), stack(10, 400330062, 1)],
            vec![],
            vec![
                EquipmentInstance { slot: 9, id: nz(1) },
                EquipmentInstance {
                    slot: 10,
                    id: nz(1),
                },
            ],
            2,
            NativeBagError::InvalidInstance,
        ),
        (
            vec![stack(9, 400330062, 1)],
            vec![],
            vec![EquipmentInstance { slot: 9, id: nz(2) }],
            2,
            NativeBagError::InvalidInstance,
        ),
        (
            vec![stack(9, 400330062, 2)],
            vec![],
            vec![EquipmentInstance { slot: 9, id: nz(1) }],
            2,
            NativeBagError::InvalidQuantity,
        ),
    ] {
        assert_eq!(bag(stacks, locks, instances, next), Err(error));
    }
}

#[test]
fn stored_locks_cannot_be_overridden_by_external_view_and_cubes_conserve_quantity() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let stacks = vec![stack(367, 3037, 10)];
    let initial = store.create(state(1, 1, 1000, &stacks, &rules)).unwrap();
    let initialized = store
        .initialize_native_bag(
            k(&initial),
            bag(stacks.clone(), vec![363], vec![], 1).unwrap(),
        )
        .unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    let fake = NativeBagView::new(owner(1), id(1), initialized.revision, 0, stacks, []).unwrap();
    assert_eq!(
        svc.buy_trusted(
            owner(1),
            k(&initialized),
            context(&initialized),
            &fake,
            3033,
            1
        ),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        svc.buy_native_trusted(owner(1), k(&initialized), context(&initialized), 3033, 1),
        Err(ErrorCode::ItemLocked)
    );
    assert_eq!(read(&store, &initialized), initialized);
    let unlocked = store
        .set_native_slot_lock(k(&initialized), 363, false)
        .unwrap();
    assert_eq!(
        store.set_native_slot_lock(k(&initialized), 363, true),
        Err(NativeBagTransactionError::Store(
            StoreError::RevisionConflict
        ))
    );
    let paid = svc
        .buy_native_trusted(owner(1), k(&unlocked), context(&unlocked), 3033, 1)
        .unwrap();
    assert_eq!(
        paid.character.state.native_bag().unwrap().stacks(),
        &[stack(367, 3037, 5), stack(363, 3033, 1)]
    );
    assert_eq!(
        (
            paid.character.state.inventory().quantity(item(3037)),
            paid.character.state.inventory().quantity(item(3033)),
            paid.character.state.gold()
        ),
        (5, 1, 1000)
    );
    assert_eq!(
        svc.buy_native_trusted(
            owner(2),
            k(&paid.character),
            context(&paid.character),
            3033,
            1
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
}

#[test]
fn separate_title_instances_allocated_monotonically_and_overflow_rolls_back() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let initial = store.create(state(1, 1, 10, &[], &rules)).unwrap();
    let init = store
        .initialize_native_bag(k(&initial), NativeBagState::empty())
        .unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    let a = svc
        .buy_native_trusted(owner(1), k(&init), context(&init), 400330062, 1)
        .unwrap()
        .character;
    let b = svc
        .buy_native_trusted(owner(1), k(&a), context(&a), 400330062, 1)
        .unwrap()
        .character;
    let native = b.state.native_bag().unwrap();
    assert_eq!(
        native.equipment_instances().collect::<Vec<_>>(),
        vec![
            EquipmentInstance { slot: 9, id: nz(1) },
            EquipmentInstance {
                slot: 10,
                id: nz(2)
            }
        ]
    );
    assert_eq!(native.next_instance(), nz(3));
    assert_eq!(
        (
            b.state.gold(),
            b.state.inventory().quantity(item(400330062))
        ),
        (8, 2)
    );
    let other = store.create(state(2, 1, 10, &[], &rules)).unwrap();
    let exhausted = store
        .initialize_native_bag(k(&other), bag(vec![], vec![], vec![], u64::MAX).unwrap())
        .unwrap();
    assert_eq!(
        svc.buy_native_trusted(owner(1), k(&exhausted), context(&exhausted), 400330062, 1),
        Err(ErrorCode::Overflow)
    );
    assert_eq!(read(&store, &exhausted), exhausted);
}

#[test]
fn generic_quantity_mutations_fail_closed_without_partial_assets_or_quest_changes() {
    let rules = rules(128);
    let mut character = state(1, 1, 1000, &[], &rules);
    let quest = quest_catalog();
    character
        .start_quest(&quest, QuestId::new(1).unwrap())
        .unwrap();
    character
        .initialize_native_bag(NativeBagState::empty())
        .unwrap();
    let before = character.clone();
    assert_eq!(
        character.apply_inventory_batch(
            &rules,
            &[ItemChange::Grant {
                item: item(1106),
                quantity: 1
            }]
        ),
        Err(InventoryError::NativeSlotStateRequired)
    );
    let pid = ProductId::new(1).unwrap();
    let products = ProductCatalog::new([Product {
        id: pid,
        item: item(1106),
        gold_per_unit: 1,
        items_per_unit: 1,
    }])
    .unwrap();
    assert_eq!(
        character.purchase(
            &products,
            &rules,
            &[PurchaseLine {
                product: pid,
                units: 1
            }]
        ),
        Err(PurchaseError::Inventory(
            InventoryError::NativeSlotStateRequired
        ))
    );
    assert_eq!(
        character.advance_quest(
            &quest,
            &rules,
            QuestId::new(1).unwrap(),
            0,
            VerifiedQuestEvent {
                id: nz(1),
                signal: QuestSignal::NpcDialogue(nz(1))
            }
        ),
        Err(QuestError::Inventory(
            InventoryError::NativeSlotStateRequired
        ))
    );
    assert_eq!(character, before);
}

#[test]
fn full_native_equipment_tab_and_insufficient_aggregate_capacity_fail_closed() {
    let rules = rules(128);
    let store = MemoryCharacterRepository::default();
    let stacks: Vec<_> = (9..=40).map(|s| stack(s, 400330062, 1)).collect();
    let instances: Vec<_> = (9..=40)
        .map(|s| EquipmentInstance {
            slot: s,
            id: nz(u64::from(s)),
        })
        .collect();
    let initial = store.create(state(1, 1, 1000, &stacks, &rules)).unwrap();
    let initialized = store
        .initialize_native_bag(k(&initial), bag(stacks, vec![], instances, 41).unwrap())
        .unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    assert_eq!(
        svc.buy_native_trusted(
            owner(1),
            k(&initialized),
            context(&initialized),
            400330062,
            1
        ),
        Err(ErrorCode::CapacityExceeded)
    );
    assert_eq!(read(&store, &initialized), initialized);
    let limited = crate::rules(0);
    let initial = store.create(state(2, 1, 1000, &[], &limited)).unwrap();
    let initialized = store
        .initialize_native_bag(k(&initial), NativeBagState::empty())
        .unwrap();
    let svc = SeriaShopService::new(&store, &limited);
    assert_eq!(
        svc.buy_native_trusted(
            owner(1),
            k(&initialized),
            context(&initialized),
            400330062,
            1
        ),
        Err(ErrorCode::CapacityExceeded)
    );
    assert_eq!(read(&store, &initialized), initialized);
}

#[test]
fn concurrent_native_purchase_from_same_revision_commits_one_instance() {
    let rules = rules(128);
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store.create(state(1, 1, 10, &[], &rules)).unwrap();
    let init = store
        .initialize_native_bag(k(&initial), NativeBagState::empty())
        .unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            let init = init.clone();
            thread::spawn(move || {
                let rules = crate::rules(128);
                let svc = SeriaShopService::new(&*store, &rules);
                barrier.wait();
                svc.buy_native_trusted(owner(1), k(&init), context(&init), 400330062, 1)
            })
        })
        .collect();
    barrier.wait();
    let outcomes: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let saved = read(&*store, &init);
    assert_eq!(
        (
            saved.revision,
            saved.state.gold(),
            saved.state.inventory().quantity(item(400330062))
        ),
        (2, 9, 1)
    );
    assert_eq!(
        saved
            .state
            .native_bag()
            .unwrap()
            .equipment_instances()
            .count(),
        1
    );
}

#[cfg(unix)]
#[test]
fn v3_file_close_reopen_preserves_slots_locks_instances_fatigue_and_quest_and_rollback() {
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-native-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules(128);
    let quests = quest_catalog();
    let codec = || SnapshotCodec::new(nz(1), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let stacks = vec![stack(367, 3037, 10)];
    let mut initial = state(1, 1, 1000, &stacks, &rules);
    initial
        .initialize_fatigue(
            FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
        )
        .unwrap();
    initial
        .start_quest(&quests, QuestId::new(1).unwrap())
        .unwrap();
    initial
        .advance_quest(
            &quests,
            &rules,
            QuestId::new(1).unwrap(),
            0,
            VerifiedQuestEvent {
                id: nz(6),
                signal: QuestSignal::NpcDialogue(nz(1)),
            },
        )
        .unwrap();
    let mut stacks = stacks;
    stacks.push(stack(65, 1106, 1));
    let initial = store.create(initial).unwrap();
    let init = store
        .initialize_native_bag(k(&initial), bag(stacks, vec![364], vec![], 1).unwrap())
        .unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    let bought = svc
        .buy_native_trusted(owner(1), k(&init), context(&init), 400330062, 1)
        .unwrap()
        .character;
    let bought = svc
        .buy_native_trusted(owner(1), k(&bought), context(&bought), 3033, 1)
        .unwrap()
        .character;
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(
        svc.buy_native_trusted(owner(1), k(&bought), context(&bought), 400330062, 1),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&store, &bought), bought);
    fs::remove_file(path.join("characters.pending")).unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(read(&reopened, &bought), bought);
    let native = bought.state.native_bag().unwrap();
    assert_eq!(native.locked_slots().collect::<Vec<_>>(), vec![364]);
    assert_eq!(
        native.equipment_instances().collect::<Vec<_>>(),
        vec![EquipmentInstance { slot: 9, id: nz(1) }]
    );
    assert_eq!(native.next_instance(), nz(2));
    assert_eq!(bought.state.fatigue(), init.state.fatigue());
    assert_eq!(bought.state.quests(), init.state.quests());
    let svc = SeriaShopService::new(&reopened, &rules);
    let resumed = svc
        .buy_native_trusted(owner(1), k(&bought), context(&bought), 400330062, 1)
        .unwrap()
        .character;
    assert_eq!(
        resumed
            .state
            .native_bag()
            .unwrap()
            .equipment_instances()
            .collect::<Vec<_>>(),
        vec![
            EquipmentInstance { slot: 9, id: nz(1) },
            EquipmentInstance {
                slot: 10,
                id: nz(2)
            }
        ]
    );
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
