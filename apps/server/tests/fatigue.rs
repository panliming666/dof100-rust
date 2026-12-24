use dof100_domain::{
    AccountId, Character, CharacterId, DungeonId, FatigueDay, FatigueState, OrdinaryDungeonCatalog,
};
use dof100_server::{ErrorCode, OrdinaryEntryEvent, OrdinaryEntryService};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, VersionedCharacter,
};
use dof100_wire::ServerBody;
use std::{
    num::NonZeroU64,
    sync::{
        Arc, Barrier,
        atomic::{AtomicI64, Ordering},
    },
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
fn dungeon(n: u32) -> DungeonId {
    DungeonId::new(n).unwrap()
}
fn day(n: i64) -> FatigueDay {
    FatigueDay::from_ordinal(n)
}
fn base(n: u64, who: u64) -> Character {
    Character::new(id(n), owner(who), format!("合成{n}")).unwrap()
}
fn state(n: u64, who: u64, remaining: u16, limit: u16, when: Option<FatigueDay>) -> Character {
    let mut state = base(n, who);
    state
        .initialize_fatigue(FatigueState::restore(limit, remaining, when, []).unwrap())
        .unwrap();
    state
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn event(row: &VersionedCharacter, entry: u64) -> OrdinaryEntryEvent {
    OrdinaryEntryEvent {
        owner: row.state.owner(),
        character: row.state.id(),
        dungeon: dungeon(1),
        entry_id: nz(entry),
    }
}
fn catalog() -> OrdinaryDungeonCatalog {
    OrdinaryDungeonCatalog::new([dungeon(1)]).unwrap()
}
fn load<R: CharacterRepository>(store: &R, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}

#[test]
fn china_06_boundary_utc_22_and_fresh_156() {
    // 1970-01-01 UTC 21:59:59 and 22:00:00 -> China Jan 2 05:59:59/06:00.
    assert_eq!(FatigueDay::from_unix_seconds(79_199), day(0));
    assert_eq!(FatigueDay::from_unix_seconds(79_200), day(1));
    assert_eq!(FatigueDay::from_unix_seconds(-7201), day(-1));
    assert_eq!(FatigueDay::from_unix_seconds(-7200), day(0));
    let initial = FatigueState::fresh(day(1));
    assert_eq!(
        (initial.limit(), initial.remaining(), initial.used()),
        (156, 156, 0)
    );
}

#[test]
fn normal_entry_uses_last_point_and_only_committed_n36() {
    let store = MemoryCharacterRepository::default();
    let catalog = catalog();
    let row = store.create(state(1, 1, 1, 156, Some(day(0)))).unwrap();
    let svc = OrdinaryEntryService::new(&store, &catalog, || 79_199);
    let receipt = svc
        .admit_trusted(owner(1), version(&row), event(&row, 1))
        .unwrap();
    assert_eq!(receipt.character.revision, 1);
    assert_eq!(receipt.character.state.fatigue().unwrap().remaining(), 0);
    assert_eq!(
        receipt.notification,
        ServerBody::Fatigue {
            used: 156,
            limit: 156
        }
    );
    assert_eq!(
        receipt.notification.encode(),
        vec![156, 0, 156, 0, 0, 0, 0, 0, 0, 0]
    );
    let exhausted = receipt.character;
    assert_eq!(
        svc.admit_trusted(owner(1), version(&exhausted), event(&exhausted, 2)),
        Err(ErrorCode::InsufficientFatigue)
    );
    assert_eq!(
        svc.admit_trusted(owner(1), version(&exhausted), event(&exhausted, 1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(
        svc.admit_trusted(owner(1), version(&row), event(&row, 3)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(load(&store, &row), exhausted);
}

#[test]
fn reset_once_at_six_and_admit_in_same_commit_reject_replay_across_days() {
    let store = MemoryCharacterRepository::default();
    let catalog = catalog();
    let now = AtomicI64::new(79_199);
    let row = store.create(state(1, 1, 1, 156, Some(day(0)))).unwrap();
    let svc = OrdinaryEntryService::new(&store, &catalog, || now.load(Ordering::SeqCst));
    let first = svc
        .admit_trusted(owner(1), version(&row), event(&row, 1))
        .unwrap()
        .character;
    now.store(79_200, Ordering::SeqCst);
    assert_eq!(
        svc.admit_trusted(owner(1), version(&first), event(&first, 1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(load(&store, &row), first);
    let second = svc
        .admit_trusted(owner(1), version(&first), event(&first, 2))
        .unwrap();
    assert_eq!(second.character.revision, 2);
    assert_eq!(
        second.notification,
        ServerBody::Fatigue {
            used: 1,
            limit: 156
        }
    );
    assert_eq!(
        second.character.state.fatigue().unwrap().day(),
        Some(day(1))
    );
    let same = svc
        .refresh_trusted(owner(1), version(&second.character))
        .unwrap();
    assert_eq!(same.character, second.character);
    assert_eq!(same.notification, None);
    now.store(79_199, Ordering::SeqCst);
    let future = svc
        .refresh_trusted(owner(1), version(&second.character))
        .unwrap();
    assert_eq!(future.character, second.character);
    assert_eq!(future.notification, None);
}

#[test]
fn legacy_undated_balance_not_refilled_and_missing_state_is_not_initialized() {
    let store = MemoryCharacterRepository::default();
    let catalog = catalog();
    let legacy = store.create(state(1, 1, 12, 156, None)).unwrap();
    let missing = store.create(base(2, 1)).unwrap();
    let svc = OrdinaryEntryService::new(&store, &catalog, || 79_200);
    let refreshed = svc.refresh_trusted(owner(1), version(&legacy)).unwrap();
    assert_eq!(
        refreshed.notification,
        Some(ServerBody::Fatigue {
            used: 144,
            limit: 156
        })
    );
    assert_eq!(
        refreshed.character.state.fatigue().unwrap().day(),
        Some(day(1))
    );
    assert_eq!(refreshed.character.revision, 1);
    assert_eq!(
        svc.refresh_trusted(owner(1), version(&missing)),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(
        svc.admit_trusted(owner(1), version(&missing), event(&missing, 1)),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(load(&store, &missing), missing);
}

#[test]
fn wrong_account_character_unsupported_dungeon_and_zero_limit_fail_closed() {
    let store = MemoryCharacterRepository::default();
    let catalog = catalog();
    let own = store.create(state(1, 1, 0, 0, Some(day(0)))).unwrap();
    let other = store.create(state(2, 2, 100, 156, Some(day(0)))).unwrap();
    let svc = OrdinaryEntryService::new(&store, &catalog, || 79_200);
    assert_eq!(
        svc.admit_trusted(owner(1), version(&own), event(&other, 1)),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        svc.admit_trusted(owner(1), version(&other), event(&other, 1)),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        svc.admit_trusted(
            owner(1),
            version(&own),
            OrdinaryEntryEvent {
                dungeon: dungeon(99),
                ..event(&own, 1)
            }
        ),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        svc.admit_trusted(owner(1), version(&own), event(&own, 1)),
        Err(ErrorCode::InsufficientFatigue)
    );
    assert_eq!(load(&store, &own), own);
    assert_eq!(load(&store, &other), other);
    assert!(FatigueState::restore(1, 2, None, []).is_err());
    assert!(OrdinaryDungeonCatalog::new([dungeon(1), dungeon(1)]).is_err());
}

#[test]
fn concurrent_same_version_entry_deducts_exactly_once() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store.create(state(1, 1, 156, 156, Some(day(0)))).unwrap();
    let expected = version(&initial);
    let b = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (1..=2)
        .map(|n| {
            let store = Arc::clone(&store);
            let b = Arc::clone(&b);
            let entry = event(&initial, n);
            thread::spawn(move || {
                let catalog = catalog();
                let svc = OrdinaryEntryService::new(&*store, &catalog, || 0);
                b.wait();
                svc.admit_trusted(owner(1), expected, entry)
            })
        })
        .collect();
    b.wait();
    let outcomes: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let saved = load(&*store, &initial);
    assert_eq!(
        (saved.revision, saved.state.fatigue().unwrap().remaining()),
        (1, 155)
    );
    assert_eq!(saved.state.fatigue().unwrap().consumed_entries().count(), 1);
}

#[cfg(unix)]
#[test]
fn file_reopen_preserves_day_balance_and_entry_deduplication_actual_commit() {
    use dof100_domain::{InventoryRules, QuestCatalog};
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-fatigue-test-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = InventoryRules::new(0, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let catalog = catalog();
    let codec = || SnapshotCodec::new(nz(1), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let original = store.create(state(1, 1, 1, 156, Some(day(0)))).unwrap();
    let svc = OrdinaryEntryService::new(&store, &catalog, || 79_200);
    let saved = svc
        .admit_trusted(owner(1), version(&original), event(&original, 1))
        .unwrap()
        .character;
    // 临时文件碰撞造成真实落盘失败，不能发出 N36，也不能修改状态。
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(
        svc.admit_trusted(owner(1), version(&saved), event(&saved, 2)),
        Err(ErrorCode::Unavailable)
    );
    fs::remove_file(path.join("characters.pending")).unwrap();
    assert_eq!(load(&store, &saved), saved);
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(load(&reopened, &saved), saved);
    let svc = OrdinaryEntryService::new(&reopened, &catalog, || 79_200);
    assert_eq!(
        svc.admit_trusted(owner(1), version(&saved), event(&saved, 1)),
        Err(ErrorCode::Conflict)
    );
    let receipt = svc
        .admit_trusted(owner(1), version(&saved), event(&saved, 2))
        .unwrap();
    assert_eq!(
        receipt.notification,
        ServerBody::Fatigue {
            used: 2,
            limit: 156
        }
    );
    assert_eq!(receipt.character.revision, 2);
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn daily_refresh_commits_once_then_omits_repeated_notification() {
    let store = MemoryCharacterRepository::default();
    let catalog = catalog();
    let initial = store.create(state(1, 1, 0, 156, Some(day(0)))).unwrap();
    let svc = OrdinaryEntryService::new(&store, &catalog, || 79_200);
    let refreshed = svc.refresh_trusted(owner(1), version(&initial)).unwrap();
    assert_eq!(refreshed.character.revision, 1);
    assert_eq!(
        refreshed.notification,
        Some(ServerBody::Fatigue {
            used: 0,
            limit: 156
        })
    );
    assert_eq!(
        svc.refresh_trusted(owner(1), version(&initial)),
        Err(ErrorCode::Conflict)
    );
    let same = svc
        .refresh_trusted(owner(1), version(&refreshed.character))
        .unwrap();
    assert_eq!(same.character, refreshed.character);
    assert_eq!(same.notification, None);
}
