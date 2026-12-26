use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryError, InventoryRules, ItemChange, ItemId, NativeBagState, NativeMoveRequest,
    NativeSlotIdentity, NativeStack, SeriaOffer,
};
#[cfg(unix)]
use dof100_domain::{
    FatigueDay, FatigueState, QuestCatalog, QuestDefinition, QuestId, QuestSignal, QuestStep,
    VerifiedQuestEvent,
};
use dof100_server::{ErrorCode, NativeMoveContext, NativeMoveService};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    NativeMoveReceipt, VersionedCharacter,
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
fn state(
    n: u64,
    who: u64,
    stacks: Vec<NativeStack>,
    locks: Vec<u16>,
    instances: Vec<EquipmentInstance>,
    next: u64,
    extra: u16,
) -> Character {
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for s in &stacks {
        *counts.entry(s.item).or_default() += s.quantity;
    }
    let mut state = Character::restore_with_inventory(
        id(n),
        owner(who),
        "合成原生".into(),
        1,
        99,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    state
        .initialize_native_bag(
            NativeBagState::restore(extra, stacks, locks, instances, nz(next)).unwrap(),
        )
        .unwrap();
    state
}
fn k(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn ctx(row: &VersionedCharacter) -> NativeMoveContext {
    NativeMoveContext {
        owner: row.state.owner(),
        character: row.state.id(),
    }
}
fn req(row: &VersionedCharacter, first: u16, second: u16, quantity: u32) -> NativeMoveRequest {
    let native = row.state.native_bag().unwrap();
    NativeMoveRequest {
        source: ExpectedNativeSlot {
            slot: first,
            identity: native.slot_identity(first),
        },
        destination: ExpectedNativeSlot {
            slot: second,
            identity: native.slot_identity(second),
        },
        quantity,
    }
}
fn read<R: CharacterRepository>(store: &R, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn do_move<R: CharacterNativeBagRepository>(
    store: &R,
    row: &VersionedCharacter,
    first: u16,
    second: u16,
    quantity: u32,
) -> Result<NativeMoveReceipt, ErrorCode> {
    NativeMoveService::new(store).move_trusted(
        row.state.owner(),
        k(row),
        ctx(row),
        req(row, first, second, quantity),
    )
}
fn slot(row: &VersionedCharacter, slot: u16) -> Option<NativeSlotIdentity> {
    row.state.native_bag().unwrap().slot_identity(slot)
}
fn assert_conserved(before: &VersionedCharacter, after: &VersionedCharacter) {
    assert_eq!(before.state.inventory(), after.state.inventory());
    assert_eq!(before.state.gold(), after.state.gold());
    assert_eq!(before.state.fatigue(), after.state.fatigue());
    assert_eq!(before.state.quests(), after.state.quests());
    let old = before.state.native_bag().unwrap();
    let new = after.state.native_bag().unwrap();
    assert_eq!(old.next_instance(), new.next_instance());
    assert_eq!(
        old.locked_slots().collect::<Vec<_>>(),
        new.locked_slots().collect::<Vec<_>>()
    );
    let mut a: Vec<_> = old.equipment_instances().map(|s| s.id).collect();
    a.sort();
    let mut b: Vec<_> = new.equipment_instances().map(|s| s.id).collect();
    b.sort();
    assert_eq!(a, b);
    new.verify_inventory(after.state.inventory()).unwrap();
}

#[test]
fn count_zero_whole_swap_including_reverse_empty_and_different_items() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            1,
            vec![stack(65, 1106, 7), stack(66, 1107, 3)],
            vec![],
            vec![],
            1,
            0,
        ))
        .unwrap();
    let a = do_move(&store, &initial, 65, 66, 0).unwrap();
    assert_eq!(
        (
            a.outcome.source.identity,
            a.outcome.destination.identity,
            a.outcome.move_value
        ),
        (slot(&initial, 66), slot(&initial, 65), 0)
    );
    assert_conserved(&initial, &a.character);
    let b = do_move(&store, &a.character, 67, 65, 0).unwrap();
    assert_eq!(slot(&b.character, 67), slot(&a.character, 65));
    assert_eq!(slot(&b.character, 65), None);
    let c = do_move(&store, &b.character, 67, 3, 0).unwrap();
    assert_eq!(slot(&c.character, 3), slot(&b.character, 67));
    assert_eq!(slot(&c.character, 67), None);
    assert_conserved(&initial, &c.character);
    assert_eq!(c.character.revision, 3);
}

#[test]
fn positive_quantity_split_merge_deplete_source_and_enforce_stack_limit() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            1,
            vec![stack(121, 2680313, 600), stack(122, 2680313, 399)],
            vec![],
            vec![],
            1,
            0,
        ))
        .unwrap();
    let split = do_move(&store, &initial, 121, 123, 50).unwrap();
    assert_eq!(slot(&split.character, 121).unwrap().quantity, 550);
    assert_eq!(slot(&split.character, 123).unwrap().quantity, 50);
    let merged = do_move(&store, &split.character, 123, 122, 50).unwrap();
    assert_eq!(slot(&merged.character, 123), None);
    assert_eq!(slot(&merged.character, 122).unwrap().quantity, 449);
    assert_conserved(&initial, &merged.character);
    let full = store
        .create(state(
            2,
            1,
            vec![stack(121, 2680313, 2), stack(122, 2680313, 999)],
            vec![],
            vec![],
            1,
            0,
        ))
        .unwrap();
    assert_eq!(
        do_move(&store, &full, 121, 122, 2),
        Err(ErrorCode::CapacityExceeded)
    );
    let capped = do_move(&store, &full, 121, 122, 1).unwrap();
    assert_eq!(slot(&capped.character, 122).unwrap().quantity, 1000);
    assert_conserved(&full, &capped.character);
    assert_eq!(read(&store, &capped.character), capped.character);
}

#[test]
fn equal_template_equipment_swap_preserves_unique_instances_and_quickbar() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            1,
            vec![stack(9, 400330062, 1), stack(10, 400330062, 1)],
            vec![],
            vec![instance(9, 1), instance(10, 2)],
            3,
            0,
        ))
        .unwrap();
    assert_eq!(
        do_move(&store, &initial, 9, 10, 2),
        Err(ErrorCode::InvalidCommand)
    );
    let swapped = do_move(&store, &initial, 9, 10, 1).unwrap();
    assert_eq!(
        (
            slot(&swapped.character, 9).unwrap().instance,
            slot(&swapped.character, 10).unwrap().instance
        ),
        (Some(nz(2)), Some(nz(1)))
    );
    assert_eq!(swapped.outcome.move_value, 0);
    let quick = do_move(&store, &swapped.character, 9, 3, 1).unwrap();
    assert_eq!(slot(&quick.character, 3).unwrap().instance, Some(nz(2)));
    assert_eq!(quick.outcome.move_value, 1);
    let reverse = do_move(&store, &quick.character, 9, 3, 1).unwrap();
    assert_eq!(slot(&reverse.character, 9).unwrap().instance, Some(nz(2)));
    assert_eq!(reverse.outcome.move_value, 0);
    assert_conserved(&initial, &reverse.character);
}

#[test]
fn reject_wrong_identity_locks_same_slot_both_empty_and_wrong_category() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(
            1,
            1,
            vec![
                stack(9, 400330062, 1),
                stack(10, 400330062, 1),
                stack(65, 1106, 3),
                stack(66, 1107, 2),
                stack(367, 3037, 5),
            ],
            vec![11, 66],
            vec![instance(9, 1), instance(10, 2)],
            3,
            0,
        ))
        .unwrap();
    for (a, b, count, error) in [
        (9, 9, 0, ErrorCode::InvalidCommand),
        (12, 13, 0, ErrorCode::InvalidCommand),
        (9, 11, 0, ErrorCode::ItemLocked),
        (66, 67, 0, ErrorCode::ItemLocked),
        (9, 65, 0, ErrorCode::InvalidCommand),
        (367, 366, 0, ErrorCode::InvalidCommand),
        (65, 97, 0, ErrorCode::InvalidCommand),
        (67, 65, 1, ErrorCode::InvalidCommand),
        (65, 67, 4, ErrorCode::InvalidCommand),
    ] {
        assert_eq!(do_move(&store, &initial, a, b, count), Err(error));
    }
    let svc = NativeMoveService::new(&store);
    let mut stale = req(&initial, 9, 10, 0);
    stale.destination.identity = Some(NativeSlotIdentity {
        item: item(400330062),
        quantity: 1,
        instance: Some(nz(1)),
    });
    assert_eq!(
        svc.move_trusted(owner(1), k(&initial), ctx(&initial), stale),
        Err(ErrorCode::Conflict)
    );
    let wrong_qty = NativeMoveRequest {
        source: ExpectedNativeSlot {
            slot: 65,
            identity: Some(NativeSlotIdentity {
                item: item(1106),
                quantity: 4,
                instance: None,
            }),
        },
        ..req(&initial, 65, 67, 1)
    };
    assert_eq!(
        svc.move_trusted(owner(1), k(&initial), ctx(&initial), wrong_qty),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&store, &initial), initial);
    let distinct = store
        .create(state(
            2,
            1,
            vec![stack(65, 1106, 1), stack(66, 1107, 1)],
            vec![],
            vec![],
            1,
            0,
        ))
        .unwrap();
    assert_eq!(
        do_move(&store, &distinct, 65, 66, 1),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(read(&store, &distinct), distinct);
}

#[test]
fn expansion_allowed_and_cross_context_or_legacy_none_denied() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(1, 1, vec![stack(65, 1106, 3)], vec![], vec![], 1, 8))
        .unwrap();
    let result = do_move(&store, &initial, 65, 104, 0).unwrap();
    assert_eq!(slot(&result.character, 104).unwrap().item, item(1106));
    assert_eq!(
        do_move(&store, &result.character, 104, 105, 0),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        NativeMoveService::new(&store).move_trusted(
            owner(2),
            k(&result.character),
            ctx(&result.character),
            req(&result.character, 104, 65, 0)
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    let other = store
        .create(Character::new(id(2), owner(1), "旧角色".into()).unwrap())
        .unwrap();
    let empty = NativeMoveRequest {
        source: ExpectedNativeSlot {
            slot: 65,
            identity: None,
        },
        destination: ExpectedNativeSlot {
            slot: 66,
            identity: None,
        },
        quantity: 0,
    };
    assert_eq!(
        NativeMoveService::new(&store).move_trusted(owner(1), k(&other), ctx(&other), empty),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&store, &other), other);
}

#[test]
fn concurrent_same_version_moves_have_exactly_one_commit_and_replay_conflicts() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store
        .create(state(
            1,
            1,
            vec![stack(9, 400330062, 1)],
            vec![],
            vec![instance(9, 1)],
            2,
            0,
        ))
        .unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = [10, 11]
        .into_iter()
        .map(|to| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            let row = initial.clone();
            thread::spawn(move || {
                barrier.wait();
                do_move(&*store, &row, 9, to, 1)
            })
        })
        .collect();
    barrier.wait();
    let results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let saved = read(&*store, &initial);
    assert_eq!(saved.revision, 1);
    assert_conserved(&initial, &saved);
    assert_eq!(
        do_move(&*store, &initial, 9, 10, 1),
        Err(ErrorCode::Conflict)
    );
}

#[test]
fn old_generic_inventory_path_still_cannot_drift_after_native_move() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(state(1, 1, vec![stack(65, 1106, 7)], vec![], vec![], 1, 0))
        .unwrap();
    let moved = do_move(&store, &initial, 65, 66, 0).unwrap().character;
    let mut clone = moved.state.clone();
    assert_eq!(
        clone.apply_inventory_batch(
            &rules(),
            &[ItemChange::Grant {
                item: item(1106),
                quantity: 1
            }]
        ),
        Err(InventoryError::NativeSlotStateRequired)
    );
    assert_eq!(clone, moved.state);
    assert_conserved(&initial, &moved);
}

#[cfg(unix)]
#[test]
fn v3_file_reopen_persists_equipment_quickbar_and_preserves_quest_fatigue_on_failed_write() {
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-native-move-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules();
    let quests = QuestCatalog::new([QuestDefinition {
        id: QuestId::new(1).unwrap(),
        prerequisites: vec![],
        steps: vec![QuestStep {
            signal: QuestSignal::NpcDialogue(nz(1)),
            materials: vec![],
            rewards: vec![],
            reward_gold: 3,
        }],
    }])
    .unwrap();
    let codec = || SnapshotCodec::new(nz(1), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let mut character = state(
        1,
        1,
        vec![stack(9, 400330062, 1)],
        vec![10],
        vec![instance(9, 7)],
        8,
        0,
    );
    character
        .initialize_fatigue(
            FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
        )
        .unwrap();
    character
        .start_quest(&quests, QuestId::new(1).unwrap())
        .unwrap();
    character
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
    let initial = store.create(character).unwrap();
    let moved = do_move(&store, &initial, 9, 3, 1).unwrap().character;
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(
        do_move(&store, &moved, 3, 11, 1),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&store, &moved), moved);
    fs::remove_file(path.join("characters.pending")).unwrap();
    drop(store);
    let store = SnapshotFileRepository::open(&path, codec()).unwrap();
    let recovered = read(&store, &moved);
    assert_eq!(recovered, moved);
    assert_conserved(&initial, &recovered);
    assert_eq!(slot(&recovered, 3).unwrap().instance, Some(nz(7)));
    assert_eq!(
        do_move(&store, &recovered, 3, 10, 1),
        Err(ErrorCode::ItemLocked)
    );
    drop(store);
    fs::remove_dir_all(path).unwrap();
}
