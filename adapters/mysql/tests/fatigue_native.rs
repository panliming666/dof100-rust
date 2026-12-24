//! Ordinary solo-entry service on the shared, explicitly authorized v1 repository fixture.
#![cfg(unix)]

use dof100_domain::{
    AccountId, Character, CharacterId, DungeonId, FatigueDay, FatigueState, InventoryRules,
    NativeBagState, NativeWearState, OrdinaryDungeonCatalog, QuestCatalog,
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{ErrorCode as E, OrdinaryEntryEvent, OrdinaryEntryService};
use dof100_storage::{
    CharacterFatigueRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    VersionedCharacter,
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
fn day(n: i64) -> FatigueDay {
    FatigueDay::from_ordinal(n)
}
fn dungeon(n: u32) -> DungeonId {
    DungeonId::new(n).unwrap()
}
fn catalog() -> OrdinaryDungeonCatalog {
    // Synthetic fixture ID, not an assertion of eligibility for an original-client map.
    OrdinaryDungeonCatalog::new([dungeon(1)]).unwrap()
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
fn role(
    n: u64,
    remaining: u16,
    limit: u16,
    anchor: Option<FatigueDay>,
    entries: &[u64],
) -> Character {
    let mut role = Character::restore(id(n), owner(401), format!("synthetic fatigue {n}"), 100, 42)
        .unwrap();
    role.initialize_native_bag(NativeBagState::restore(0, vec![], [], [], nz(10)).unwrap())
        .unwrap();
    role.initialize_native_wear(NativeWearState::empty()).unwrap();
    role.initialize_fatigue(
        FatigueState::restore(limit, remaining, anchor, entries.iter().copied().map(nz)).unwrap(),
    )
    .unwrap();
    role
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
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn admit(
    store: &impl CharacterFatigueRepository,
    row: &VersionedCharacter,
    timestamp: i64,
    entry: u64,
) -> Result<dof100_server::FatigueReceipt, E> {
    OrdinaryEntryService::new(store, &catalog(), || timestamp).admit_trusted(
        row.state.owner(),
        version(row),
        event(row, entry),
    )
}
fn refresh(
    store: &impl CharacterFatigueRepository,
    row: &VersionedCharacter,
    timestamp: i64,
) -> Result<dof100_server::FatigueRefreshReceipt, E> {
    OrdinaryEntryService::new(store, &catalog(), || timestamp)
        .refresh_trusted(row.state.owner(), version(row))
}
fn assert_row(
    actual: &VersionedCharacter,
    revision: u64,
    remaining: u16,
    limit: u16,
    anchor: Option<FatigueDay>,
    entries: &[u64],
) {
    assert_eq!(
        actual,
        &VersionedCharacter {
            state: role(actual.state.id().get(), remaining, limit, anchor, entries),
            revision,
        }
    );
}
fn boundary_sequence(
    store: &impl CharacterFatigueRepository,
    initial: &VersionedCharacter,
) -> VersionedCharacter {
    let first = admit(store, initial, 79_199, 11).unwrap();
    assert_eq!(
        first.notification.encode(),
        vec![156, 0, 156, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_row(&first.character, 1, 0, 156, Some(day(0)), &[11]);
    assert_eq!(
        admit(store, &first.character, 79_199, 12),
        Err(E::InsufficientFatigue)
    );
    // A consumed event cannot trigger the next day refill or another charge.
    assert_eq!(
        admit(store, &first.character, 79_200, 11),
        Err(E::Conflict)
    );
    assert_eq!(read(store, initial), first.character);
    let second = admit(store, &first.character, 79_200, 12).unwrap();
    assert_eq!(
        second.notification.encode(),
        vec![1, 0, 156, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_row(&second.character, 2, 155, 156, Some(day(1)), &[11, 12]);
    for timestamp in [79_200, 79_199] {
        let unchanged = refresh(store, &second.character, timestamp).unwrap();
        assert_eq!(unchanged.character, second.character);
        assert!(unchanged.notification.is_none());
    }
    second.character
}

#[test]
fn synthetic_entry_fixture_matches_existing_original_rules_without_database() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(role(10000, 1, 156, Some(day(0)), &[]))
        .unwrap();
    let final_row = boundary_sequence(&store, &initial);
    assert_eq!(read(&store, &initial), final_row);
}

#[test]
#[ignore = "requires the fresh authorized v1 repository fixture"]
fn mysql84_v1_fatigue_service_contract() {
    // Exact same decoding catalogs and generation as the v1 repository test stage.
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();

    let initial = store
        .create(role(10000, 1, 156, Some(day(0)), &[]))
        .unwrap();
    let list = catalog();
    let svc = OrdinaryEntryService::new(&store, &list, || 79_199);
    assert_eq!(
        svc.admit_trusted(owner(402), version(&initial), event(&initial, 11)),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.admit_trusted(
            owner(401),
            version(&initial),
            OrdinaryEntryEvent {
                character: id(10001),
                ..event(&initial, 11)
            }
        ),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.admit_trusted(
            owner(401),
            version(&initial),
            OrdinaryEntryEvent {
                dungeon: dungeon(99),
                ..event(&initial, 11)
            }
        ),
        Err(E::InvalidCommand)
    );
    assert_eq!(read(&other, &initial), initial);
    let final_row = boundary_sequence(&store, &initial);
    assert_eq!(read(&other, &initial), final_row);
    assert_eq!(admit(&store, &initial, 79_200, 13), Err(E::Conflict));

    let undated = store.create(role(10001, 12, 156, None, &[])).unwrap();
    let stamped = refresh(&store, &undated, 79_200).unwrap();
    assert_eq!(
        stamped.notification.unwrap().encode(),
        vec![144, 0, 156, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_row(&stamped.character, 1, 12, 156, Some(day(1)), &[]);
    assert_eq!(read(&other, &undated), stamped.character);

    let known = store
        .create(role(10002, 0, 156, Some(day(0)), &[7]))
        .unwrap();
    let refill = refresh(&store, &known, 79_200).unwrap();
    assert_eq!(
        refill.notification.unwrap().encode(),
        vec![0, 0, 156, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_row(&refill.character, 1, 156, 156, Some(day(1)), &[7]);
    assert_eq!(read(&other, &known), refill.character);

    let missing = store
        .create(Character::new(id(10003), owner(401), "unknown fatigue".into()).unwrap())
        .unwrap();
    assert_eq!(refresh(&store, &missing, 79_200), Err(E::Unavailable));
    assert_eq!(admit(&store, &missing, 79_200, 11), Err(E::Unavailable));
    assert_eq!(read(&other, &missing), missing);

    let zero = store
        .create(role(10004, 0, 0, Some(day(1)), &[]))
        .unwrap();
    assert_eq!(
        admit(&store, &zero, 79_200, 11),
        Err(E::InsufficientFatigue)
    );
    assert_eq!(read(&other, &zero), zero);

    let future = store
        .create(role(10005, 10, 156, Some(day(2)), &[6]))
        .unwrap();
    let unchanged = refresh(&store, &future, 79_200).unwrap();
    assert!(unchanged.notification.is_none());
    assert_eq!(unchanged.character, future);

    let contended = store
        .create(role(10100, 156, 156, Some(day(0)), &[]))
        .unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            gate.wait();
            admit(&store, &contended, 79_199, 21)
        });
        let b = scope.spawn(|| {
            gate.wait();
            admit(&other, &contended, 79_199, 22)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let won = results.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(
        won.notification.encode(),
        vec![1, 0, 156, 0, 0, 0, 0, 0, 0, 0]
    );
    let persisted = read(&other, &contended);
    assert_eq!(won.character, persisted);
    let entry = persisted
        .state
        .fatigue()
        .unwrap()
        .consumed_entries()
        .next()
        .unwrap();
    assert!([nz(21), nz(22)].contains(&entry));
    assert_row(&persisted, 1, 155, 156, Some(day(0)), &[entry.get()]);

    // Trigger refuses UPDATE 10900; neither refill nor admission may expose a committed body.
    let rejected = store
        .create(role(10900, 1, 156, Some(day(0)), &[3]))
        .unwrap();
    assert_eq!(refresh(&store, &rejected, 79_200), Err(E::Unavailable));
    assert_eq!(admit(&store, &rejected, 79_200, 4), Err(E::Unavailable));
    assert_eq!(read(&other, &rejected), rejected);
    println!("MYSQL84_V1_FATIGUE_SERVICE_CONTRACT_PASS");
}

#[test]
#[ignore = "requires actual restart of the same authorized v1 repository fixture"]
fn mysql84_v1_fatigue_service_restart_persistence() {
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let row = store.load(owner(401), id(10000)).unwrap();
    assert_row(&row, 2, 155, 156, Some(day(1)), &[11, 12]);
    assert_eq!(admit(&store, &row, 165_600, 11), Err(E::Conflict));
    assert_eq!(read(&store, &row), row);
    let unchanged = refresh(&store, &row, 79_199).unwrap();
    assert!(unchanged.notification.is_none());
    assert_eq!(unchanged.character, row);
    for (n, rev, rem, limit, anchor, entries) in [
        (10001, 1, 12, 156, Some(day(1)), &[][..]),
        (10002, 1, 156, 156, Some(day(1)), &[7][..]),
        (10004, 0, 0, 0, Some(day(1)), &[][..]),
        (10005, 0, 10, 156, Some(day(2)), &[6][..]),
        (10900, 0, 1, 156, Some(day(0)), &[3][..]),
    ] {
        let row = store.load(owner(401), id(n)).unwrap();
        assert_row(&row, rev, rem, limit, anchor, entries);
    }
    let unknown = store.load(owner(401), id(10003)).unwrap();
    assert_eq!(unknown.revision, 0);
    assert!(unknown.state.fatigue().is_none());
    let row = store.load(owner(401), id(10100)).unwrap();
    let entry = row
        .state
        .fatigue()
        .unwrap()
        .consumed_entries()
        .next()
        .unwrap();
    assert!([nz(21), nz(22)].contains(&entry));
    assert_row(&row, 1, 155, 156, Some(day(0)), &[entry.get()]);
    assert_eq!(admit(&store, &row, 79_200, entry.get()), Err(E::Conflict));
    assert_eq!(read(&store, &row), row);
    println!("MYSQL84_V1_FATIGUE_SERVICE_RESTART_PASS");
}
