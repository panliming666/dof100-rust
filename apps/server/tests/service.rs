use dof100_domain::{
    AccountId, Character, CharacterId, InventoryRules, ItemChange, ItemId, Product, ProductCatalog,
    ProductId, PurchaseLine,
};
use dof100_server::{CharacterRef, CharacterService, Command, ErrorCode, Response};
use dof100_storage::{
    CharacterRepository, CharacterVersion, GoldTransfer, MemoryCharacterRepository,
    VersionedCharacter,
};
use std::sync::{Arc, Barrier};
use std::thread;

fn account(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn character(id: u64) -> CharacterId {
    CharacterId::new(id).unwrap()
}
fn item(id: u64) -> ItemId {
    ItemId::new(id).unwrap()
}
fn product(id: u64) -> ProductId {
    ProductId::new(id).unwrap()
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
fn reference(owner: u64, id: u64) -> CharacterRef {
    CharacterRef {
        owner: account(owner),
        id: character(id),
    }
}
fn catalog() -> ProductCatalog {
    ProductCatalog::new([Product {
        id: product(1),
        item: item(1),
        gold_per_unit: 5,
        items_per_unit: 2,
    }])
    .unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(1, [(item(1), 4)]).unwrap()
}
fn purchase(expected: CharacterVersion, units: u64) -> Command {
    Command::Purchase {
        expected,
        lines: vec![PurchaseLine {
            product: product(1),
            units,
        }],
    }
}

#[test]
fn read_own_character_and_hide_foreign_existence() {
    let store = MemoryCharacterRepository::default();
    let own = row(&store, 1, 1, 40);
    let foreign = row(&store, 2, 2, 500);
    let catalog = catalog();
    let rules = rules();
    let service = CharacterService::new(&store, &catalog, &rules);
    assert_eq!(
        service.execute(account(1), Command::Read(reference(1, 1))),
        Ok(Response::Character(own))
    );
    for r in [
        reference(1, 2),
        reference(2, 2),
        reference(1, 99),
        reference(2, 99),
    ] {
        assert_eq!(
            service.execute(account(1), Command::Read(r)),
            Err(ErrorCode::CharacterUnavailable)
        );
    }
    assert_eq!(store.load(account(2), character(2)).unwrap(), foreign);
}

#[test]
fn purchase_maps_success_and_conflict_and_does_not_duplicate() {
    let store = MemoryCharacterRepository::default();
    let own = row(&store, 1, 1, 40);
    let catalog = catalog();
    let rules = rules();
    let service = CharacterService::new(&store, &catalog, &rules);
    let expected = version(&own);
    let result = service.execute(account(1), purchase(expected, 2)).unwrap();
    let Response::Purchased {
        character,
        gold_spent,
    } = result
    else {
        panic!("wrong response")
    };
    assert_eq!(
        (
            gold_spent,
            character.revision,
            character.state.gold(),
            character.state.inventory().quantity(item(1))
        ),
        (10, 1, 30, 4)
    );
    assert_eq!(
        service.execute(account(1), purchase(expected, 2)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(account(1), expected.id).unwrap(), character);
}

#[test]
fn malformed_purchase_and_domain_failures_return_stable_codes() {
    let store = MemoryCharacterRepository::default();
    let own = row(&store, 1, 1, 20);
    let catalog = catalog();
    let rules = rules();
    let service = CharacterService::new(&store, &catalog, &rules);
    let expected = version(&own);
    for (cmd, code) in [
        (purchase(expected, 0), ErrorCode::InvalidCommand),
        (purchase(expected, 3), ErrorCode::CapacityExceeded),
        (purchase(expected, 5), ErrorCode::InsufficientGold),
        (purchase(expected, u64::MAX), ErrorCode::Overflow),
        (
            Command::Purchase {
                expected,
                lines: vec![PurchaseLine {
                    product: product(99),
                    units: 1,
                }],
            },
            ErrorCode::InvalidCommand,
        ),
        (
            Command::Purchase {
                expected,
                lines: vec![],
            },
            ErrorCode::InvalidCommand,
        ),
    ] {
        assert_eq!(service.execute(account(1), cmd), Err(code));
        assert_eq!(store.load(account(1), expected.id).unwrap(), own);
    }
}

#[test]
fn foreign_purchase_inventory_and_transfer_are_uniformly_rejected_before_mutation() {
    let store = MemoryCharacterRepository::default();
    let own = row(&store, 1, 1, 40);
    let foreign = row(&store, 2, 2, 500);
    let catalog = catalog();
    let rules = rules();
    let service = CharacterService::new(&store, &catalog, &rules);
    let fake = CharacterVersion {
        owner: account(1),
        ..version(&foreign)
    };
    for key in [
        version(&foreign),
        fake,
        CharacterVersion {
            id: character(99),
            ..fake
        },
    ] {
        assert_eq!(
            service.execute(account(1), purchase(key, 2)),
            Err(ErrorCode::CharacterUnavailable)
        );
        assert_eq!(
            service.apply_trusted_inventory(
                account(1),
                key,
                &[ItemChange::Grant {
                    item: item(1),
                    quantity: 1
                }]
            ),
            Err(ErrorCode::CharacterUnavailable)
        );
        assert_eq!(
            service.execute(
                account(1),
                Command::TransferGold(GoldTransfer {
                    source: version(&own),
                    target: key,
                    amount: 1
                })
            ),
            Err(ErrorCode::CharacterUnavailable)
        );
    }
    assert_eq!(store.load(account(1), own.state.id()).unwrap(), own);
    assert_eq!(store.load(account(2), foreign.state.id()).unwrap(), foreign);
}

#[test]
fn same_account_transfer_commits_both_but_only_returns_source() {
    let store = MemoryCharacterRepository::default();
    let own = row(&store, 1, 1, 40);
    let target = row(&store, 2, 1, 50);
    let catalog = catalog();
    let rules = rules();
    let service = CharacterService::new(&store, &catalog, &rules);
    let request = GoldTransfer {
        source: version(&own),
        target: version(&target),
        amount: 10,
    };
    for (bad, code) in [
        (
            GoldTransfer {
                amount: 0,
                ..request
            },
            ErrorCode::InvalidCommand,
        ),
        (
            GoldTransfer {
                target: request.source,
                ..request
            },
            ErrorCode::InvalidCommand,
        ),
        (
            GoldTransfer {
                amount: 41,
                ..request
            },
            ErrorCode::InsufficientGold,
        ),
    ] {
        assert_eq!(
            service.execute(account(1), Command::TransferGold(bad)),
            Err(code)
        );
    }
    let Response::Transferred { source } = service
        .execute(account(1), Command::TransferGold(request))
        .unwrap()
    else {
        panic!("wrong response")
    };
    let committed_target = store.load(account(1), target.state.id()).unwrap();
    assert_eq!(
        (
            source.state.gold(),
            source.revision,
            committed_target.state.gold(),
            committed_target.revision
        ),
        (30, 1, 60, 1)
    );
    assert_eq!(
        service.execute(account(1), Command::TransferGold(request)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(account(1), source.state.id()).unwrap(), source);
    assert_eq!(
        store.load(account(1), target.state.id()).unwrap(),
        committed_target
    );
}

#[test]
fn internal_inventory_uses_same_revision_as_normal_purchase() {
    let store = MemoryCharacterRepository::default();
    let own = row(&store, 1, 1, 40);
    let catalog = catalog();
    let rules = rules();
    let service = CharacterService::new(&store, &catalog, &rules);
    let expected = version(&own);
    assert_eq!(
        service.apply_trusted_inventory(
            account(1),
            expected,
            &[ItemChange::Deduct {
                item: item(1),
                quantity: 1
            }]
        ),
        Err(ErrorCode::InsufficientItems)
    );
    let Response::Character(next) = service
        .apply_trusted_inventory(
            account(1),
            expected,
            &[ItemChange::Grant {
                item: item(1),
                quantity: 2,
            }],
        )
        .unwrap()
    else {
        panic!("wrong response")
    };
    assert_eq!(next.revision, 1);
    assert_eq!(
        service.execute(account(1), purchase(expected, 1)),
        Err(ErrorCode::Conflict)
    );
    let Response::Purchased { character, .. } = service
        .execute(account(1), purchase(version(&next), 1))
        .unwrap()
    else {
        panic!("wrong response")
    };
    assert_eq!(
        (
            character.revision,
            character.state.gold(),
            character.state.inventory().quantity(item(1))
        ),
        (2, 35, 4)
    );
}

#[test]
fn concurrent_service_commands_commit_once() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let own = row(&store, 1, 1, 40);
    let expected = version(&own);
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                let catalog = catalog();
                let rules = rules();
                let service = CharacterService::new(&*store, &catalog, &rules);
                barrier.wait();
                service.execute(account(1), purchase(expected, 1))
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
    let result = store.load(account(1), expected.id).unwrap();
    assert_eq!(
        (
            result.revision,
            result.state.gold(),
            result.state.inventory().quantity(item(1))
        ),
        (1, 35, 2)
    );
}
