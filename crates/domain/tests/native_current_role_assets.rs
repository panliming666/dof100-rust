use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::{BirthEquipmentPosition, NativeBirthItemLedger},
    native_current_role_assets::{
        NativeAssetPosition as Position, NativeAssetScope, NativeCurrentAssetError as E,
        NativeCurrentAssetObservation, NativeCurrentGearAttributes, NativeCurrentGearInstance,
        NativeCurrentGearMetadata, NativeCurrentRoleAssets, NativeCurrentSealRoll,
        NativeCurrentSlotLock, NativeCurrentStack, NativeCurrentStackMetadata,
        NativeObservedValue as Value, NativePlainEquipmentCraft, NativeRecordPresence as Presence,
        NativeStackTab,
    },
    native_fresh_role::plan_native_fresh_role,
    native_shared_materials::SharedMaterialKind,
    native_starter_equipment::starter_equipment_metadata,
};
use std::num::NonZeroU64;

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn scope() -> NativeAssetScope {
    NativeAssetScope {
        realm: NativeRealmKey::new(nz(1)),
        owner: AccountId::new(2).unwrap(),
        role: CharacterId::new(3).unwrap(),
        role_revision: 80,
        asset_revision: 5,
    }
}

fn attributes(durability: Value<u16>) -> NativeCurrentGearAttributes {
    NativeCurrentGearAttributes {
        durability,
        unsealed: Value::KnownAbsent,
        craft: Value::KnownAbsent,
        change_ability: Presence::KnownAbsent,
        other_records: Presence::KnownAbsent,
    }
}

fn starters() -> Vec<NativeCurrentGearInstance> {
    let profile = plan_native_fresh_role(9, 0, 0).unwrap();
    NativeBirthItemLedger::from_starter(profile.starter_equipment())
        .unwrap()
        .instances()
        .iter()
        .map(|row| {
            let item = row.item.get() as u32;
            let metadata = starter_equipment_metadata(item).unwrap();
            let BirthEquipmentPosition::Worn(part) = row.position else {
                panic!("exact birth worn row required");
            };
            NativeCurrentGearInstance {
                local_id: row.local_id,
                item,
                quantity: row.quantity,
                position: Position::Worn(part.internal_slot()),
                metadata: NativeCurrentGearMetadata::Known {
                    minimum_level: metadata.minimum_level,
                    rarity: metadata.rarity,
                    native_part: metadata.slot.internal_slot(),
                    maximum_durability: metadata.max_durability,
                    offhand_allowed: None,
                },
                attributes: attributes(Value::Recorded(row.current_durability)),
            }
        })
        .collect()
}

fn gear_fixture() -> NativeCurrentGearInstance {
    // Same synthetic high-level original C80 test fixture, no earned claim.
    NativeCurrentGearInstance {
        local_id: nz(7),
        item: 101040585,
        quantity: 1,
        position: Position::Bag(9),
        metadata: NativeCurrentGearMetadata::Known {
            minimum_level: 100,
            rarity: 6,
            native_part: 11,
            maximum_durability: 48,
            offhand_allowed: None,
        },
        attributes: attributes(Value::KnownAbsent),
    }
}

fn material_fixture() -> NativeCurrentStack {
    NativeCurrentStack {
        slot: 121,
        item: 3019, // Exact normal material route already verified original.
        quantity: 2,
        metadata: NativeCurrentStackMetadata::Known {
            tab: NativeStackTab::Material,
            maximum: i32::MAX as u32,
            separate_copies: false,
        },
        other_records: Presence::KnownAbsent,
    }
}

fn observe<'a>(
    stacks: &'a [NativeCurrentStack],
    gear: &'a [NativeCurrentGearInstance],
    locks: &'a [NativeCurrentSlotLock],
) -> NativeCurrentAssetObservation<'a> {
    NativeCurrentAssetObservation {
        scope: scope(),
        complete_main_and_worn: true,
        complete_position_locks: true,
        gold: Some(1_000_000),
        bag_expansion: 0,
        next_instance: nz(8),
        stacks,
        gear,
        locks,
    }
}

fn lock(position: Position) -> NativeCurrentSlotLock {
    NativeCurrentSlotLock {
        position,
        inventory_lock: true,
        sort_lock: true,
        equipment_lock: false,
    }
}

#[test]
fn exact_known_six_starter_rows_and_separate_descriptive_new_copy_share_one_current_value() {
    let mut gear = starters();
    gear[0].attributes.durability = Value::Recorded(0);
    gear.push(gear_fixture());
    let known = material_fixture();
    let mut second_stack = known.clone();
    second_stack.slot = 122;
    second_stack.quantity = 5;
    let stacks = [second_stack.clone(), known.clone()];
    let locks = [lock(Position::Bag(10)), lock(Position::Worn(11))];
    let before =
        NativeCurrentRoleAssets::from_observation(&observe(&stacks, &gear, &locks)).unwrap();
    assert_eq!(before.scope(), scope());
    assert_eq!(before.gold(), 1_000_000);
    assert_eq!(before.stacks(), &[known, second_stack]);
    assert_eq!(before.gear(), gear.as_slice());
    assert_eq!(before.next_instance(), nz(8));
    assert_eq!(before.gear()[0].position.canonical_key(), 65547);
    assert_eq!(before.gear()[0].attributes.durability, Value::Recorded(0));
    assert_eq!(before.gear()[6].attributes.durability, Value::KnownAbsent);
    assert!(before.locked(Position::Bag(10))); // empty locked bag retained
    assert!(before.locked(Position::Worn(11)));
    assert!(!before.locked(Position::Bag(9)));
    assert!(before.all_closed_fields_known());
    gear.reverse();
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&stacks, &gear, &locks)).unwrap(),
        before
    );
}

#[test]
fn unknown_metadata_and_raw_record_absence_remain_distinct_and_never_certify_a_closed_state() {
    let mut gear = gear_fixture();
    gear.metadata = NativeCurrentGearMetadata::Unknown;
    gear.attributes.durability = Value::Unknown;
    gear.attributes.change_ability = Presence::PresentUnsupported;
    let mut stack = material_fixture();
    stack.metadata = NativeCurrentStackMetadata::Unknown;
    stack.other_records = Presence::Unknown;
    let gears = [gear.clone()];
    let stacks = [stack.clone()];
    let actual = NativeCurrentRoleAssets::from_observation(&observe(&stacks, &gears, &[])).unwrap();
    assert_eq!(actual.gear(), gears.as_slice());
    assert_eq!(actual.stacks(), stacks.as_slice());
    assert!(!actual.all_closed_fields_known());
    let mut o = observe(&stacks, &gears, &[]);
    o.complete_main_and_worn = false;
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&o),
        Err(E::IncompleteObservation)
    );
    o.complete_main_and_worn = true;
    o.complete_position_locks = false;
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&o),
        Err(E::IncompleteObservation)
    );
}

#[test]
fn all_twelve_shared_kinds_and_slots_are_excluded_from_role_assets_and_locks() {
    for kind in SharedMaterialKind::ALL {
        let mut row = material_fixture();
        row.item = kind.item();
        assert_eq!(
            NativeCurrentRoleAssets::from_observation(&observe(&[row], &[], &[])),
            Err(E::SharedMaterialForbidden)
        );
        let mut row = material_fixture();
        row.slot = kind.slot();
        assert_eq!(
            NativeCurrentRoleAssets::from_observation(&observe(&[row], &[], &[])),
            Err(E::SharedMaterialForbidden)
        );
        let mut gear = gear_fixture();
        gear.item = kind.item();
        assert_eq!(
            NativeCurrentRoleAssets::from_observation(&observe(&[], &[gear], &[])),
            Err(E::SharedMaterialForbidden)
        );
        assert_eq!(
            NativeCurrentRoleAssets::from_observation(&observe(
                &[],
                &[],
                &[lock(Position::Bag(kind.slot()))]
            )),
            Err(E::SharedMaterialForbidden)
        );
    }
}

#[test]
fn physical_slot_identity_next_and_stack_limits_are_validated_before_any_action() {
    let mut gear = starters();
    gear.push(gear_fixture());
    gear[6].local_id = nz(1);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &gear, &[])),
        Err(E::DuplicateIdentity)
    );
    gear[6].local_id = nz(8);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &gear, &[])),
        Err(E::InvalidNextIdentity)
    );
    gear[6].local_id = nz(7);
    gear[6].position = Position::Worn(11);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &gear, &[])),
        Err(E::DuplicatePosition)
    );
    // Quick slots are shared physical positions, even across asset kinds.
    let mut g = gear_fixture();
    g.position = Position::Bag(3);
    let mut s = material_fixture();
    s.slot = 3;
    s.metadata = NativeCurrentStackMetadata::Unknown;
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[s], &[g], &[])),
        Err(E::DuplicatePosition)
    );
    let mut s = material_fixture();
    s.quantity = 3;
    s.metadata = NativeCurrentStackMetadata::Known {
        tab: NativeStackTab::Material,
        maximum: 2,
        separate_copies: false,
    };
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[s.clone()], &[], &[])),
        Err(E::InvalidQuantity)
    );
    s.metadata = NativeCurrentStackMetadata::Known {
        tab: NativeStackTab::Material,
        maximum: 100,
        separate_copies: true,
    };
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[s], &[], &[])),
        Err(E::InvalidQuantity)
    );
    let duplicate = [material_fixture(), material_fixture()];
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&duplicate, &[], &[])),
        Err(E::DuplicatePosition)
    );
}

#[test]
fn real_native_tab_expansion_canonical_worn_and_known_attribute_bounds() {
    let mut row = material_fixture();
    row.slot = 153;
    let stacks = [row.clone()];
    let mut o = observe(&stacks, &[], &[]);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&o),
        Err(E::InvalidPosition)
    );
    o.bag_expansion = 8;
    assert!(NativeCurrentRoleAssets::from_observation(&o).is_ok());
    o.bag_expansion = 1;
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&o),
        Err(E::InvalidExpansion)
    );
    let mut gear = gear_fixture();
    gear.position = Position::Worn(25);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &[gear.clone()], &[])),
        Err(E::InvalidPosition)
    );
    gear.position = Position::Worn(11);
    gear.attributes.durability = Value::Recorded(49);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &[gear.clone()], &[])),
        Err(E::InvalidDurability)
    );
    gear.attributes.durability = Value::Recorded(48);
    gear.attributes.craft = Value::Recorded(NativePlainEquipmentCraft {
        item: gear.item,
        upgrade: 1,
        forge: 0,
        reinforce11: 0,
        reinforce12: 0,
    });
    gear.attributes.unsealed = Value::Recorded(vec![NativeCurrentSealRoll {
        id: 1,
        w1: 2,
        w2: 3,
    }]);
    assert!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &[gear.clone()], &[]))
            .unwrap()
            .all_closed_fields_known()
    );
    gear.attributes.unsealed = Value::Recorded(vec![]);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &[gear], &[])),
        Err(E::InvalidAttribute)
    );
}

#[test]
fn explicit_gold_and_complete_lock_sources_are_required_and_revisions_are_independent() {
    let mut o = observe(&[], &[], &[]);
    o.gold = None;
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&o),
        Err(E::InvalidGold)
    );
    o.gold = Some(i32::MAX as u64 + 1);
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&o),
        Err(E::InvalidGold)
    );
    o.gold = Some(0);
    let zero = NativeCurrentRoleAssets::from_observation(&o).unwrap();
    assert_eq!(zero.gold(), 0);
    o.scope.role_revision += 1;
    o.gold = Some(1);
    let after = NativeCurrentRoleAssets::from_observation(&o).unwrap();
    assert_eq!(after.scope().asset_revision, zero.scope().asset_revision);
    assert_eq!(after.scope().role_revision, zero.scope().role_revision + 1);
    let locks = [lock(Position::Bag(9)), lock(Position::Bag(9))];
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &[], &locks)),
        Err(E::DuplicateLock)
    );
    let mut invalid = lock(Position::Bag(9));
    invalid.inventory_lock = false;
    invalid.sort_lock = false;
    assert_eq!(
        NativeCurrentRoleAssets::from_observation(&observe(&[], &[], &[invalid])),
        Err(E::InvalidLock)
    );
}
