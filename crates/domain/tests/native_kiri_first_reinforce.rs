use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_kiri_first_reinforce::*,
    native_shared_materials::{
        SharedMaterialBalances, SharedMaterialKind as K, SharedMaterialRow, SharedMaterialScope,
    },
};
use std::num::NonZeroU64;

fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}

fn balances(revision: u64, cubes: u32) -> SharedMaterialBalances {
    let scope = SharedMaterialScope {
        realm: NativeRealmKey::new(nz(1)),
        owner: AccountId::new(2).unwrap(),
        revision,
    };
    let rows = K::ALL.map(|kind| SharedMaterialRow {
        item: kind.item(),
        quantity: if kind == K::ColorlessCube {
            u64::from(cubes)
        } else {
            11
        },
    });
    SharedMaterialBalances::restore_complete(scope, &rows).unwrap()
}

fn observed(shared: &SharedMaterialBalances) -> KiriFirstObservation<'_> {
    KiriFirstObservation {
        scope: KiriFirstScope {
            account: shared.scope(),
            role: CharacterId::new(3).unwrap(),
            role_revision: 17,
            asset_revision: 6,
        },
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
        gold: 1_000_000,
        gear: KiriFirstGear {
            local_id: nz(8),
            item: KIRI_FIRST_WEAPON,
            position: KiriFirstPosition::Bag(9),
            quantity: 1,
            durability: KiriFirstDurability::Explicit(48),
            locked: false,
            craft_record_known_absent: true,
            original_upgrade_allowed: true,
        },
        complete_target_identity: true,
        cube_source_unlocked: true,
        cube_source_canonical: true,
        bag_expansion: 0,
        shared,
    }
}

fn request(observed: &KiriFirstObservation<'_>) -> KiriFirstRequest {
    KiriFirstRequest {
        scope: observed.scope,
        local_id: observed.gear.local_id,
        item: observed.gear.item,
        position: observed.gear.position,
        material_slot: 367,
    }
}

#[test]
fn exact_original_paid_first_rank_at_bag_and_worn_position() {
    assert_eq!(kiri_first_gold_price(), 354600);
    let shared = balances(9, 100);
    for (position, key) in [
        (KiriFirstPosition::Bag(9), 9),
        (KiriFirstPosition::WornActor(12), 65547),
    ] {
        for durability in [
            KiriFirstDurability::Explicit(48),
            KiriFirstDurability::KnownAbsent,
        ] {
            let mut o = observed(&shared);
            o.gear.position = position;
            o.gear.durability = durability;
            let plan = plan_kiri_first_reinforce(&o, request(&o)).unwrap();
            assert_eq!(plan.before, o.gear);
            assert_eq!(plan.canonical_key, key);
            assert_eq!(plan.gold_after, 645400);
            assert_eq!((plan.upgrade_before, plan.upgrade_after), (0, 1));
            assert_eq!(plan.material_before, shared);
            assert_eq!(plan.material_after.scope().revision, 10);
            for kind in K::ALL {
                assert_eq!(
                    plan.material_after.quantity(kind),
                    if kind == K::ColorlessCube { 90 } else { 11 }
                );
            }
            assert_eq!(plan.pass_fact, (16, 1));
        }
    }
    assert_eq!(shared.quantity(K::ColorlessCube), 100);
}

#[test]
fn exact_material_and_gold_boundary_never_changes_original_pool() {
    let shared = balances(5, 10);
    let mut o = observed(&shared);
    o.gold = 354600;
    let plan = plan_kiri_first_reinforce(&o, request(&o)).unwrap();
    assert_eq!(plan.material_after.quantity(K::ColorlessCube), 0);
    assert_eq!(plan.gold_after, 0);
    o.gold -= 1;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::InsufficientGold)
    );
    let short = balances(5, 9);
    let o = observed(&short);
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::InsufficientCubes)
    );
    assert_eq!(shared.quantity(K::ColorlessCube), 10);
    assert_eq!(short.quantity(K::ColorlessCube), 9);
    let max = balances(u64::MAX, 10);
    let o = observed(&max);
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::RevisionOverflow)
    );
}

#[test]
fn rejects_damaged_unknown_locked_wrong_position_source_and_stale_actual_identity() {
    let shared = balances(9, 100);
    for durability in [
        KiriFirstDurability::Explicit(0),
        KiriFirstDurability::Explicit(47),
        KiriFirstDurability::Explicit(49),
        KiriFirstDurability::Unknown,
    ] {
        let mut o = observed(&shared);
        o.gear.durability = durability;
        assert_eq!(
            plan_kiri_first_reinforce(&o, request(&o)),
            Err(if durability == KiriFirstDurability::Unknown {
                KiriFirstError::UnknownDurability
            } else {
                KiriFirstError::Damaged
            })
        );
    }
    let mut o = observed(&shared);
    o.gear.locked = true;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::Locked)
    );
    let mut o = observed(&shared);
    o.cube_source_unlocked = false;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::Locked)
    );
    let mut o = observed(&shared);
    o.gear.craft_record_known_absent = false;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::UnknownCraft)
    );
    let mut o = observed(&shared);
    o.gear.position = KiriFirstPosition::WornActor(11);
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::InvalidPosition)
    );
    let o = observed(&shared);
    let mut q = request(&o);
    q.material_slot = 121;
    assert_eq!(
        plan_kiri_first_reinforce(&o, q),
        Err(KiriFirstError::InvalidMaterialSource)
    );
    q = request(&o);
    q.local_id = nz(99);
    assert_eq!(
        plan_kiri_first_reinforce(&o, q),
        Err(KiriFirstError::WrongTarget)
    );
    q = request(&o);
    q.scope.account.revision += 1;
    assert_eq!(
        plan_kiri_first_reinforce(&o, q),
        Err(KiriFirstError::StaleScope)
    );
    assert_eq!(shared.quantity(K::ColorlessCube), 100);
}

#[test]
fn original_npc_bounds_and_unproven_scope_fail_closed() {
    let shared = balances(9, 100);
    let mut o = observed(&shared);
    o.scene.x = 2701 + 180;
    o.scene.y = 156 - 100;
    assert!(plan_kiri_first_reinforce(&o, request(&o)).is_ok());
    o.scene.x += 1;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::WrongScene)
    );
    let mut o = observed(&shared);
    o.scene.effective_completed_3156 = false;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::WrongScene)
    );
    let mut o = observed(&shared);
    o.scene.discount = None;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::UnsupportedPrice)
    );
    o.scene.discount = Some(true);
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::UnsupportedPrice)
    );
    let mut o = observed(&shared);
    o.level = 95;
    assert_eq!(
        plan_kiri_first_reinforce(&o, request(&o)),
        Err(KiriFirstError::UnsupportedLevel)
    );
}
