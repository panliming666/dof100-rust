use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::{
        BirthEquipmentInstance, BirthEquipmentPosition as Position, NativeBirthItemLedger,
    },
    native_dgn3_starter_wear::{NativeDgn3WearDraw as Draw, NativeDgn3WearError},
    native_fresh_role::{NativeFreshRoleProfile, plan_native_fresh_role},
    native_job9_tutorial_starter_wear::{
        NativeJob9TutorialStarterWearError as E, NativeJob9TutorialStarterWearObservation,
        plan_native_job9_tutorial_starter_wear,
    },
    native_job9_tutorial_wear_scope::{
        NativeJob9WearError, NativeJob9WearRequest, NativeJob9WearScope,
    },
    native_job9_tutorial_xp::{
        NativeJob9TutorialScope, NativeJob9TutorialXpLedger, TrustedJob9TutorialDeath,
    },
    native_level_progression::OriginalLevelXp,
    native_starter_move::StarterMoveScope,
    native_tutorial::ordinary_tutorial,
};
use std::num::NonZeroU64;

fn tutorial() -> NativeJob9TutorialScope {
    NativeJob9TutorialScope {
        realm: NativeRealmKey::new(NonZeroU64::MIN),
        owner: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        run: NonZeroU64::new(3).unwrap(),
    }
}
fn scope() -> NativeJob9WearScope {
    NativeJob9WearScope {
        role_revision: 17,
        assets: StarterMoveScope {
            owner: tutorial().owner,
            character: tutorial().character,
            revision: 5,
        },
    }
}
fn profile() -> NativeFreshRoleProfile {
    plan_native_fresh_role(9, 0, 0).unwrap()
}
fn rows(profile: &NativeFreshRoleProfile) -> [BirthEquipmentInstance; 6] {
    *NativeBirthItemLedger::from_starter(profile.starter_equipment())
        .unwrap()
        .instances()
}
fn observation<'a>(
    profile: &'a NativeFreshRoleProfile,
    instances: &'a [BirthEquipmentInstance],
) -> NativeJob9TutorialStarterWearObservation<'a> {
    NativeJob9TutorialStarterWearObservation {
        scope: scope(),
        profile,
        complete_starter_only: true,
        instances,
    }
}
fn request(ledger: &NativeJob9TutorialXpLedger, map: u32, actor: u16) -> NativeJob9WearRequest {
    NativeJob9WearRequest {
        scope: scope(),
        death: TrustedJob9TutorialDeath {
            scope: tutorial(),
            expected_revision: ledger.revision(),
            map,
            actor,
        },
        alive: Some(true),
        scene_removal: Some(false),
        settlement_started: Some(false),
        settlement_published: Some(false),
        acceleration_active: Some(false),
    }
}
fn fixture() -> (
    NativeFreshRoleProfile,
    NativeJob9TutorialXpLedger,
    OriginalLevelXp,
) {
    let p = profile();
    let mut xp = OriginalLevelXp::level_one();
    let mut ledger = NativeJob9TutorialXpLedger::start(tutorial(), &p, xp, false).unwrap();
    for room in ordinary_tutorial(9).unwrap().rooms {
        ledger = ledger
            .plan_loaded(tutorial(), ledger.revision(), xp, room.map, room.x, room.y)
            .unwrap();
        if room.map == 61012 {
            break;
        }
        for &actor in room.enemies {
            let plan = ledger
                .plan_observed_death(request(&ledger, room.map, actor).death, xp)
                .unwrap();
            xp = plan.progression().unwrap().after;
            ledger = plan.next().clone();
        }
    }
    assert_eq!(ledger.loaded_room().unwrap().map, 61012);
    assert_eq!(xp.total_exp(), 858);
    (p, ledger, xp)
}

fn two_draws() -> Draw {
    Draw {
        weapon: 0,
        armor: 0,
        armor_part: Some(15),
    }
}

#[test]
fn exact_job9_six_starter_identities_and_known_durability_plan_at_actual_first_event() {
    let (p, ledger, xp) = fixture();
    let mut r = rows(&p);
    assert_eq!(
        r.map(|row| row.item.get()),
        [
            101010912, 400180181, 400080184, 400230179, 400130181, 400280186
        ]
    );
    assert_eq!(
        r.map(|row| row.current_durability),
        [45, 32, 40, 26, 34, 26]
    );
    assert_eq!(r.map(|row| row.local_id.get()), [1, 2, 3, 4, 5, 6]);
    r[0].locked = true;
    let before = r;
    // Actual source trace map61012 actor401 emitted wear14; its slot/sample
    // is not known. These are explicit deterministic hypothetical draws.
    let plan = plan_native_job9_tutorial_starter_wear(
        &ledger,
        xp,
        &observation(&p, &r),
        request(&ledger, 61012, 401),
        Some(two_draws()),
    )
    .unwrap();
    assert_eq!(plan.event.unwrap().actor(), 401);
    assert_eq!(plan.event.unwrap().map(), 61012);
    assert_eq!(plan.changes.len(), 2);
    assert_eq!(plan.changes[0].canonical_key, 65547);
    assert_eq!(plan.changes[0].before, r[0]);
    assert_eq!(plan.changes[0].after_durability, 44);
    assert_eq!(plan.changes[1].canonical_key, 65551);
    assert_eq!(plan.changes[1].before, r[4]);
    assert_eq!(plan.changes[1].after_durability, 33);
    assert_eq!(r, before);
    assert_eq!(ledger.credited_count(), 11);
}

#[test]
fn first_no_wear_and_following_or_replayed_actors_never_draw_again() {
    let (p, ledger, xp) = fixture();
    let r = rows(&p);
    let first = request(&ledger, 61012, 401);
    let plan = plan_native_job9_tutorial_starter_wear(
        &ledger,
        xp,
        &observation(&p, &r),
        first,
        Some(Draw {
            weapon: 11,
            armor: 17,
            armor_part: None,
        }),
    )
    .unwrap();
    assert!(plan.event.is_some());
    assert!(plan.changes.is_empty());
    let advanced = ledger.plan_observed_death(first.death, xp).unwrap();
    let next = advanced.next();
    let next_xp = advanced.progression().unwrap().after;
    for actor in [401, 402] {
        let q = request(next, 61012, actor);
        let plan =
            plan_native_job9_tutorial_starter_wear(next, next_xp, &observation(&p, &r), q, None)
                .unwrap();
        assert!(plan.event.is_none());
        assert!(plan.changes.is_empty());
        assert_eq!(
            plan_native_job9_tutorial_starter_wear(
                next,
                next_xp,
                &observation(&p, &r),
                q,
                Some(two_draws()),
            ),
            Err(E::Assets(NativeDgn3WearError::InvalidDraw))
        );
    }
}

#[test]
fn zero_durability_and_empty_wear_position_do_not_retarget_and_invalid_facts_fail() {
    let (p, ledger, xp) = fixture();
    let mut r = rows(&p);
    let q = request(&ledger, 61012, 401);
    r[0].current_durability = 0;
    r[4].position = Position::Bag(9);
    let plan = plan_native_job9_tutorial_starter_wear(
        &ledger,
        xp,
        &observation(&p, &r),
        q,
        Some(two_draws()),
    )
    .unwrap();
    assert!(plan.event.is_some());
    assert!(plan.changes.is_empty());

    let mut wrong = q;
    wrong.scope.assets.revision += 1;
    assert_eq!(
        plan_native_job9_tutorial_starter_wear(
            &ledger,
            xp,
            &observation(&p, &r),
            wrong,
            Some(two_draws())
        ),
        Err(E::Event(NativeJob9WearError::WrongScope))
    );
    assert_eq!(
        plan_native_job9_tutorial_starter_wear(&ledger, xp, &observation(&p, &r), q, None),
        Err(E::Assets(NativeDgn3WearError::UnknownFacts))
    );
    assert_eq!(
        plan_native_job9_tutorial_starter_wear(
            &ledger,
            xp,
            &observation(&p, &r),
            q,
            Some(Draw {
                weapon: 0,
                armor: 0,
                armor_part: None
            }),
        ),
        Err(E::Assets(NativeDgn3WearError::InvalidDraw))
    );
    let mut incomplete = observation(&p, &r);
    incomplete.complete_starter_only = false;
    assert_eq!(
        plan_native_job9_tutorial_starter_wear(&ledger, xp, &incomplete, q, Some(two_draws())),
        Err(E::Assets(NativeDgn3WearError::IncompleteEquipment))
    );
    r[0].current_durability = u16::MAX;
    assert_eq!(
        plan_native_job9_tutorial_starter_wear(
            &ledger,
            xp,
            &observation(&p, &r),
            q,
            Some(two_draws())
        ),
        Err(E::Assets(NativeDgn3WearError::InvalidDurability))
    );
}
