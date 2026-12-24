#![cfg(unix)]
use dof100_domain::{
    AccountId, Character, CharacterId, InventoryRules, ItemId, Product, ProductCatalog, ProductId,
    PurchaseLine, QuestCatalog, QuestDefinition, QuestId, QuestProgress, QuestSignal, QuestStep,
    VerifiedQuestEvent,
};
use dof100_storage::{
    CharacterGoldTransferRepository, CharacterPurchaseRepository, CharacterQuestRepository,
    CharacterRepository, CharacterVersion, GoldTransfer, SnapshotCodec, SnapshotFileRepository,
    StoreError, TransferError, VersionedCharacter,
};
use std::{
    fs,
    num::NonZeroU64,
    path::{Path, PathBuf},
    sync::{
        Barrier,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{SystemTime, UNIX_EPOCH},
};

static COUNTER: AtomicU64 = AtomicU64::new(0);
struct TempDirectory(PathBuf);
impl TempDirectory {
    fn new() -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "dof100-synthetic-{}-{unique}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for TempDirectory {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn item() -> ItemId {
    ItemId::new(1).unwrap()
}
fn quest() -> QuestId {
    QuestId::new(1).unwrap()
}
fn signal() -> QuestSignal {
    QuestSignal::NpcDialogue(nz(1))
}
fn rules() -> InventoryRules {
    InventoryRules::new(3, [(item(), 5)]).unwrap()
}
fn catalog() -> QuestCatalog {
    QuestCatalog::new([QuestDefinition {
        id: quest(),
        prerequisites: vec![],
        steps: vec![QuestStep {
            signal: signal(),
            materials: vec![],
            rewards: vec![(item(), 2)],
            reward_gold: 10,
        }],
    }])
    .unwrap()
}
fn codec<'a>(rules: &'a InventoryRules, catalog: &'a QuestCatalog) -> SnapshotCodec<'a> {
    SnapshotCodec::new(nz(1), rules, catalog)
}
fn state(id: u64, owner: u64, gold: u64) -> Character {
    Character::restore(
        CharacterId::new(id).unwrap(),
        AccountId::new(owner).unwrap(),
        format!("合成{id}"),
        1,
        gold,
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
fn read(store: &SnapshotFileRepository<'_>, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}

#[test]
fn actual_file_close_reopen_preserves_assets_quest_events_and_versions() {
    let directory = TempDirectory::new();
    let rules = rules();
    let catalog = catalog();
    let store = SnapshotFileRepository::create(directory.path(), codec(&rules, &catalog)).unwrap();
    let initial = store.create(state(1, 1, 100)).unwrap();
    let started = store.start_quest(key(&initial), &catalog, quest()).unwrap();
    let event = VerifiedQuestEvent {
        id: nz(10),
        signal: signal(),
    };
    let completed = store
        .advance_quest(key(&started), &catalog, &rules, quest(), 0, event)
        .unwrap();
    let product = ProductId::new(1).unwrap();
    let products = ProductCatalog::new([Product {
        id: product,
        item: item(),
        gold_per_unit: 5,
        items_per_unit: 1,
    }])
    .unwrap();
    let purchased = store
        .purchase(
            key(&completed),
            &products,
            &rules,
            &[PurchaseLine { product, units: 2 }],
        )
        .unwrap()
        .character;
    assert_eq!(
        (
            purchased.state.gold(),
            purchased.state.inventory().quantity(item()),
            purchased.revision
        ),
        (100, 4, 3)
    );
    assert_eq!(
        purchased.state.quests().progress(quest()),
        Some(QuestProgress::Completed)
    );
    assert!(directory.path().join("characters.snapshot").is_file());
    drop(store);
    let reopened = SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).unwrap();
    assert_eq!(read(&reopened, &purchased), purchased);
    assert!(
        reopened
            .advance_quest(key(&purchased), &catalog, &rules, quest(), 0, event)
            .is_err()
    );
    assert_eq!(
        reopened.save(0, initial.state),
        Err(StoreError::RevisionConflict)
    );
    assert_eq!(read(&reopened, &purchased), purchased);
}

#[test]
fn real_pending_file_collision_rolls_back_and_cannot_overwrite_existing_pending_file() {
    let directory = TempDirectory::new();
    let rules = rules();
    let catalog = catalog();
    let store = SnapshotFileRepository::create(directory.path(), codec(&rules, &catalog)).unwrap();
    let original = store.create(state(1, 1, 100)).unwrap();
    let data = directory.path().join("characters.snapshot");
    let before = fs::read(&data).unwrap();
    let pending = directory.path().join("characters.pending");
    fs::write(&pending, b"existing pending").unwrap();
    let mut next = original.state.clone();
    next.credit_gold(1).unwrap();
    assert_eq!(
        store.save(original.revision, next.clone()),
        Err(StoreError::Unavailable)
    );
    assert_eq!(read(&store, &original), original);
    assert_eq!(fs::read(data).unwrap(), before);
    assert_eq!(fs::read(&pending).unwrap(), b"existing pending");
    fs::remove_file(pending).unwrap();
    let committed = store.save(original.revision, next).unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).unwrap();
    assert_eq!(read(&reopened, &committed), committed);
}

#[test]
fn two_character_transfer_is_all_or_nothing_on_file_failure_and_reopens() {
    let directory = TempDirectory::new();
    let rules = rules();
    let catalog = catalog();
    let store = SnapshotFileRepository::create(directory.path(), codec(&rules, &catalog)).unwrap();
    let source = store.create(state(1, 1, 100)).unwrap();
    let target = store.create(state(2, 1, 50)).unwrap();
    let request = GoldTransfer {
        source: key(&source),
        target: key(&target),
        amount: 20,
    };
    let pending = directory.path().join("characters.pending");
    fs::write(&pending, b"block").unwrap();
    assert_eq!(
        store.transfer_gold(request),
        Err(TransferError::Store(StoreError::Unavailable))
    );
    assert_eq!(read(&store, &source), source);
    assert_eq!(read(&store, &target), target);
    drop(store);
    let store = SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).unwrap();
    assert_eq!(read(&store, &source), source);
    assert_eq!(read(&store, &target), target);
    fs::remove_file(pending).unwrap();
    let receipt = store.transfer_gold(request).unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).unwrap();
    assert_eq!(read(&reopened, &receipt.source), receipt.source);
    assert_eq!(read(&reopened, &receipt.target), receipt.target);
    assert_eq!(
        (receipt.source.state.gold(), receipt.target.state.gold()),
        (80, 70)
    );
    assert_eq!(
        reopened.transfer_gold(request),
        Err(TransferError::Store(StoreError::RevisionConflict))
    );
}

#[test]
fn exclusive_directory_owner_and_corruption_fail_closed() {
    let directory = TempDirectory::new();
    let rules = rules();
    let catalog = catalog();
    assert!(SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).is_err());
    let store = SnapshotFileRepository::create(directory.path(), codec(&rules, &catalog)).unwrap();
    assert!(SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).is_err());
    assert!(SnapshotFileRepository::create(directory.path(), codec(&rules, &catalog)).is_err());
    drop(store);
    assert!(SnapshotFileRepository::create(directory.path(), codec(&rules, &catalog)).is_err());
    assert!(
        SnapshotFileRepository::open(
            directory.path(),
            SnapshotCodec::new(nz(2), &rules, &catalog)
        )
        .is_err()
    );
    let path = directory.path().join("characters.snapshot");
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] ^= 1;
    fs::write(&path, &bytes).unwrap();
    assert!(SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).is_err());
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn concurrent_same_version_writes_commit_one_real_file() {
    let directory = TempDirectory::new();
    let rules = rules();
    let catalog = catalog();
    let store = SnapshotFileRepository::create(directory.path(), codec(&rules, &catalog)).unwrap();
    let initial = store.create(state(1, 1, 100)).unwrap();
    let barrier = Barrier::new(3);
    let outcomes = thread::scope(|scope| {
        let workers: Vec<_> = [1, 2]
            .into_iter()
            .map(|amount| {
                let store = &store;
                let barrier = &barrier;
                let mut state = initial.state.clone();
                scope.spawn(move || {
                    state.credit_gold(amount).unwrap();
                    barrier.wait();
                    store.save(0, state)
                })
            })
            .collect();
        barrier.wait();
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(StoreError::RevisionConflict))
            .count(),
        1
    );
    let committed = read(&store, &initial);
    assert_eq!(committed.revision, 1);
    drop(store);
    let reopened = SnapshotFileRepository::open(directory.path(), codec(&rules, &catalog)).unwrap();
    assert_eq!(read(&reopened, &initial), committed);
}
