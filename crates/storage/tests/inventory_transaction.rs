use dof100_domain::{
    AccountId, Character, CharacterId, InventoryError, InventoryRules, ItemChange, ItemId,
};
use dof100_storage::{
    CharacterGoldTransferRepository, CharacterInventoryRepository, CharacterRepository,
    CharacterVersion, GoldTransfer, InventoryBatchError, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use std::{
    sync::{Arc, Barrier},
    thread,
};

fn item(id: u64) -> ItemId {
    ItemId::new(id).unwrap()
}
fn grant(item: ItemId, quantity: u64) -> ItemChange {
    ItemChange::Grant { item, quantity }
}
fn deduct(item: ItemId, quantity: u64) -> ItemChange {
    ItemChange::Deduct { item, quantity }
}
fn create(store: &MemoryCharacterRepository, owner: u64, id: u64, gold: u64) -> VersionedCharacter {
    store
        .create(
            Character::restore(
                CharacterId::new(id).unwrap(),
                AccountId::new(owner).unwrap(),
                format!("测试{id}"),
                1,
                gold,
            )
            .unwrap(),
        )
        .unwrap()
}
fn key(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn read(store: &MemoryCharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}

#[test]
fn batch_commits_once_and_old_version_replay_cannot_duplicate_items() {
    let store = MemoryCharacterRepository::default();
    let initial = create(&store, 1, 1, 200);
    let (a, b) = (item(1), item(2));
    let rules = InventoryRules::new(3, [(a, 5), (b, 3)]).unwrap();
    let changes = [grant(a, 4), grant(a, 2), grant(b, 3)];
    let committed = store
        .apply_inventory_batch(key(&initial), &rules, &changes)
        .unwrap();
    assert_eq!((committed.revision, committed.state.gold()), (1, 200));
    assert_eq!(
        (
            committed.state.inventory().quantity(a),
            committed.state.inventory().quantity(b)
        ),
        (6, 3)
    );
    assert_eq!(read(&store, &initial), committed);
    assert_eq!(
        store.apply_inventory_batch(key(&initial), &rules, &changes),
        Err(InventoryBatchError::Store(StoreError::RevisionConflict))
    );
    assert_eq!(read(&store, &initial), committed);
}

#[test]
fn failed_multi_item_batch_leaves_items_gold_and_revision_unchanged() {
    let store = MemoryCharacterRepository::default();
    let initial = create(&store, 1, 1, 300);
    let (a, b, c) = (item(1), item(2), item(3));
    let rules = InventoryRules::new(2, [(a, 3), (b, 3), (c, 3)]).unwrap();
    let current = store
        .apply_inventory_batch(key(&initial), &rules, &[grant(a, 2)])
        .unwrap();
    let over_capacity = [deduct(a, 1), grant(b, 3), grant(c, 1)];
    assert_eq!(
        store.apply_inventory_batch(key(&current), &rules, &over_capacity),
        Err(InventoryBatchError::Domain(
            InventoryError::CapacityExceeded { capacity: 2 }
        ))
    );
    assert_eq!(read(&store, &current), current);
    let insufficient = [grant(b, 3), deduct(a, 3)];
    assert_eq!(
        store.apply_inventory_batch(key(&current), &rules, &insufficient),
        Err(InventoryBatchError::Domain(
            InventoryError::InsufficientQuantity(a)
        ))
    );
    assert_eq!(read(&store, &current), current);
}

#[test]
fn ownership_and_malformed_batch_do_not_touch_repository() {
    let store = MemoryCharacterRepository::default();
    let initial = create(&store, 1, 1, 300);
    let a = item(1);
    let rules = InventoryRules::new(1, [(a, 3)]).unwrap();
    let outsider = CharacterVersion {
        owner: AccountId::new(2).unwrap(),
        ..key(&initial)
    };
    assert_eq!(
        store.apply_inventory_batch(outsider, &rules, &[grant(a, 1)]),
        Err(InventoryBatchError::Store(StoreError::NotFound))
    );
    assert_eq!(
        store.apply_inventory_batch(key(&initial), &rules, &[]),
        Err(InventoryBatchError::Domain(InventoryError::EmptyBatch))
    );
    assert_eq!(read(&store, &initial), initial);
}

#[test]
fn concurrent_item_batches_from_same_version_have_one_winner() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = create(&store, 1, 1, 300);
    let (a, b) = (item(1), item(2));
    let rules = Arc::new(InventoryRules::new(2, [(a, 3), (b, 3)]).unwrap());
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = [a, b]
        .into_iter()
        .map(|id| {
            let store = Arc::clone(&store);
            let rules = Arc::clone(&rules);
            let barrier = Arc::clone(&barrier);
            let version = key(&initial);
            thread::spawn(move || {
                barrier.wait();
                store.apply_inventory_batch(version, &rules, &[grant(id, 3)])
            })
        })
        .collect();
    barrier.wait();
    let outcomes: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(
                |result| **result == Err(InventoryBatchError::Store(StoreError::RevisionConflict))
            )
            .count(),
        1
    );
    let final_state = read(&store, &initial);
    assert_eq!((final_state.revision, final_state.state.gold()), (1, 300));
    assert_eq!(
        final_state.state.inventory().quantity(a) + final_state.state.inventory().quantity(b),
        3
    );
}

#[test]
fn existing_gold_transfer_preserves_both_inventories_and_conflicts_with_stale_batches() {
    let store = MemoryCharacterRepository::default();
    let source = create(&store, 1, 1, 100);
    let target = create(&store, 2, 2, 50);
    let (a, b) = (item(1), item(2));
    let rules = InventoryRules::new(2, [(a, 3), (b, 3)]).unwrap();
    let source = store
        .apply_inventory_batch(key(&source), &rules, &[grant(a, 2)])
        .unwrap();
    let target = store
        .apply_inventory_batch(key(&target), &rules, &[grant(b, 3)])
        .unwrap();
    let transfer = store
        .transfer_gold(GoldTransfer {
            source: key(&source),
            target: key(&target),
            amount: 30,
        })
        .unwrap();
    assert_eq!(
        (transfer.source.state.gold(), transfer.target.state.gold()),
        (70, 80)
    );
    assert_eq!(transfer.source.state.inventory(), source.state.inventory());
    assert_eq!(transfer.target.state.inventory(), target.state.inventory());
    assert_eq!(
        store.apply_inventory_batch(key(&source), &rules, &[grant(a, 1)]),
        Err(InventoryBatchError::Store(StoreError::RevisionConflict))
    );
    assert_eq!(read(&store, &source), transfer.source);
}
