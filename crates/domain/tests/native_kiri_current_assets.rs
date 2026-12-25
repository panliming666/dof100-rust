use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_current_role_assets::{
        NativeAssetPosition as Position, NativeAssetScope, NativeCurrentAssetObservation,
        NativeCurrentGearAttributes, NativeCurrentGearInstance, NativeCurrentGearMetadata,
        NativeCurrentRoleAssets, NativeCurrentSealRoll, NativeCurrentSlotLock, NativeCurrentStack,
        NativeCurrentStackMetadata, NativeObservedValue as Value, NativePlainEquipmentCraft,
        NativeRecordPresence as Presence, NativeStackTab,
    },
    native_kiri_current_assets::{
        KiriCurrentAssetError as E, KiriCurrentAssetObservation, plan_kiri_current_asset_reinforce,
    },
    native_kiri_first_reinforce::{
        KiriFirstError, KiriFirstPosition, KiriFirstRequest, KiriFirstScene, KiriFirstScope,
    },
    native_shared_materials::{
        SharedMaterialBalances, SharedMaterialKind as K, SharedMaterialRow, SharedMaterialScope,
    },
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
        asset_revision: 7,
    }
}

fn balances(revision: u64, cubes: u32) -> SharedMaterialBalances {
    let s = scope();
    let rows = K::ALL.map(|kind| SharedMaterialRow {
        item: kind.item(),
        quantity: if kind == K::ColorlessCube {
            u64::from(cubes)
        } else {
            13
        },
    });
    SharedMaterialBalances::restore_complete(
        SharedMaterialScope {
            realm: s.realm,
            owner: s.owner,
            revision,
        },
        &rows,
    )
    .unwrap()
}

fn target(position: Position, durability: Value<u16>) -> NativeCurrentGearInstance {
    // Original actual C# highlevel synthetic seeded weapon; not actual
    // acquisition or an assertion current early-role gameplay has this gear.
    NativeCurrentGearInstance {
        local_id: nz(7),
        item: 101040585,
        quantity: 1,
        position,
        metadata: NativeCurrentGearMetadata::Known {
            minimum_level: 100,
            rarity: 6,
            native_part: 11,
            maximum_durability: 48,
            offhand_allowed: None,
        },
        attributes: NativeCurrentGearAttributes {
            durability,
            unsealed: Value::Recorded(vec![NativeCurrentSealRoll {
                id: 1,
                w1: 2,
                w2: 3,
            }]),
            craft: Value::KnownAbsent,
            change_ability: Presence::KnownAbsent,
            other_records: Presence::KnownAbsent,
        },
    }
}

fn other_gear() -> NativeCurrentGearInstance {
    NativeCurrentGearInstance {
        local_id: nz(1),
        item: 101030782,
        quantity: 1,
        position: Position::Bag(10),
        metadata: NativeCurrentGearMetadata::Known {
            minimum_level: 1,
            rarity: 0,
            native_part: 11,
            maximum_durability: 45,
            offhand_allowed: None,
        },
        attributes: NativeCurrentGearAttributes {
            durability: Value::Recorded(0),
            unsealed: Value::KnownAbsent,
            craft: Value::Recorded(NativePlainEquipmentCraft {
                item: 101030782,
                upgrade: 3,
                forge: 0,
                reinforce11: 0,
                reinforce12: 0,
            }),
            change_ability: Presence::KnownAbsent,
            other_records: Presence::KnownAbsent,
        },
    }
}

fn inventory() -> [NativeCurrentStack; 1] {
    [NativeCurrentStack {
        slot: 121,
        item: 3019,
        quantity: 3,
        metadata: NativeCurrentStackMetadata::Known {
            tab: NativeStackTab::Material,
            maximum: i32::MAX as u32,
            separate_copies: false,
        },
        other_records: Presence::KnownAbsent,
    }]
}

fn locks() -> [NativeCurrentSlotLock; 2] {
    [
        NativeCurrentSlotLock {
            position: Position::Bag(10),
            inventory_lock: true,
            sort_lock: false,
            equipment_lock: false,
        },
        NativeCurrentSlotLock {
            position: Position::Bag(11),
            inventory_lock: false,
            sort_lock: true,
            equipment_lock: true,
        },
    ]
}

fn assets(
    scope: NativeAssetScope,
    gold: u64,
    gear: &[NativeCurrentGearInstance],
    locks: &[NativeCurrentSlotLock],
) -> NativeCurrentRoleAssets {
    NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
        scope,
        complete_main_and_worn: true,
        complete_position_locks: true,
        gold: Some(gold),
        bag_expansion: 0,
        next_instance: nz(8),
        stacks: &inventory(),
        gear,
        locks,
    })
    .unwrap()
}

fn observe<'a>(
    assets: &'a NativeCurrentRoleAssets,
    shared: &'a SharedMaterialBalances,
) -> KiriCurrentAssetObservation<'a> {
    KiriCurrentAssetObservation {
        assets,
        shared,
        level: 100,
        scene: KiriFirstScene {
            town_phase: true,
            town: 39,
            area: 0,
            x: 2701,
            y: 156,
            ordinary_run_scope: true,
            effective_completed_3156: true,
            ordinary_kiri_available: true,
            discount: Some(false),
        },
        original_upgrade_allowed: true,
        cube_source_canonical: true,
        cube_source_unlocked: true,
    }
}

fn request(
    observed: &KiriCurrentAssetObservation<'_>,
    position: KiriFirstPosition,
) -> KiriFirstRequest {
    let s = observed.assets.scope();
    KiriFirstRequest {
        scope: KiriFirstScope {
            account: observed.shared.scope(),
            role: s.role,
            role_revision: s.role_revision,
            asset_revision: s.asset_revision,
        },
        local_id: nz(7),
        item: 101040585,
        position,
        material_slot: 367,
    }
}

#[test]
fn original_bag_and_worn_first_enhancement_preserve_every_other_current_asset() {
    let shared = balances(9, 100);
    for (position, request_position, canonical_key) in [
        (Position::Bag(9), KiriFirstPosition::Bag(9), 9),
        (Position::Worn(11), KiriFirstPosition::WornActor(12), 65547),
    ] {
        for durability in [Value::Recorded(48), Value::KnownAbsent] {
            let input = target(position, durability);
            let before = assets(scope(), 1_000_000, &[other_gear(), input.clone()], &locks());
            let observed = observe(&before, &shared);
            let q = request(&observed, request_position);
            let candidate = plan_kiri_current_asset_reinforce(&observed, q).unwrap();
            let after = candidate.assets_after();
            let plan = candidate.plan();
            assert_eq!(after.gold(), 645400);
            assert_eq!(after.scope().role_revision, 81);
            assert_eq!(after.scope().asset_revision, 8);
            assert_eq!(after.next_instance(), before.next_instance());
            assert_eq!(after.stacks(), before.stacks());
            assert_eq!(after.locks(), before.locks());
            assert_eq!(after.bag_expansion(), before.bag_expansion());
            assert_eq!(after.gear()[0], before.gear()[0]);
            let mut exact = input.clone();
            exact.attributes.craft = Value::Recorded(NativePlainEquipmentCraft {
                item: input.item,
                upgrade: 1,
                forge: 0,
                reinforce11: 0,
                reinforce12: 0,
            });
            assert_eq!(after.gear()[1], exact);
            assert_eq!(before.gear()[1], input);
            assert_eq!(plan.canonical_key, canonical_key);
            assert_eq!(plan.pass_fact, (16, 1));
            assert_eq!(plan.material_before, shared);
            assert_eq!(plan.material_after.scope().revision, 10);
            for kind in K::ALL {
                assert_eq!(
                    plan.material_after.quantity(kind),
                    if kind == K::ColorlessCube { 90 } else { 13 }
                );
            }
            assert_eq!(before.gold(), 1_000_000);
            assert_eq!(shared.quantity(K::ColorlessCube), 100);
            assert_eq!(
                plan_kiri_current_asset_reinforce(&observe(after, &plan.material_after), q),
                Err(E::WrongScope)
            );
        }
    }
}

#[test]
fn exact_actual_target_metadata_and_complete_current_records_required() {
    let shared = balances(9, 100);
    let mut g = target(Position::Bag(9), Value::Recorded(48));
    g.metadata = NativeCurrentGearMetadata::Known {
        minimum_level: 100,
        rarity: 5,
        native_part: 11,
        maximum_durability: 48,
        offhand_allowed: None,
    };
    let before = assets(scope(), 1_000_000, &[g], &[]);
    let o = observe(&before, &shared);
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::UnknownMetadata)
    );
    let mut other = other_gear();
    other.attributes.craft = Value::Unknown;
    let before = assets(
        scope(),
        1_000_000,
        &[other, target(Position::Bag(9), Value::Recorded(48))],
        &[],
    );
    let o = observe(&before, &shared);
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::UnknownAssets)
    );
    let mut g = target(Position::Bag(9), Value::Recorded(48));
    g.attributes.craft = other_gear().attributes.craft;
    if let Value::Recorded(ref mut craft) = g.attributes.craft {
        craft.item = g.item;
    }
    let before = assets(scope(), 1_000_000, &[g], &[]);
    let o = observe(&before, &shared);
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::Kiri(KiriFirstError::UnknownCraft))
    );
    let before = assets(
        scope(),
        1_000_000,
        &[target(Position::Bag(9), Value::Recorded(47))],
        &[],
    );
    let o = observe(&before, &shared);
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::Kiri(KiriFirstError::Damaged))
    );
}

#[test]
fn target_lock_and_shared_source_proof_and_insufficient_payment_do_not_change_input() {
    let shared = balances(9, 100);
    let locked = [NativeCurrentSlotLock {
        position: Position::Bag(9),
        inventory_lock: false,
        sort_lock: false,
        equipment_lock: true,
    }];
    let g = target(Position::Bag(9), Value::Recorded(48));
    let before = assets(scope(), 1_000_000, std::slice::from_ref(&g), &locked);
    let o = observe(&before, &shared);
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::Kiri(KiriFirstError::Locked))
    );
    let before = assets(scope(), 354599, std::slice::from_ref(&g), &[]);
    let o = observe(&before, &shared);
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::Kiri(KiriFirstError::InsufficientGold))
    );
    assert_eq!(before.gold(), 354599);
    let before = assets(scope(), 354600, &[g], &[]);
    let short = balances(9, 9);
    let o = observe(&before, &short);
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::Kiri(KiriFirstError::InsufficientCubes))
    );
    let mut o = observe(&before, &shared);
    o.cube_source_unlocked = false;
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::Kiri(KiriFirstError::Locked))
    );
    o.cube_source_unlocked = true;
    o.cube_source_canonical = false;
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
        Err(E::Kiri(KiriFirstError::InvalidMaterialSource))
    );
    assert_eq!(shared.quantity(K::ColorlessCube), 100);
    assert_eq!(short.quantity(K::ColorlessCube), 9);
    assert_eq!(before.gear()[0].attributes.craft, Value::KnownAbsent);
}

#[test]
fn exact_scope_target_and_revision_overflow_fail_without_partial_candidate() {
    let g = target(Position::Bag(9), Value::Recorded(48));
    let shared = balances(9, 100);
    let before = assets(scope(), 1_000_000, std::slice::from_ref(&g), &[]);
    let o = observe(&before, &shared);
    let mut q = request(&o, KiriFirstPosition::Bag(9));
    q.scope.role_revision += 1;
    assert_eq!(plan_kiri_current_asset_reinforce(&o, q), Err(E::WrongScope));
    q = request(&o, KiriFirstPosition::Bag(9));
    q.scope.account.revision += 1;
    assert_eq!(plan_kiri_current_asset_reinforce(&o, q), Err(E::WrongScope));
    q = request(&o, KiriFirstPosition::Bag(10));
    assert_eq!(
        plan_kiri_current_asset_reinforce(&o, q),
        Err(E::WrongTarget)
    );
    for s in [
        NativeAssetScope {
            role_revision: u64::MAX,
            ..scope()
        },
        NativeAssetScope {
            asset_revision: u64::MAX,
            ..scope()
        },
    ] {
        let before = assets(s, 1_000_000, std::slice::from_ref(&g), &[]);
        let o = observe(&before, &shared);
        assert_eq!(
            plan_kiri_current_asset_reinforce(&o, request(&o, KiriFirstPosition::Bag(9))),
            Err(E::RevisionOverflow)
        );
        assert_eq!(before.gear()[0], g);
        assert_eq!(before.gold(), 1_000_000);
    }
}
