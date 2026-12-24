use dof100_domain::{AccountId, Character, CharacterId, DomainError};
use dof100_storage::{
    CharacterGoldTransferRepository, CharacterRepository, CharacterVersion, GoldTransfer,
    MemoryCharacterRepository, StoreError, TransferError, VersionedCharacter,
};
use std::{
    sync::{Arc, Barrier},
    thread,
};

fn add(store: &MemoryCharacterRepository, owner: u64, id: u64, gold: u64) -> VersionedCharacter {
    store
        .create(
            Character::restore(
                CharacterId::new(id).unwrap(),
                AccountId::new(owner).unwrap(),
                format!("合成{id}"),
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
fn move_gold(
    store: &MemoryCharacterRepository,
    source: &VersionedCharacter,
    target: &VersionedCharacter,
    amount: u64,
) -> Result<dof100_storage::TransferReceipt, TransferError> {
    store.transfer_gold(GoldTransfer {
        source: key(source),
        target: key(target),
        amount,
    })
}

#[test]
fn commits_both_balances_and_revisions_and_rejects_replay() {
    let store = MemoryCharacterRepository::default();
    let source = add(&store, 1, 1, 100);
    let target = add(&store, 2, 2, 20);
    let receipt = move_gold(&store, &source, &target, 35).unwrap();
    assert_eq!(
        (receipt.source.state.gold(), receipt.target.state.gold()),
        (65, 55)
    );
    assert_eq!((receipt.source.revision, receipt.target.revision), (1, 1));
    assert_eq!(read(&store, &source), receipt.source);
    assert_eq!(read(&store, &target), receipt.target);
    assert_eq!(
        move_gold(&store, &source, &target, 35),
        Err(TransferError::Store(StoreError::RevisionConflict))
    );
    assert_eq!(read(&store, &source), receipt.source);
    assert_eq!(read(&store, &target), receipt.target);
}

#[test]
fn rejects_mismatched_accounts_same_character_and_zero_amount() {
    let store = MemoryCharacterRepository::default();
    let source = add(&store, 1, 1, 100);
    let target = add(&store, 2, 2, 20);
    assert_eq!(
        move_gold(&store, &source, &source, 1),
        Err(TransferError::SameCharacter)
    );
    assert_eq!(
        move_gold(&store, &source, &target, 0),
        Err(TransferError::ZeroAmount)
    );
    let forged = CharacterVersion {
        owner: target.state.owner(),
        ..key(&source)
    };
    assert_eq!(
        store.transfer_gold(GoldTransfer {
            source: forged,
            target: key(&target),
            amount: 10
        }),
        Err(TransferError::Store(StoreError::NotFound))
    );
    let forged_target = CharacterVersion {
        owner: source.state.owner(),
        ..key(&target)
    };
    assert_eq!(
        store.transfer_gold(GoldTransfer {
            source: key(&source),
            target: forged_target,
            amount: 10
        }),
        Err(TransferError::Store(StoreError::NotFound))
    );
    assert_eq!(read(&store, &source), source);
    assert_eq!(read(&store, &target), target);
}

#[test]
fn insufficient_gold_and_target_overflow_roll_back_both_snapshots() {
    let store = MemoryCharacterRepository::default();
    let source = add(&store, 1, 1, 100);
    let target = add(&store, 2, 2, u64::MAX - 2);
    assert_eq!(
        move_gold(&store, &source, &target, 101),
        Err(TransferError::Domain(DomainError::InsufficientGold))
    );
    // Source debit on the copy succeeds, then target credit fails. Neither row changes.
    assert_eq!(
        move_gold(&store, &source, &target, 3),
        Err(TransferError::Domain(DomainError::GoldOverflow))
    );
    assert_eq!(read(&store, &source), source);
    assert_eq!(read(&store, &target), target);
}

#[test]
fn target_revision_conflict_does_not_debit_source() {
    let store = MemoryCharacterRepository::default();
    let source = add(&store, 1, 1, 100);
    let target = add(&store, 2, 2, 0);
    let mut updated = target.state.clone();
    updated.credit_gold(20).unwrap();
    let committed = store.save(target.revision, updated).unwrap();
    assert_eq!(
        move_gold(&store, &source, &target, 50),
        Err(TransferError::Store(StoreError::RevisionConflict))
    );
    assert_eq!(read(&store, &source), source);
    assert_eq!(read(&store, &target), committed);
}

#[test]
fn concurrent_transfers_with_shared_source_allow_only_one_commit() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let source = add(&store, 1, 1, 100);
    let targets = [add(&store, 2, 2, 0), add(&store, 3, 3, 0)];
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = targets
        .iter()
        .map(|target| {
            let request = GoldTransfer {
                source: key(&source),
                target: key(target),
                amount: 70,
            };
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                store.transfer_gold(request)
            })
        })
        .collect();
    barrier.wait();
    let results: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(TransferError::Store(StoreError::RevisionConflict)))
            .count(),
        1
    );
    let from = read(&store, &source);
    let first = read(&store, &targets[0]);
    let second = read(&store, &targets[1]);
    assert_eq!((from.state.gold(), from.revision), (30, 1));
    assert_eq!(first.state.gold() + second.state.gold(), 70);
    assert_eq!(first.revision + second.revision, 1);
    assert_eq!(
        from.state.gold() + first.state.gold() + second.state.gold(),
        100
    );
}
