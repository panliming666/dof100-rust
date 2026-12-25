use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_current_role_assets::{
        NativeAssetPosition, NativeAssetScope, NativeCurrentAssetObservation,
        NativeCurrentRoleAssets, NativeCurrentSlotLock, NativeCurrentStack,
        NativeCurrentStackMetadata, NativeRecordPresence, NativeStackTab,
    },
    native_earring_collection_progress::{
        EarringProgressError as E, EarringProgressObservation, EarringProgressScope,
        observe_earring_collection_progress,
    },
    native_shared_materials::{
        SharedMaterialBalances, SharedMaterialKind as K, SharedMaterialRow, SharedMaterialScope,
    },
};
use std::num::NonZeroU64;
fn scope() -> EarringProgressScope {
    let realm = NativeRealmKey::new(NonZeroU64::MIN);
    let owner = AccountId::new(1).unwrap();
    EarringProgressScope {
        account: SharedMaterialScope {
            realm,
            owner,
            revision: 7,
        },
        role_assets: NativeAssetScope {
            realm,
            owner,
            role: CharacterId::new(2).unwrap(),
            role_revision: 8,
            asset_revision: 9,
        },
    }
}
fn pool(s: EarringProgressScope, counts: [u64; 4]) -> SharedMaterialBalances {
    let rows = K::ALL.map(|kind| SharedMaterialRow {
        item: kind.item(),
        quantity: match kind {
            K::Cube3034 => counts[0],
            K::Cube3033 => counts[1],
            K::Cube3035 => counts[2],
            K::Cube3036 => counts[3],
            _ => 0,
        },
    });
    SharedMaterialBalances::restore_complete(s.account, &rows).unwrap()
}
fn assets(
    s: EarringProgressScope,
    gold: u32,
    stacks: &[NativeCurrentStack],
    locks: &[NativeCurrentSlotLock],
) -> NativeCurrentRoleAssets {
    NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
        scope: s.role_assets,
        complete_main_and_worn: true,
        complete_position_locks: true,
        gold: Some(u64::from(gold)),
        bag_expansion: 0,
        next_instance: NonZeroU64::MIN,
        stacks,
        gear: &[],
        locks,
    })
    .unwrap()
}
fn stone(slot: u16, quantity: u32) -> NativeCurrentStack {
    NativeCurrentStack {
        slot,
        item: 10158964,
        quantity,
        metadata: NativeCurrentStackMetadata::Known {
            tab: NativeStackTab::Material,
            maximum: i32::MAX as u32,
            separate_copies: false,
        },
        other_records: NativeRecordPresence::KnownAbsent,
    }
}
fn proof(s: EarringProgressScope) -> EarringProgressObservation<'static> {
    EarringProgressObservation {
        scope: s,
        complete_quest_observation: Some(true),
        original_collection_eligible: Some(true),
        level: 90,
        accepted: &[2636],
        effective_completed: &[2635],
        fixed_locked: Some(&[]),
    }
}
#[test]
fn six_original_bits_follow_source_order_and_distinct_asset_authorities() {
    let s = scope();
    let empty = pool(s, [0; 4]);
    let bag = assets(s, 0, &[], &[]);
    let report = observe_earring_collection_progress(s, &empty, &bag, proof(s)).unwrap();
    assert_eq!(report.missing_mask, 63);
    assert_eq!(
        report.objectives.map(|o| o.item),
        [0, 3034, 3033, 3035, 3036, 10158964]
    );
    assert_eq!(
        report.objectives.map(|o| o.missing),
        [500000, 1000, 1000, 1000, 1000, 5]
    );
    let shared = pool(s, [1000, 999, 1001, 1000]);
    let lock = NativeCurrentSlotLock {
        position: NativeAssetPosition::Bag(122),
        inventory_lock: false,
        sort_lock: true,
        equipment_lock: false,
    };
    let roles = assets(s, 500000, &[stone(121, 2), stone(122, 3)], &[lock]);
    let report = observe_earring_collection_progress(s, &shared, &roles, proof(s)).unwrap();
    assert_eq!(report.missing_mask, 0b100100);
    assert_eq!(
        report.objectives.map(|o| o.held),
        [500000, 1000, 999, 1001, 1000, 2]
    );
    assert_eq!(report.objectives.map(|o| o.missing), [0, 0, 1, 0, 0, 3]);
    // Explicitly observed complete maxima cannot underflow the projection.
    let full = pool(s, [i32::MAX as u64; 4]);
    let bag = assets(
        s,
        i32::MAX as u32,
        &[stone(121, i32::MAX as u32), stone(122, i32::MAX as u32)],
        &[],
    );
    let report = observe_earring_collection_progress(s, &full, &bag, proof(s)).unwrap();
    assert_eq!(report.missing_mask, 0);
    assert_eq!(report.objectives.map(|o| o.missing), [0; 6]);
    assert_eq!(report.objectives[5].held, 2 * i32::MAX as u64);
    let locked = EarringProgressObservation {
        fixed_locked: Some(&[K::Cube3035]),
        ..proof(s)
    };
    assert_eq!(
        observe_earring_collection_progress(s, &full, &bag, locked)
            .unwrap()
            .missing_mask,
        8
    );
    // No mutation or separate role material mirror.
    assert_eq!(full.quantity(K::Cube3035), i32::MAX as u32);
    assert_eq!(bag.gold(), i32::MAX as u32);
    assert_eq!(bag.stacks().len(), 2);
}
#[test]
fn missing_unknown_stale_and_wrong_account_fail_closed() {
    let s = scope();
    let shared = pool(s, [1000; 4]);
    let bag = assets(s, 500000, &[stone(121, 5)], &[]);
    let p = proof(s);
    for bad in [
        EarringProgressObservation {
            complete_quest_observation: None,
            ..p
        },
        EarringProgressObservation {
            original_collection_eligible: None,
            ..p
        },
        EarringProgressObservation {
            fixed_locked: None,
            ..p
        },
        EarringProgressObservation {
            fixed_locked: Some(&[K::Cube3033, K::Cube3033]),
            ..p
        },
    ] {
        assert_eq!(
            observe_earring_collection_progress(s, &shared, &bag, bad),
            Err(E::Unknown)
        );
    }
    for bad in [
        EarringProgressObservation { level: 89, ..p },
        EarringProgressObservation { accepted: &[], ..p },
        EarringProgressObservation {
            effective_completed: &[],
            ..p
        },
        EarringProgressObservation {
            effective_completed: &[2635, 2636],
            ..p
        },
    ] {
        assert_eq!(
            observe_earring_collection_progress(s, &shared, &bag, bad),
            Err(E::Ineligible)
        );
    }
    let mut other = s;
    other.account.revision += 1;
    let stale = pool(other, [1000; 4]);
    assert_eq!(
        observe_earring_collection_progress(s, &stale, &bag, p),
        Err(E::WrongScope)
    );
    other = s;
    other.role_assets.asset_revision += 1;
    let stale_bag = assets(other, 500000, &[stone(121, 5)], &[]);
    assert_eq!(
        observe_earring_collection_progress(s, &shared, &stale_bag, p),
        Err(E::WrongScope)
    );
    other = s;
    other.account.owner = AccountId::new(3).unwrap();
    let bad = pool(other, [1000; 4]);
    assert_eq!(
        observe_earring_collection_progress(other, &bad, &bag, proof(other)),
        Err(E::WrongScope)
    );
    let unknown = assets(
        s,
        500000,
        &[NativeCurrentStack {
            metadata: NativeCurrentStackMetadata::Unknown,
            ..stone(121, 5)
        }],
        &[],
    );
    assert_eq!(
        observe_earring_collection_progress(s, &shared, &unknown, p),
        Err(E::Unknown)
    );
    let mirror = NativeCurrentStack {
        slot: 121,
        item: 3033,
        ..stone(121, 1000)
    };
    assert!(
        NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
            scope: s.role_assets,
            complete_main_and_worn: true,
            complete_position_locks: true,
            gold: Some(500000),
            bag_expansion: 0,
            next_instance: NonZeroU64::MIN,
            stacks: &[mirror],
            gear: &[],
            locks: &[],
        })
        .is_err()
    );
}
#[test]
fn hunt_predecessors_each_have_independent_nine_bit_wire_fields() {
    use dof100_domain::native_hunts::project_quest;
    let a = project_quest(674, &[0, 0, 0]).unwrap();
    assert_eq!((a.total_remaining, a.packed_remaining), (3, 0x40201));
    let b = project_quest(675, &[1, 0, 1]).unwrap();
    assert_eq!((b.total_remaining, b.packed_remaining), (1, 0x200));
    let c = project_quest(2635, &[0, 0]).unwrap();
    assert_eq!((c.total_remaining, c.packed_remaining), (2, 0x201));
    assert_eq!(project_quest(2635, &[1000, 1]).unwrap().packed_remaining, 0);
    assert!(project_quest(674, &[-1, 0, 0]).is_err());
}
