use dof100_domain::{Inventory, InventoryError, InventoryRules, ItemChange, ItemId};

fn item(id: u64) -> ItemId {
    ItemId::new(id).unwrap()
}
fn grant(item: ItemId, quantity: u64) -> ItemChange {
    ItemChange::Grant { item, quantity }
}
fn deduct(item: ItemId, quantity: u64) -> ItemChange {
    ItemChange::Deduct { item, quantity }
}

#[test]
fn duplicate_lines_and_freed_capacity_are_combined_atomically() {
    let (a, b) = (item(1), item(2));
    let rules = InventoryRules::new(2, [(a, 5), (b, 3)]).unwrap();
    let mut inventory = Inventory::default();
    inventory
        .apply_batch(&rules, &[grant(a, 3), grant(a, 2), grant(b, 3)])
        .unwrap();
    assert_eq!((inventory.quantity(a), inventory.quantity(b)), (5, 3));
    assert_eq!(inventory.occupied_slots(&rules).unwrap(), 2);
    // Request order does not require temporary excess slots; final state is checked after deductions.
    inventory
        .apply_batch(&rules, &[grant(b, 3), deduct(a, 2), deduct(a, 3)])
        .unwrap();
    assert_eq!((inventory.quantity(a), inventory.quantity(b)), (0, 6));
    assert_eq!(inventory.counts().collect::<Vec<_>>(), vec![(b, 6)]);
    assert_eq!(inventory.occupied_slots(&rules).unwrap(), 2);
}

#[test]
fn never_funds_a_deduction_with_same_batch_grants_and_rejects_invalid_requests() {
    let (a, b) = (item(1), item(2));
    let rules = InventoryRules::new(1, [(a, 3)]).unwrap();
    let mut inventory = Inventory::default();
    assert_eq!(
        inventory.apply_batch(&rules, &[grant(a, 3), deduct(a, 1)]),
        Err(InventoryError::InsufficientQuantity(a))
    );
    assert_eq!(
        inventory.apply_batch(&rules, &[]),
        Err(InventoryError::EmptyBatch)
    );
    assert_eq!(
        inventory.apply_batch(&rules, &[grant(a, 0)]),
        Err(InventoryError::ZeroQuantity(a))
    );
    assert_eq!(
        inventory.apply_batch(&rules, &[deduct(b, 1)]),
        Err(InventoryError::MissingRule(b))
    );
    assert_eq!(inventory, Inventory::default());
    assert_eq!(ItemId::new(0), Err(InventoryError::ZeroItemId));
    assert_eq!(
        InventoryRules::new(1, [(a, 0)]),
        Err(InventoryError::ZeroStackLimit(a))
    );
    assert_eq!(
        InventoryRules::new(1, [(a, 1), (a, 2)]),
        Err(InventoryError::DuplicateRule(a))
    );
}

#[test]
fn quantity_and_aggregate_overflow_never_leave_partial_grants() {
    let (a, b) = (item(1), item(2));
    let rules = InventoryRules::new(2, [(a, u64::MAX), (b, u64::MAX)]).unwrap();
    let mut inventory = Inventory::from_counts(&rules, [(a, u64::MAX)]).unwrap();
    let original = inventory.clone();
    assert_eq!(
        inventory.apply_batch(&rules, &[grant(b, 8), grant(a, 1)]),
        Err(InventoryError::QuantityOverflow(a))
    );
    assert_eq!(inventory, original);
    assert_eq!(
        inventory.apply_batch(&rules, &[grant(b, u64::MAX), grant(b, 1)]),
        Err(InventoryError::QuantityOverflow(b))
    );
    assert_eq!(inventory, original);
    assert_eq!(inventory.occupied_slots(&rules).unwrap(), 1);
}

#[test]
fn capacity_depends_on_configured_stack_limit_and_failure_is_atomic() {
    let (a, b) = (item(1), item(2));
    let rules = InventoryRules::new(2, [(a, 3), (b, 2)]).unwrap();
    let mut inventory = Inventory::from_counts(&rules, [(a, 3)]).unwrap();
    assert_eq!(inventory.occupied_slots(&rules).unwrap(), 1);
    inventory.apply_batch(&rules, &[grant(a, 1)]).unwrap();
    assert_eq!(inventory.occupied_slots(&rules).unwrap(), 2);
    let original = inventory.clone();
    assert_eq!(
        inventory.apply_batch(&rules, &[deduct(a, 1), grant(b, 3)]),
        Err(InventoryError::CapacityExceeded { capacity: 2 })
    );
    assert_eq!(inventory, original);
    let zero_capacity = InventoryRules::new(0, [(b, 1)]).unwrap();
    let mut empty = Inventory::default();
    assert_eq!(
        empty.apply_batch(&zero_capacity, &[grant(b, 1)]),
        Err(InventoryError::CapacityExceeded { capacity: 0 })
    );
    assert_eq!(empty, Inventory::default());
}

#[test]
fn restoration_checks_duplicates_unknown_items_and_capacity() {
    let (a, b) = (item(1), item(2));
    let rules = InventoryRules::new(2, [(a, 3)]).unwrap();
    assert_eq!(
        Inventory::from_counts(&rules, [(a, 1), (a, 2)]),
        Err(InventoryError::DuplicateItem(a))
    );
    assert_eq!(
        Inventory::from_counts(&rules, [(a, 0)]),
        Err(InventoryError::ZeroQuantity(a))
    );
    assert_eq!(
        Inventory::from_counts(&rules, [(b, 1)]),
        Err(InventoryError::MissingRule(b))
    );
    assert_eq!(
        Inventory::from_counts(&rules, [(a, u64::MAX)]),
        Err(InventoryError::CapacityExceeded { capacity: 2 })
    );
}

#[test]
fn restored_character_keeps_validated_inventory_and_original_wallet() {
    use dof100_domain::{AccountId, Character, CharacterId};
    let a = item(1);
    let rules = InventoryRules::new(2, [(a, 3)]).unwrap();
    let inventory = Inventory::from_counts(&rules, [(a, 4)]).unwrap();
    let restored = Character::restore_with_inventory(
        CharacterId::new(1).unwrap(),
        AccountId::new(2).unwrap(),
        "合成恢复".into(),
        10,
        112,
        inventory.clone(),
    )
    .unwrap();
    assert_eq!((restored.level(), restored.gold()), (10, 112));
    assert_eq!(restored.inventory(), &inventory);
    assert_eq!(restored.inventory().occupied_slots(&rules).unwrap(), 2);
}
