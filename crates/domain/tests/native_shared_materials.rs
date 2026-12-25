use dof100_domain::{AccountId, CharacterId, NativeRealmKey, native_shared_materials::*};
use std::num::NonZeroU64;

type K = SharedMaterialKind;
type E = SharedMaterialError;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn account(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn role(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn scope(revision: u64) -> SharedMaterialScope {
    SharedMaterialScope {
        realm: NativeRealmKey::new(nz(1)),
        owner: account(2),
        revision,
    }
}
fn balances(revision: u64, rows: &[(K, u32)]) -> SharedMaterialBalances {
    let complete = K::ALL.map(|kind| SharedMaterialRow {
        item: kind.item(),
        quantity: rows
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(0, |(_, count)| u64::from(*count)),
    });
    SharedMaterialBalances::restore_complete(scope(revision), &complete).unwrap()
}
fn actor(account_scope: SharedMaterialScope, role_id: u64) -> SharedMaterialActorScope {
    SharedMaterialActorScope {
        account: account_scope,
        role: role(role_id),
        role_revision: 8,
        selection_generation: nz(9),
    }
}
fn proof(scope: SharedMaterialActorScope, target: K, quantity: u32) -> VerifiedSeriaCubeExchange {
    VerifiedSeriaCubeExchange {
        scope,
        target,
        quantity,
        original_shop_validated: true,
        current_owner_role_verified: true,
        source_unlocked: true,
        target_unlocked: true,
    }
}

#[test]
fn exact_closed_12_fixed_material_map_without_other_assets() {
    let expected = [
        (363, 3033),
        (364, 3034),
        (365, 3035),
        (366, 3036),
        (367, 3037),
        (368, 3262),
        (369, 10100115),
        (370, 10100116),
        (371, 10099773),
        (372, 10099774),
        (373, 10099775),
        (374, 10158124),
    ];
    assert_eq!(K::ALL.map(|kind| (kind.slot(), kind.item())), expected);
    for (kind, (slot, item)) in K::ALL.into_iter().zip(expected) {
        assert_eq!(K::from_slot(slot), Some(kind));
        assert_eq!(K::from_item(item), Some(kind));
    }
    for item in [0, 1, 3032, 3038, 3166, 3263, 490020105, 10165055] {
        assert_eq!(K::from_item(item), None);
    }
    for slot in [0, 121, 176, 354, 359, 362, 375] {
        assert_eq!(K::from_slot(slot), None);
    }
}

#[test]
fn complete_account_rows_require_explicit_zero_and_reject_unknown_duplicate_overflow() {
    let valid = balances(0, &[(K::EpicSoul, 37), (K::ColorlessCube, 50)]);
    let mut rows = valid.rows();
    assert_eq!(valid.quantity(K::GoldCube), 0);
    assert_eq!(valid.quantity(K::EpicSoul), 37);
    rows.reverse();
    assert_eq!(
        SharedMaterialBalances::restore_complete(scope(0), &rows).unwrap(),
        valid
    );
    assert_eq!(
        SharedMaterialBalances::restore_complete(scope(0), &rows[..11]),
        Err(E::IncompleteObservation)
    );
    rows[0].item = 3166;
    assert_eq!(
        SharedMaterialBalances::restore_complete(scope(0), &rows),
        Err(E::UnknownMaterial)
    );
    rows[0].item = rows[1].item;
    assert_eq!(
        SharedMaterialBalances::restore_complete(scope(0), &rows),
        Err(E::DuplicateMaterial)
    );
    rows = valid.rows();
    rows[0].quantity = u64::from(SHARED_MATERIAL_MAX) + 1;
    assert_eq!(
        SharedMaterialBalances::restore_complete(scope(0), &rows),
        Err(E::InvalidQuantity)
    );
}

#[test]
fn two_selected_roles_same_account_share_one_immutable_balance_candidate() {
    let before = balances(
        1,
        &[(K::ColorlessCube, 20), (K::Cube3033, 3), (K::EpicSoul, 11)],
    );
    let first = actor(before.scope(), 11);
    let p = proof(first, K::Cube3033, 2);
    let next = plan_seria_cube_exchange(&before, first, p).unwrap();
    assert_eq!(next.before(), &before);
    assert_eq!(next.actor(), first);
    assert_eq!(
        (next.quantity(), next.colorless_spent(), next.target()),
        (2, 10, K::Cube3033)
    );
    assert_eq!(next.after().scope(), scope(2));
    assert_eq!(next.after().quantity(K::ColorlessCube), 10);
    assert_eq!(next.after().quantity(K::Cube3033), 5);
    assert_eq!(next.after().quantity(K::EpicSoul), 11);
    assert_eq!(before.quantity(K::ColorlessCube), 20);
    assert_eq!(before.quantity(K::Cube3033), 3);
    assert_eq!(
        plan_seria_cube_exchange(next.after(), first, p),
        Err(E::StaleObservation)
    );
    let second = actor(next.after().scope(), 12);
    let final_plan =
        plan_seria_cube_exchange(next.after(), second, proof(second, K::Cube3034, 1)).unwrap();
    assert_eq!(final_plan.after().scope(), scope(3));
    assert_eq!(final_plan.after().quantity(K::ColorlessCube), 5);
    assert_eq!(final_plan.after().quantity(K::Cube3033), 5);
    assert_eq!(final_plan.after().quantity(K::Cube3034), 1);
    assert_eq!(final_plan.after().quantity(K::EpicSoul), 11);
}

#[test]
fn foreign_scope_old_role_or_unverified_shop_cannot_propose_changes() {
    let before = balances(3, &[(K::ColorlessCube, 100)]);
    let current = actor(before.scope(), 20);
    let mut foreign_owner = current;
    foreign_owner.account.owner = account(3);
    let mut foreign_realm = current;
    foreign_realm.account.realm = NativeRealmKey::new(nz(2));
    for foreign in [foreign_owner, foreign_realm] {
        assert_eq!(
            plan_seria_cube_exchange(&before, foreign, proof(foreign, K::Cube3033, 1)),
            Err(E::WrongAccount)
        );
    }
    let p = proof(current, K::Cube3033, 1);
    let mut wrong_role = p;
    wrong_role.scope.role = role(21);
    let mut stale_role = p;
    stale_role.scope.role_revision += 1;
    let mut stale_selection = p;
    stale_selection.scope.selection_generation = nz(10);
    for invalid in [wrong_role, stale_role, stale_selection] {
        assert_eq!(
            plan_seria_cube_exchange(&before, current, invalid),
            Err(E::StaleObservation)
        );
    }
    for invalid in [
        VerifiedSeriaCubeExchange {
            original_shop_validated: false,
            ..p
        },
        VerifiedSeriaCubeExchange {
            current_owner_role_verified: false,
            ..p
        },
    ] {
        assert_eq!(
            plan_seria_cube_exchange(&before, current, invalid),
            Err(E::UnverifiedOperation)
        );
    }
    for invalid in [
        VerifiedSeriaCubeExchange {
            source_unlocked: false,
            ..p
        },
        VerifiedSeriaCubeExchange {
            target_unlocked: false,
            ..p
        },
    ] {
        assert_eq!(
            plan_seria_cube_exchange(&before, current, invalid),
            Err(E::Locked)
        );
    }
    assert_eq!(before.quantity(K::ColorlessCube), 100);
}

#[test]
fn checked_exchange_boundary_preserves_all_counts_on_failure() {
    let initial = balances(
        0,
        &[
            (K::ColorlessCube, 327675),
            (K::Cube3033, SHARED_MATERIAL_MAX - 65535),
        ],
    );
    let current = actor(initial.scope(), 30);
    let ok =
        plan_seria_cube_exchange(&initial, current, proof(current, K::Cube3033, 65535)).unwrap();
    assert_eq!(ok.after().quantity(K::ColorlessCube), 0);
    assert_eq!(ok.after().quantity(K::Cube3033), SHARED_MATERIAL_MAX);
    for quantity in [0, 65536, u32::MAX] {
        assert_eq!(
            plan_seria_cube_exchange(&initial, current, proof(current, K::Cube3033, quantity)),
            Err(E::InvalidQuantity)
        );
    }
    for target in [K::ColorlessCube, K::GoldCube, K::CommonSoul, K::EpicSoul] {
        assert_eq!(
            plan_seria_cube_exchange(&initial, current, proof(current, target, 1)),
            Err(E::UnsupportedExchange)
        );
    }
    let max = balances(
        1,
        &[(K::ColorlessCube, 5), (K::Cube3033, SHARED_MATERIAL_MAX)],
    );
    let current = actor(max.scope(), 31);
    assert_eq!(
        plan_seria_cube_exchange(&max, current, proof(current, K::Cube3033, 1)),
        Err(E::Overflow)
    );
    assert_eq!(max.quantity(K::ColorlessCube), 5);
    let low = balances(2, &[(K::ColorlessCube, 4)]);
    let current = actor(low.scope(), 32);
    assert_eq!(
        plan_seria_cube_exchange(&low, current, proof(current, K::Cube3033, 1)),
        Err(E::InsufficientMaterial)
    );
    let exhausted = balances(u64::MAX, &[(K::ColorlessCube, 5)]);
    let current = actor(exhausted.scope(), 33);
    assert_eq!(
        plan_seria_cube_exchange(&exhausted, current, proof(current, K::Cube3033, 1)),
        Err(E::RevisionOverflow)
    );
}

fn version(id: u64) -> LegacyMaterialRoleVersion {
    LegacyMaterialRoleVersion {
        role: role(id),
        revision: 7,
    }
}
fn physical(kind: K, quantity: u64) -> LegacyPhysicalMaterialRow {
    LegacyPhysicalMaterialRow {
        slot: kind.slot(),
        item: kind.item(),
        quantity,
        plain_quantity_record: true,
    }
}
fn legacy<'a>(id: u64, rows: &'a [LegacyPhysicalMaterialRow]) -> LegacyRoleMaterialObservation<'a> {
    LegacyRoleMaterialObservation {
        realm: scope(0).realm,
        owner: scope(0).owner,
        version: version(id),
        complete_raw_bag: true,
        complete_locks: true,
        verified_independent_physical_rows: true,
        rows,
        locked_slots: &[],
    }
}
fn import<'a>(
    expected: &'a [LegacyMaterialRoleVersion],
    actual: &'a [LegacyRoleMaterialObservation<'a>],
) -> LegacyMaterialImportObservation<'a> {
    LegacyMaterialImportObservation {
        scope: scope(0),
        roster_revision: 17,
        complete_roster: true,
        all_roles_offline: true,
        shared_authority_verified_absent: true,
        expected_roles: expected,
        actual_roles: actual,
    }
}

#[test]
fn migration_only_counts_proven_independent_physical_sources_and_exact_removals() {
    let a = [
        physical(K::ColorlessCube, 5),
        physical(K::EpicSoul, 2),
        LegacyPhysicalMaterialRow {
            slot: 121,
            item: 3166,
            quantity: 50,
            plain_quantity_record: false,
        },
    ];
    let b = [physical(K::ColorlessCube, 7), physical(K::GoldCube, 3)];
    let expected = [version(10), version(11)];
    let actual = [legacy(10, &a), legacy(11, &b)];
    let observation = import(&expected, &actual);
    let plan = plan_legacy_material_import(observation).unwrap();
    assert_eq!(plan.roster_revision, 17);
    assert_eq!(plan.balances.scope(), scope(0));
    assert_eq!(plan.balances.quantity(K::ColorlessCube), 12);
    assert_eq!(plan.balances.quantity(K::EpicSoul), 2);
    assert_eq!(plan.balances.quantity(K::GoldCube), 3);
    assert_eq!(plan.balances.quantity(K::CommonSoul), 0);
    assert_eq!(plan.sources.len(), 4);
    assert_eq!(plan.sources[0].version, version(10));
    assert_eq!(plan.sources[0].slot, 367);
    assert_eq!(plan.sources[0].quantity, 5);
    assert!(plan.sources.iter().all(|row| row.slot == row.kind.slot()));
    assert_eq!(a[2].item, 3166);
    assert_eq!(
        plan_legacy_material_import(LegacyMaterialImportObservation {
            shared_authority_verified_absent: false,
            ..observation
        }),
        Err(E::AlreadyInitialized)
    );
}

#[test]
fn migration_rejects_incomplete_or_mirrored_accounts_legacy_aliases_conflicts_and_locks() {
    let a = [physical(K::ColorlessCube, 5)];
    let expected = [version(10)];
    let actual = [legacy(10, &a)];
    let valid = import(&expected, &actual);
    assert_eq!(
        plan_legacy_material_import(LegacyMaterialImportObservation {
            complete_roster: false,
            ..valid
        }),
        Err(E::UnverifiedLegacySources)
    );
    assert_eq!(
        plan_legacy_material_import(LegacyMaterialImportObservation {
            all_roles_offline: false,
            ..valid
        }),
        Err(E::UnverifiedLegacySources)
    );
    let mirror = [LegacyRoleMaterialObservation {
        verified_independent_physical_rows: false,
        ..actual[0]
    }];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &mirror)),
        Err(E::UnverifiedLegacySources)
    );
    let foreign = [LegacyRoleMaterialObservation {
        owner: account(99),
        ..actual[0]
    }];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &foreign)),
        Err(E::WrongAccount)
    );
    let locked = [LegacyRoleMaterialObservation {
        locked_slots: &[367],
        ..actual[0]
    }];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &locked)),
        Err(E::Locked)
    );
    let gold_alias = [LegacyPhysicalMaterialRow {
        slot: 121,
        ..physical(K::GoldCube, 8)
    }];
    let soul_alias = [LegacyPhysicalMaterialRow {
        slot: 121,
        ..physical(K::EpicSoul, 2)
    }];
    let wrong_fixed = [LegacyPhysicalMaterialRow {
        item: 3166,
        ..physical(K::GoldCube, 8)
    }];
    for rows in [&gold_alias[..], &soul_alias, &wrong_fixed] {
        let actual = [legacy(10, rows)];
        assert_eq!(
            plan_legacy_material_import(import(&expected, &actual)),
            Err(E::InvalidPhysicalSlot)
        );
    }
    let metadata = [LegacyPhysicalMaterialRow {
        plain_quantity_record: false,
        ..physical(K::ColorlessCube, 5)
    }];
    let actual = [legacy(10, &metadata)];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &actual)),
        Err(E::ConflictingLegacyMetadata)
    );
    let dup = [physical(K::GoldCube, 3), physical(K::GoldCube, 4)];
    let actual = [legacy(10, &dup)];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &actual)),
        Err(E::DuplicateSlot)
    );
}

#[test]
fn migration_never_saturates_or_accepts_duplicate_roster_or_stale_role() {
    let a = [physical(K::EpicSoul, u64::from(SHARED_MATERIAL_MAX))];
    let b = [physical(K::EpicSoul, 1)];
    let expected = [version(10), version(11)];
    let actual = [legacy(10, &a), legacy(11, &b)];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &actual)),
        Err(E::Overflow)
    );
    let duplicate = [version(10), version(10)];
    assert_eq!(
        plan_legacy_material_import(import(&duplicate, &actual)),
        Err(E::DuplicateRole)
    );
    let duplicate_actual = [legacy(10, &a), legacy(10, &b)];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &duplicate_actual)),
        Err(E::DuplicateRole)
    );
    let stale = [
        LegacyRoleMaterialObservation {
            version: LegacyMaterialRoleVersion {
                role: role(10),
                revision: 6,
            },
            ..actual[0]
        },
        actual[1],
    ];
    assert_eq!(
        plan_legacy_material_import(import(&expected, &stale)),
        Err(E::StaleObservation)
    );
}
