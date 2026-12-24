use dof100_domain::{
    AccountId, Character, CharacterId, InventoryError, InventoryRules, ItemId, Product,
    ProductCatalog, ProductId, PurchaseError, PurchaseLine,
};
use dof100_storage::{
    CharacterPurchaseRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    PurchaseTransactionError, StoreError, VersionedCharacter,
};
use std::{
    sync::{Arc, Barrier},
    thread,
};

fn id(n: u64) -> ProductId {
    ProductId::new(n).unwrap()
}
fn item(n: u64) -> ItemId {
    ItemId::new(n).unwrap()
}
fn product(n: u64, item_id: u64, price: u64, count: u64) -> Product {
    Product {
        id: id(n),
        item: item(item_id),
        gold_per_unit: price,
        items_per_unit: count,
    }
}
fn line(n: u64, units: u64) -> PurchaseLine {
    PurchaseLine {
        product: id(n),
        units,
    }
}
fn state(gold: u64) -> Character {
    Character::restore(
        CharacterId::new(1).unwrap(),
        AccountId::new(1).unwrap(),
        "合成角色".into(),
        1,
        gold,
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
fn catalog() -> ProductCatalog {
    ProductCatalog::new([
        product(1, 1, 10, 2),
        product(2, 2, 15, 3),
        product(3, 1, 5, 1),
    ])
    .unwrap()
}
fn rules(capacity: u32) -> InventoryRules {
    InventoryRules::new(capacity, [(item(1), 5), (item(2), 3)]).unwrap()
}
fn assert_failed(
    gold: u64,
    catalog: &ProductCatalog,
    rules: &InventoryRules,
    lines: &[PurchaseLine],
    expected: PurchaseError,
) {
    let mut local = state(gold);
    let original = local.clone();
    assert_eq!(local.purchase(catalog, rules, lines), Err(expected));
    assert_eq!(local, original);
    let store = MemoryCharacterRepository::default();
    let initial = store.create(original).unwrap();
    let key = version(&initial);
    assert_eq!(
        store.purchase(key, catalog, rules, lines),
        Err(PurchaseTransactionError::Domain(expected))
    );
    assert_eq!(store.load(key.owner, key.id).unwrap(), initial);
}

#[test]
fn trusted_catalog_rejects_invalid_entries() {
    assert_eq!(ProductId::new(0), Err(PurchaseError::ZeroProductId));
    assert_eq!(
        ProductCatalog::new([product(1, 1, 0, 2)]),
        Err(PurchaseError::InvalidProduct(id(1)))
    );
    assert_eq!(
        ProductCatalog::new([product(1, 1, 1, 0)]),
        Err(PurchaseError::InvalidProduct(id(1)))
    );
    assert_eq!(
        ProductCatalog::new([product(1, 1, 1, 1), product(1, 2, 2, 2)]),
        Err(PurchaseError::DuplicateProduct(id(1)))
    );
}
#[test]
fn multiple_lines_share_one_commit_and_replay_is_rejected() {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(state(100)).unwrap();
    let key = version(&initial);
    let lines = [line(1, 1), line(2, 1), line(1, 1), line(3, 1)];
    let receipt = store.purchase(key, &catalog(), &rules(2), &lines).unwrap();
    assert_eq!(
        (
            receipt.gold_spent,
            receipt.character.revision,
            receipt.character.state.gold()
        ),
        (40, 1, 60)
    );
    assert_eq!(receipt.character.state.inventory().quantity(item(1)), 5);
    assert_eq!(receipt.character.state.inventory().quantity(item(2)), 3);
    assert_eq!(
        store.purchase(key, &catalog(), &rules(2), &lines),
        Err(PurchaseTransactionError::Store(
            StoreError::RevisionConflict
        ))
    );
    assert_eq!(store.load(key.owner, key.id).unwrap(), receipt.character);
    let foreign = CharacterVersion {
        owner: AccountId::new(2).unwrap(),
        ..version(&receipt.character)
    };
    assert_eq!(
        store.purchase(foreign, &catalog(), &rules(2), &lines),
        Err(PurchaseTransactionError::Store(StoreError::NotFound))
    );
    assert_eq!(store.load(key.owner, key.id).unwrap(), receipt.character);
}
#[test]
fn empty_or_invalid_line_does_not_charge_or_deliver_anything() {
    for (lines, err) in [
        (vec![], PurchaseError::EmptyBasket),
        (
            vec![line(1, 1), line(2, 0)],
            PurchaseError::ZeroUnits(id(2)),
        ),
        (
            vec![line(1, 1), line(3, 1), line(4, 1)],
            PurchaseError::UnknownProduct(id(4)),
        ),
    ] {
        assert_failed(100, &catalog(), &rules(3), &lines, err);
    }
}
#[test]
fn inadequate_gold_or_capacity_rolls_back_both_assets() {
    let lines = [line(1, 1), line(2, 1)];
    assert_failed(
        24,
        &catalog(),
        &rules(2),
        &lines,
        PurchaseError::InsufficientGold,
    );
    assert_failed(
        25,
        &catalog(),
        &rules(1),
        &lines,
        PurchaseError::Inventory(InventoryError::CapacityExceeded { capacity: 1 }),
    );
}
#[test]
fn checked_price_multiplication_and_sum() {
    let catalog = ProductCatalog::new([product(1, 1, u64::MAX, 1), product(2, 2, 1, 1)]).unwrap();
    for lines in [vec![line(1, 2)], vec![line(1, 1), line(2, 1)]] {
        assert_failed(
            u64::MAX,
            &catalog,
            &rules(2),
            &lines,
            PurchaseError::PriceOverflow,
        );
    }
}
#[test]
fn checked_quantity_multiplication_and_aggregate() {
    let catalog = ProductCatalog::new([product(1, 1, 1, u64::MAX), product(2, 1, 1, 1)]).unwrap();
    let rules = InventoryRules::new(1, [(item(1), u64::MAX)]).unwrap();
    assert_failed(
        100,
        &catalog,
        &rules,
        &[line(1, 2)],
        PurchaseError::QuantityOverflow(id(1)),
    );
    assert_failed(
        100,
        &catalog,
        &rules,
        &[line(1, 1), line(2, 1)],
        PurchaseError::Inventory(InventoryError::QuantityOverflow(item(1))),
    );
}
#[test]
fn missing_inventory_rule_rejects_all_products() {
    let rules = InventoryRules::new(2, [(item(1), 5)]).unwrap();
    assert_failed(
        100,
        &catalog(),
        &rules,
        &[line(1, 1), line(2, 1)],
        PurchaseError::Inventory(InventoryError::MissingRule(item(2))),
    );
}
#[test]
fn existing_inventory_overflow_and_exact_balance_are_atomic() {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(state(2)).unwrap();
    let catalog = ProductCatalog::new([product(1, 1, 1, u64::MAX), product(2, 1, 1, 1)]).unwrap();
    let rules = InventoryRules::new(1, [(item(1), u64::MAX)]).unwrap();
    let first = store
        .purchase(version(&initial), &catalog, &rules, &[line(1, 1)])
        .unwrap()
        .character;
    assert_eq!(first.state.gold(), 1);
    let key = version(&first);
    assert_eq!(
        store.purchase(key, &catalog, &rules, &[line(2, 1)]),
        Err(PurchaseTransactionError::Domain(PurchaseError::Inventory(
            InventoryError::QuantityOverflow(item(1))
        )))
    );
    assert_eq!(store.load(key.owner, key.id).unwrap(), first);
    let store = MemoryCharacterRepository::default();
    let initial = store.create(state(10)).unwrap();
    let final_state = store
        .purchase(
            version(&initial),
            &crate::catalog(),
            &crate::rules(1),
            &[line(1, 1)],
        )
        .unwrap()
        .character;
    assert_eq!(final_state.state.gold(), 0);
    assert_eq!(final_state.state.inventory().quantity(item(1)), 2);
}
#[test]
fn concurrent_duplicate_purchase_commits_only_one_charge_and_grant() {
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store.create(state(100)).unwrap();
    let key = version(&initial);
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                store.purchase(key, &catalog(), &rules(2), &[line(1, 1), line(2, 1)])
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
            .filter(|result| **result
                == Err(PurchaseTransactionError::Store(
                    StoreError::RevisionConflict
                )))
            .count(),
        1
    );
    let final_state = store.load(key.owner, key.id).unwrap();
    assert_eq!((final_state.revision, final_state.state.gold()), (1, 75));
    assert_eq!(final_state.state.inventory().quantity(item(1)), 2);
    assert_eq!(final_state.state.inventory().quantity(item(2)), 3);
}
