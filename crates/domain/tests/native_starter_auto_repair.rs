use dof100_domain::{
    AccountId, CharacterId, FatigueDay,
    native_birth_item_ledger::{BirthEquipmentPosition as Position, NativeBirthItemLedger},
    native_fresh_role::{NativeFreshRoleProfile, plan_native_fresh_role},
    native_starter_auto_repair::{
        AutoRepairDurabilityEvidence as Record, StarterAutoRepairError as E,
        StarterAutoRepairObservation, StarterAutoRepairRow, StarterAutoRepairScene as Scene,
        StarterAutoRepairScope, StarterAutoRepairTerms, plan_starter_auto_repair,
    },
    native_starter_move::StarterMoveScope,
};

const NOW: i64 = 14 * 86400 - 7200;

fn scope() -> StarterAutoRepairScope {
    StarterAutoRepairScope {
        role_revision: 17,
        account_revision: 5,
        assets: StarterMoveScope {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
            revision: 3,
        },
    }
}
fn profile() -> NativeFreshRoleProfile {
    plan_native_fresh_role(9, 0, 0).unwrap()
}
fn rows(p: &NativeFreshRoleProfile) -> Vec<StarterAutoRepairRow> {
    NativeBirthItemLedger::from_starter(p.starter_equipment())
        .unwrap()
        .instances()
        .iter()
        .map(|&instance| StarterAutoRepairRow {
            instance,
            evidence: Record::KnownFreshAbsent,
        })
        .collect()
}
fn damage(row: &mut StarterAutoRepairRow, current: u16) {
    row.evidence = Record::ExplicitRecord;
    row.instance.current_durability = current;
}
fn observation<'a>(
    profile: &'a NativeFreshRoleProfile,
    rows: &'a [StarterAutoRepairRow],
) -> StarterAutoRepairObservation<'a> {
    StarterAutoRepairObservation {
        scope: scope(),
        profile,
        scene: Scene::Dungeon { dungeon: 3 },
        service: Some(StarterAutoRepairTerms {
            day: FatigueDay::from_unix_seconds(NOW),
            repair_until: NOW + 10,
            repairs: 5,
        }),
        now_utc: Some(NOW),
        gold: 321,
        complete_starter_only: true,
        rows,
    }
}

#[test]
fn one_recorded_broken_eligible_item_repairs_all_recorded_damaged_eligible_once() {
    let p = profile();
    let mut r = rows(&p);
    damage(&mut r[0], 0);
    r[0].instance.locked = true;
    damage(&mut r[1], 31);
    damage(&mut r[2], 2);
    r[2].instance.position = Position::Bag(3);
    damage(&mut r[4], 1);
    r[4].instance.position = Position::Bag(9);
    let before = r.clone();
    let plan = plan_starter_auto_repair(&observation(&p, &r), scope()).unwrap();
    assert_eq!(plan.scope, scope());
    assert_eq!(plan.gold, 321);
    assert_eq!(plan.terms_before.repairs, 5);
    assert_eq!(plan.terms_after.repairs, 6);
    assert_eq!(plan.terms_after.repair_until, NOW + 10);
    assert_eq!(plan.changes.len(), 3);
    assert_eq!(
        plan.changes
            .iter()
            .map(|c| (c.canonical_key, c.after_durability))
            .collect::<Vec<_>>(),
        [(65547, 45), (65548, 32), (3, 40)]
    );
    assert_eq!(plan.changes[0].before, r[0].instance);
    assert!(plan.changes[0].before.locked);
    assert_eq!(r, before);
}

#[test]
fn ordinary_bag_broken_or_only_damage_or_fresh_absence_does_not_trigger() {
    let p = profile();
    let mut r = rows(&p);
    assert_eq!(
        plan_starter_auto_repair(&observation(&p, &r), scope()),
        Err(E::NoBrokenEligible)
    );
    damage(&mut r[0], 0);
    r[0].instance.position = Position::Bag(9);
    damage(&mut r[1], 1);
    assert_eq!(
        plan_starter_auto_repair(&observation(&p, &r), scope()),
        Err(E::NoBrokenEligible)
    );
    r[0].instance.position = Position::Bag(8);
    let plan = plan_starter_auto_repair(&observation(&p, &r), scope()).unwrap();
    assert_eq!(plan.changes.len(), 2);
    assert_eq!(plan.changes[0].canonical_key, 8);
}

#[test]
fn original_account_day_expiry_daily_cap_and_rollback_are_explicit() {
    let p = profile();
    let mut r = rows(&p);
    damage(&mut r[0], 0);
    let mut obs = observation(&p, &r);
    let base = obs.service.unwrap();
    obs.service = Some(StarterAutoRepairTerms { repairs: 6, ..base });
    assert_eq!(plan_starter_auto_repair(&obs, scope()), Err(E::Exhausted));
    obs.service = Some(StarterAutoRepairTerms {
        repair_until: NOW,
        ..base
    });
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::InactiveService)
    );
    obs.service = Some(StarterAutoRepairTerms {
        repair_until: 0,
        ..base
    });
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::InactiveService)
    );
    obs.service = Some(StarterAutoRepairTerms { repairs: 7, ..base });
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::InvalidService)
    );
    obs.service = Some(StarterAutoRepairTerms {
        day: FatigueDay::from_unix_seconds(NOW - 1),
        repairs: 6,
        ..base
    });
    let plan = plan_starter_auto_repair(&obs, scope()).unwrap();
    assert_eq!(plan.terms_before.repairs, 6);
    assert_eq!(plan.terms_after.repairs, 1);
    assert_eq!(plan.terms_after.day, FatigueDay::from_unix_seconds(NOW));
    obs.service = Some(StarterAutoRepairTerms {
        day: FatigueDay::from_unix_seconds(NOW + 86400),
        ..base
    });
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::InvalidService)
    );
    obs.service = None;
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::UnknownObservation)
    );
}

#[test]
fn invalid_scope_scene_or_unknown_legacy_record_does_not_repair() {
    let p = profile();
    let mut r = rows(&p);
    damage(&mut r[0], 0);
    let mut obs = observation(&p, &r);
    let mut other = scope();
    other.account_revision += 1;
    assert_eq!(plan_starter_auto_repair(&obs, other), Err(E::WrongScope));
    obs.scene = Scene::Other;
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::InvalidScene)
    );
    obs.scene = Scene::Dungeon { dungeon: 0 };
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::InvalidScene)
    );
    obs = observation(&p, &r);
    obs.now_utc = None;
    assert_eq!(
        plan_starter_auto_repair(&obs, scope()),
        Err(E::UnknownObservation)
    );
    r[0].evidence = Record::KnownFreshAbsent;
    assert_eq!(
        plan_starter_auto_repair(&observation(&p, &r), scope()),
        Err(E::InvalidDurability)
    );
    r[0].evidence = Record::Unknown;
    assert_eq!(
        plan_starter_auto_repair(&observation(&p, &r), scope()),
        Err(E::UnknownObservation)
    );
}
