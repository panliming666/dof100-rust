use dof100_domain::{AccountId, Character, CharacterId};
use dof100_storage::{CharacterRepository, MemoryCharacterRepository, StoreError};
use std::{
    sync::{Arc, Barrier},
    thread,
};

fn ids() -> (AccountId, AccountId, CharacterId) {
    (
        AccountId::new(100).unwrap(),
        AccountId::new(200).unwrap(),
        CharacterId::new(300).unwrap(),
    )
}

#[test]
fn ownership_scope_and_compare_and_swap_prevent_overwrites() {
    let (owner, outsider, id) = ids();
    let store = MemoryCharacterRepository::default();
    let original = store
        .create(Character::new(id, owner, "测试".into()).unwrap())
        .unwrap();
    assert_eq!(original.revision, 0);
    assert_eq!(store.load(outsider, id), Err(StoreError::NotFound));
    let intruder = Character::new(id, outsider, "外部".into()).unwrap();
    assert_eq!(
        store.create(intruder.clone()),
        Err(StoreError::AlreadyExists)
    );
    assert_eq!(store.save(0, intruder), Err(StoreError::NotFound));

    let mut next = original.state.clone();
    next.credit_gold(10).unwrap();
    let saved = store.save(original.revision, next).unwrap();
    assert_eq!(saved.revision, 1);
    assert_eq!(
        store.save(0, original.state),
        Err(StoreError::RevisionConflict)
    );
    assert_eq!(store.load(owner, id).unwrap(), saved);
}

#[test]
fn concurrent_writes_from_same_revision_have_exactly_one_winner() {
    let (owner, _, id) = ids();
    let store = Arc::new(MemoryCharacterRepository::default());
    store
        .create(Character::new(id, owner, "测试".into()).unwrap())
        .unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = [11, 29]
        .into_iter()
        .map(|amount| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                let snapshot = store.load(owner, id).unwrap();
                let mut next = snapshot.state;
                next.credit_gold(amount).unwrap();
                barrier.wait();
                store.save(snapshot.revision, next)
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
            .filter(|result| **result == Err(StoreError::RevisionConflict))
            .count(),
        1
    );
    let winner = outcomes.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(winner.revision, 1);
    assert!(matches!(winner.state.gold(), 11 | 29));
    assert_eq!(store.load(owner, id).unwrap(), winner);
}
