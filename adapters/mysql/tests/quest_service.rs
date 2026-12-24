//! Generic synthetic quest transaction tests; no original-client quest data or networking.
#![cfg(unix)]

use dof100_domain::{
    AccountId, Character, CharacterId, FatigueDay, FatigueState, Inventory, InventoryRules, ItemId,
    NativeBagState, NativeWearState, QuestCatalog, QuestDefinition, QuestId, QuestJournal,
    QuestProgress, QuestSignal, QuestStep, VerifiedQuestEvent,
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{CharacterQuestEvent, ErrorCode as E, QuestService, Response};
use dof100_storage::{
    CharacterQuestRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    VersionedCharacter,
};
use std::{num::NonZeroU64, path::Path, sync::Barrier};

// Arbitrary fixture IDs, never interpreted as original quest, NPC or item tables.
const PARENT: u64 = 9_000_001;
const CHILD: u64 = 9_000_002;
const INPUT: u64 = 9_000_003;
const OUTPUT: u64 = 9_000_004;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn quest(n: u64) -> QuestId {
    QuestId::new(n).unwrap()
}
fn item(n: u64) -> ItemId {
    ItemId::new(n).unwrap()
}
fn npc() -> QuestSignal {
    QuestSignal::NpcDialogue(nz(9_000_005))
}
fn object() -> QuestSignal {
    QuestSignal::ObjectInteraction(nz(9_000_006))
}
fn rules(capacity: u32) -> InventoryRules {
    InventoryRules::new(capacity, [(item(INPUT), 3), (item(OUTPUT), 3)]).unwrap()
}
fn catalog(reward_gold: u64) -> QuestCatalog {
    QuestCatalog::new([
        QuestDefinition {
            id: quest(PARENT),
            prerequisites: vec![],
            steps: vec![
                QuestStep {
                    signal: npc(),
                    materials: vec![],
                    rewards: vec![],
                    reward_gold: 0,
                },
                QuestStep {
                    signal: object(),
                    materials: vec![(item(INPUT), 2)],
                    rewards: vec![(item(OUTPUT), 3)],
                    reward_gold,
                },
            ],
        },
        QuestDefinition {
            id: quest(CHILD),
            prerequisites: vec![quest(PARENT)],
            steps: vec![QuestStep {
                signal: npc(),
                materials: vec![],
                rewards: vec![],
                reward_gold: 0,
            }],
        },
    ])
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
fn role(n: u64, gold: u64, material: u64) -> Character {
    let counts = (material != 0).then_some((item(INPUT), material));
    let mut role = Character::restore_with_inventory(
        id(n),
        owner(501),
        format!("synthetic quest {n}"),
        1,
        gold,
        Inventory::from_counts(&rules(1), counts).unwrap(),
    )
    .unwrap();
    role.initialize_fatigue(
        FatigueState::restore(156, 11, Some(FatigueDay::from_ordinal(4)), [nz(7)]).unwrap(),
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
fn event(
    row: &VersionedCharacter,
    q: u64,
    step: usize,
    number: u64,
    signal: QuestSignal,
) -> CharacterQuestEvent {
    CharacterQuestEvent {
        owner: row.state.owner(),
        character: row.state.id(),
        quest: quest(q),
        step,
        event: VerifiedQuestEvent {
            id: nz(number),
            signal,
        },
    }
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn response(result: Result<Response, E>) -> VersionedCharacter {
    let Response::Character(row) = result.unwrap() else {
        panic!("unexpected response")
    };
    row
}
fn start<R: CharacterQuestRepository>(
    svc: &QuestService<'_, R>,
    row: &VersionedCharacter,
    q: u64,
) -> VersionedCharacter {
    response(svc.start_trusted(row.state.owner(), version(row), quest(q)))
}
fn advance<R: CharacterQuestRepository>(
    svc: &QuestService<'_, R>,
    row: &VersionedCharacter,
    e: CharacterQuestEvent,
) -> Result<Response, E> {
    svc.advance_trusted(row.state.owner(), version(row), e)
}
fn before_final<R: CharacterQuestRepository>(
    svc: &QuestService<'_, R>,
    row: &VersionedCharacter,
) -> VersionedCharacter {
    let started = start(svc, row, PARENT);
    response(advance(
        svc,
        &started,
        event(&started, PARENT, 0, 11, npc()),
    ))
}
fn assert_completed(row: &VersionedCharacter, child_started: bool) {
    assert_eq!(row.revision, if child_started { 4 } else { 3 });
    assert_eq!(row.state.gold(), 110);
    assert_eq!(row.state.inventory().quantity(item(INPUT)), 0);
    assert_eq!(row.state.inventory().quantity(item(OUTPUT)), 3);
    assert_eq!(
        row.state.quests().progress(quest(PARENT)),
        Some(QuestProgress::Completed)
    );
    assert_eq!(
        row.state.quests().progress(quest(CHILD)),
        child_started.then_some(QuestProgress::Active { next_step: 0 })
    );
    assert_eq!(
        row.state.quests().consumed_events().collect::<Vec<_>>(),
        vec![nz(11), nz(12)]
    );
    assert_eq!(
        row.state.fatigue(),
        role(row.state.id().get(), 100, 2).fatigue()
    );
}

#[test]
fn synthetic_quest_catalog_matches_existing_atomic_domain_rules() {
    let store = MemoryCharacterRepository::default();
    let catalog = catalog(10);
    let rules = rules(1);
    let svc = QuestService::new(&store, &catalog, &rules);
    let initial = store.create(role(11000, 100, 2)).unwrap();
    assert_eq!(
        svc.start_trusted(owner(501), version(&initial), quest(CHILD)),
        Err(E::InvalidCommand)
    );
    let first = before_final(&svc, &initial);
    let completed = response(advance(
        &svc,
        &first,
        event(&first, PARENT, 1, 12, object()),
    ));
    assert_completed(&completed, false);
    let child = start(&svc, &completed, CHILD);
    assert_completed(&child, true);
    assert_eq!(read(&store, &initial), child);
}

#[test]
#[ignore = "requires a sixth fresh explicitly authorized synthetic v1 quest fixture"]
fn mysql84_v1_quest_service_contract() {
    let canonical = catalog(10);
    let inventory_rules = rules(1);
    let store = MysqlCharacterRepository::open(config(), &inventory_rules, &canonical).unwrap();
    let other = MysqlCharacterRepository::open(config(), &inventory_rules, &canonical).unwrap();
    let svc = QuestService::new(&store, &canonical, &inventory_rules);
    let initial = store.create(role(11000, 100, 2)).unwrap();
    assert_eq!(
        svc.start_trusted(owner(502), version(&initial), quest(PARENT)),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.start_trusted(owner(501), version(&initial), quest(CHILD)),
        Err(E::InvalidCommand)
    );
    assert_eq!(
        QuestService::new(&store, &catalog(999), &inventory_rules).start_trusted(
            owner(501),
            version(&initial),
            quest(PARENT)
        ),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &initial), initial);

    let first = before_final(&svc, &initial);
    assert_eq!(
        first.state.quests().progress(quest(PARENT)),
        Some(QuestProgress::Active { next_step: 1 })
    );
    assert_eq!(read(&other, &initial), first);
    let finish = event(&first, PARENT, 1, 12, object());
    assert_eq!(
        svc.advance_trusted(
            owner(501),
            version(&first),
            CharacterQuestEvent {
                character: id(11001),
                ..finish
            }
        ),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        advance(&svc, &first, event(&first, PARENT, 1, 12, npc())),
        Err(E::InvalidCommand)
    );
    assert_eq!(
        advance(&svc, &first, event(&first, PARENT, 0, 12, object())),
        Err(E::InvalidCommand)
    );
    assert_eq!(
        QuestService::new(&store, &catalog(999), &inventory_rules).advance_trusted(
            owner(501),
            version(&first),
            finish
        ),
        Err(E::Unavailable)
    );
    assert_eq!(
        QuestService::new(&store, &canonical, &rules(2)).advance_trusted(
            owner(501),
            version(&first),
            finish
        ),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &initial), first);
    // Same real role revision, two actual connections: exactly one completion/reward.
    let gate = Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            gate.wait();
            advance(&svc, &first, finish)
        });
        let b = scope.spawn(|| {
            gate.wait();
            QuestService::new(&other, &canonical, &inventory_rules).advance_trusted(
                owner(501),
                version(&first),
                finish,
            )
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let winner = response(results.into_iter().find(Result::is_ok).unwrap());
    let stored = read(&other, &initial);
    assert_eq!(stored, winner);
    assert_completed(&stored, false);
    assert_eq!(advance(&svc, &first, finish), Err(E::Conflict));
    let child = start(&svc, &stored, CHILD);
    assert_eq!(
        advance(&svc, &child, event(&child, CHILD, 0, 12, npc())),
        Err(E::Conflict)
    );
    assert_completed(&child, true);
    assert_eq!(read(&other, &initial), child);

    for (n, gold, amount, error) in [
        (11001, 100, 0, E::InsufficientItems),
        (11002, 100, 3, E::CapacityExceeded),
        (11003, u64::MAX, 2, E::Overflow),
    ] {
        let initial = store.create(role(n, gold, amount)).unwrap();
        let first = before_final(&svc, &initial);
        for _ in 0..2 {
            assert_eq!(
                advance(&svc, &first, event(&first, PARENT, 1, 12, object())),
                Err(error)
            );
            assert_eq!(read(&other, &initial), first);
        }
    }

    // Aggregate-only quest rewards cannot bypass a known native slot state.
    let mut native = role(11004, 100, 0);
    native
        .initialize_native_bag(NativeBagState::restore(0, vec![], [], [], nz(10)).unwrap())
        .unwrap();
    native
        .initialize_native_wear(NativeWearState::empty())
        .unwrap();
    let initial = store.create(native).unwrap();
    let first = before_final(&svc, &initial);
    assert_eq!(
        advance(&svc, &first, event(&first, PARENT, 1, 12, object())),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &initial), first);

    // Existing fixture trigger blocks role 900 UPDATE. Seed a fully known synthetic journal
    // directly from fixture state, so the actual completion would debit materials/grant rewards.
    let seeded = role(900, 100, 2).with_restored_quests(
        QuestJournal::restore(
            &canonical,
            [(quest(PARENT), QuestProgress::Active { next_step: 1 })],
            [nz(11)],
        )
        .unwrap(),
    );
    let row = store.create(seeded).unwrap();
    assert_eq!(
        advance(&svc, &row, event(&row, PARENT, 1, 12, object())),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &row), row);
    println!("MYSQL84_V1_QUEST_SERVICE_CONTRACT_PASS");
}

#[test]
#[ignore = "requires actual restart of the same sixth synthetic v1 quest fixture"]
fn mysql84_v1_quest_service_restart_persistence() {
    let catalog = catalog(10);
    let rules = rules(1);
    let store = MysqlCharacterRepository::open(config(), &rules, &catalog).unwrap();
    let svc = QuestService::new(&store, &catalog, &rules);
    let child = store.load(owner(501), id(11000)).unwrap();
    assert_completed(&child, true);
    assert_eq!(
        advance(&svc, &child, event(&child, CHILD, 0, 12, npc())),
        Err(E::Conflict)
    );
    assert_eq!(read(&store, &child), child);
    for (n, gold, quantity, revision) in [
        (11001, 100, 0, 2),
        (11002, 100, 3, 2),
        (11003, u64::MAX, 2, 2),
        (900, 100, 2, 0),
    ] {
        let initial = role(n, gold, quantity).with_restored_quests(
            QuestJournal::restore(
                &catalog,
                [(quest(PARENT), QuestProgress::Active { next_step: 1 })],
                [nz(11)],
            )
            .unwrap(),
        );
        assert_eq!(
            store.load(owner(501), id(n)).unwrap(),
            VersionedCharacter {
                state: initial,
                revision
            }
        );
    }
    let row = store.load(owner(501), id(11004)).unwrap();
    assert_eq!(row.revision, 2);
    assert_eq!(row.state.gold(), 100);
    assert_eq!(
        row.state.quests().progress(quest(PARENT)),
        Some(QuestProgress::Active { next_step: 1 })
    );
    assert_eq!(
        row.state.quests().consumed_events().collect::<Vec<_>>(),
        vec![nz(11)]
    );
    assert!(row.state.native_bag().is_some());
    assert!(row.state.native_wear().is_some());
    println!("MYSQL84_V1_QUEST_SERVICE_RESTART_PASS");
}
