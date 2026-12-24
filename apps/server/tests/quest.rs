use dof100_domain::{
    AccountId, Character, CharacterId, InventoryRules, ItemChange, ItemId, QuestCatalog,
    QuestDefinition, QuestError, QuestId, QuestProgress, QuestSignal, QuestStep,
    VerifiedQuestEvent,
};
use dof100_server::{CharacterQuestEvent, ErrorCode, QuestService, Response};
use dof100_storage::{
    CharacterInventoryRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    VersionedCharacter,
};
use std::{
    num::NonZeroU64,
    sync::{Arc, Barrier},
    thread,
};

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn account(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn character(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u64) -> ItemId {
    ItemId::new(n).unwrap()
}
fn quest(n: u64) -> QuestId {
    QuestId::new(n).unwrap()
}
fn npc() -> QuestSignal {
    QuestSignal::NpcDialogue(nz(1))
}
fn object() -> QuestSignal {
    QuestSignal::ObjectInteraction(nz(2))
}
fn step(signal: QuestSignal) -> QuestStep {
    QuestStep {
        signal,
        materials: vec![],
        rewards: vec![],
        reward_gold: 0,
    }
}
fn definitions() -> Vec<QuestDefinition> {
    vec![
        QuestDefinition {
            id: quest(1),
            prerequisites: vec![],
            steps: vec![
                step(npc()),
                QuestStep {
                    signal: object(),
                    materials: vec![(item(1), 2)],
                    rewards: vec![(item(2), 3)],
                    reward_gold: 10,
                },
            ],
        },
        QuestDefinition {
            id: quest(2),
            prerequisites: vec![quest(1)],
            steps: vec![QuestStep {
                signal: npc(),
                rewards: vec![(item(1), 1)],
                ..step(npc())
            }],
        },
    ]
}
fn catalog() -> QuestCatalog {
    QuestCatalog::new(definitions()).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(1, [(item(1), 3), (item(2), 3)]).unwrap()
}
fn row(store: &MemoryCharacterRepository, id: u64, owner: u64, gold: u64) -> VersionedCharacter {
    store
        .create(
            Character::restore(character(id), account(owner), format!("合成{id}"), 1, gold)
                .unwrap(),
        )
        .unwrap()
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
    index: usize,
    id: u64,
    signal: QuestSignal,
) -> CharacterQuestEvent {
    CharacterQuestEvent {
        owner: row.state.owner(),
        character: row.state.id(),
        quest: quest(q),
        step: index,
        event: VerifiedQuestEvent { id: nz(id), signal },
    }
}
fn response(result: Result<Response, ErrorCode>) -> VersionedCharacter {
    let Response::Character(row) = result.unwrap() else {
        panic!("unexpected response")
    };
    row
}
fn read(store: &MemoryCharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn start(
    service: &QuestService<'_, MemoryCharacterRepository>,
    row: &VersionedCharacter,
    q: u64,
) -> VersionedCharacter {
    response(service.start_trusted(row.state.owner(), version(row), quest(q)))
}
fn advance(
    service: &QuestService<'_, MemoryCharacterRepository>,
    row: &VersionedCharacter,
    q: u64,
    index: usize,
    id: u64,
    signal: QuestSignal,
) -> VersionedCharacter {
    response(service.advance_trusted(
        row.state.owner(),
        version(row),
        event(row, q, index, id, signal),
    ))
}
fn grant(
    store: &MemoryCharacterRepository,
    row: &VersionedCharacter,
    quantity: u64,
) -> VersionedCharacter {
    store
        .apply_inventory_batch(
            version(row),
            &rules(),
            &[ItemChange::Grant {
                item: item(1),
                quantity,
            }],
        )
        .unwrap()
}

#[test]
fn catalog_rejects_unknown_and_cyclic_prerequisites_and_bad_steps() {
    let mut defs = definitions();
    defs[0].prerequisites = vec![quest(2)];
    assert_eq!(QuestCatalog::new(defs), Err(QuestError::InvalidDefinition));
    let mut defs = definitions();
    defs[0].prerequisites = vec![quest(99)];
    assert_eq!(QuestCatalog::new(defs), Err(QuestError::InvalidDefinition));
    let mut defs = definitions();
    defs[1].prerequisites = vec![quest(1), quest(1)];
    assert_eq!(QuestCatalog::new(defs), Err(QuestError::InvalidDefinition));
    let mut defs = definitions();
    defs[0].steps.clear();
    assert_eq!(QuestCatalog::new(defs), Err(QuestError::InvalidDefinition));
    let mut defs = definitions();
    defs[0].steps[0].materials.push((item(1), 0));
    assert_eq!(QuestCatalog::new(defs), Err(QuestError::InvalidDefinition));
    let mut defs = definitions();
    defs[1].id = quest(1);
    assert_eq!(QuestCatalog::new(defs), Err(QuestError::InvalidDefinition));
}

#[test]
fn completes_ordered_parent_then_activates_child_and_settles_material_reward() {
    let store = MemoryCharacterRepository::default();
    let initial = row(&store, 1, 1, 100);
    let catalog = catalog();
    let rules = rules();
    let service = QuestService::new(&store, &catalog, &rules);
    let initial = grant(&store, &initial, 2);
    assert_eq!(
        service.start_trusted(account(1), version(&initial), quest(2)),
        Err(ErrorCode::InvalidCommand)
    );
    let started = start(&service, &initial, 1);
    assert_eq!(
        started.state.quests().progress(quest(1)),
        Some(QuestProgress::Active { next_step: 0 })
    );
    let first = advance(&service, &started, 1, 0, 1, npc());
    assert_eq!(
        first.state.quests().progress(quest(1)),
        Some(QuestProgress::Active { next_step: 1 })
    );
    let completed = advance(&service, &first, 1, 1, 2, object());
    assert_eq!(
        completed.state.quests().progress(quest(1)),
        Some(QuestProgress::Completed)
    );
    assert_eq!(
        (
            completed.state.inventory().quantity(item(1)),
            completed.state.inventory().quantity(item(2)),
            completed.state.gold(),
            completed.revision
        ),
        (0, 3, 110, 4)
    );
    let child = start(&service, &completed, 2);
    assert_eq!(
        child.state.quests().progress(quest(2)),
        Some(QuestProgress::Active { next_step: 0 })
    );
    assert_eq!(read(&store, &child), child);
}

#[test]
fn inactive_wrong_order_wrong_npc_or_object_and_repeated_event_are_rejected() {
    let store = MemoryCharacterRepository::default();
    let initial = row(&store, 1, 1, 100);
    let catalog = catalog();
    let rules = rules();
    let service = QuestService::new(&store, &catalog, &rules);
    assert_eq!(
        service.advance_trusted(
            account(1),
            version(&initial),
            event(&initial, 1, 0, 1, npc())
        ),
        Err(ErrorCode::InvalidCommand)
    );
    let started = start(&service, &initial, 1);
    for (index, signal) in [
        (1, object()),
        (0, object()),
        (0, QuestSignal::NpcDialogue(nz(99))),
    ] {
        assert_eq!(
            service.advance_trusted(
                account(1),
                version(&started),
                event(&started, 1, index, 1, signal)
            ),
            Err(ErrorCode::InvalidCommand)
        );
        assert_eq!(read(&store, &started), started);
    }
    let first = advance(&service, &started, 1, 0, 1, npc());
    assert_eq!(
        service.advance_trusted(
            account(1),
            version(&first),
            event(&first, 1, 1, 1, object())
        ),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(
        service.advance_trusted(
            account(1),
            version(&started),
            event(&started, 1, 0, 1, npc())
        ),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(
        service.start_trusted(account(1), version(&first), quest(1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&store, &first), first);
}

#[test]
fn missing_material_and_capacity_failures_leave_journal_event_gold_and_inventory_unchanged() {
    for quantity in [0, 3] {
        let store = MemoryCharacterRepository::default();
        let initial = row(&store, 1, 1, 100);
        let catalog = catalog();
        let rules = rules();
        let service = QuestService::new(&store, &catalog, &rules);
        let initial = if quantity == 0 {
            initial
        } else {
            grant(&store, &initial, quantity)
        };
        let started = start(&service, &initial, 1);
        let first = advance(&service, &started, 1, 0, 1, npc());
        let e = event(&first, 1, 1, 2, object());
        let code = if quantity == 0 {
            ErrorCode::InsufficientItems
        } else {
            ErrorCode::CapacityExceeded
        };
        assert_eq!(
            service.advance_trusted(account(1), version(&first), e),
            Err(code)
        );
        assert_eq!(read(&store, &first), first);
        assert_eq!(
            service.advance_trusted(account(1), version(&first), e),
            Err(code)
        ); // 失败未消费事件
    }
}

#[test]
fn gold_overflow_rolls_back_material_reward_and_progress() {
    let store = MemoryCharacterRepository::default();
    let initial = row(&store, 1, 1, u64::MAX);
    let catalog = catalog();
    let rules = rules();
    let service = QuestService::new(&store, &catalog, &rules);
    let initial = grant(&store, &initial, 2);
    let started = start(&service, &initial, 1);
    let first = advance(&service, &started, 1, 0, 1, npc());
    assert_eq!(
        service.advance_trusted(
            account(1),
            version(&first),
            event(&first, 1, 1, 2, object())
        ),
        Err(ErrorCode::Overflow)
    );
    assert_eq!(read(&store, &first), first);
}

#[test]
fn foreign_events_and_mismatched_character_fail_without_disclosure() {
    let store = MemoryCharacterRepository::default();
    let own = row(&store, 1, 1, 100);
    let foreign = row(&store, 2, 2, 200);
    let catalog = catalog();
    let rules = rules();
    let service = QuestService::new(&store, &catalog, &rules);
    let own = start(&service, &own, 1);
    let foreign = start(&service, &foreign, 1);
    for (key, e) in [
        (version(&foreign), event(&foreign, 1, 0, 1, npc())),
        (version(&own), event(&foreign, 1, 0, 1, npc())),
        (
            version(&own),
            CharacterQuestEvent {
                owner: account(1),
                ..event(&foreign, 1, 0, 1, npc())
            },
        ),
        (
            CharacterVersion {
                owner: account(1),
                ..version(&foreign)
            },
            CharacterQuestEvent {
                owner: account(1),
                ..event(&foreign, 1, 0, 1, npc())
            },
        ),
    ] {
        assert_eq!(
            service.advance_trusted(account(1), key, e),
            Err(ErrorCode::CharacterUnavailable)
        );
    }
    assert_eq!(
        service.start_trusted(account(1), version(&foreign), quest(1)),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(read(&store, &own), own);
    assert_eq!(read(&store, &foreign), foreign);
}

#[test]
fn concurrent_events_commit_only_once_and_completed_quest_cannot_reward_again() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = row(&store, 1, 1, 100);
    let catalog = catalog();
    let rules = rules();
    let service = QuestService::new(&*store, &catalog, &rules);
    let initial = grant(&store, &initial, 2);
    let started = start(&service, &initial, 1);
    let first = advance(&service, &started, 1, 0, 1, npc());
    let key = version(&first);
    let e = event(&first, 1, 1, 2, object());
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            let catalog = &catalog;
            let rules = &rules;
            // Scoped threads borrow fixed catalog and rules.
            (store, barrier, catalog, rules)
        })
        .collect();
    let outcomes = thread::scope(|scope| {
        let workers: Vec<_> = workers
            .into_iter()
            .map(|(store, barrier, catalog, rules)| {
                scope.spawn(move || {
                    let svc = QuestService::new(&*store, catalog, rules);
                    barrier.wait();
                    svc.advance_trusted(account(1), key, e)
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
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let completed = read(&store, &first);
    assert_eq!(
        (
            completed.state.gold(),
            completed.state.inventory().quantity(item(2)),
            completed.revision
        ),
        (110, 3, 4)
    );
    assert_eq!(
        service.advance_trusted(
            account(1),
            version(&completed),
            event(&completed, 1, 1, 3, object())
        ),
        Err(ErrorCode::InvalidCommand)
    );
    let child = start(&service, &completed, 2);
    assert_eq!(
        service.advance_trusted(account(1), version(&child), event(&child, 2, 0, 2, npc())),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&store, &child), child);
}
