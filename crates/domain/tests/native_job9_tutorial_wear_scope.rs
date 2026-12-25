use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_fresh_role::plan_native_fresh_role,
    native_job9_tutorial_wear_scope::{
        NativeJob9WearError as E, NativeJob9WearRequest, NativeJob9WearScope,
        observe_native_job9_first_wear,
    },
    native_job9_tutorial_xp::{
        NativeJob9TutorialScope, NativeJob9TutorialXpError, NativeJob9TutorialXpLedger,
        TrustedJob9TutorialDeath,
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
fn first_room_with_enemies() -> NativeJob9TutorialXpLedger {
    let profile = plan_native_fresh_role(9, 0, 0).unwrap();
    let xp = OriginalLevelXp::level_one();
    NativeJob9TutorialXpLedger::start(tutorial(), &profile, xp, false)
        .unwrap()
        .plan_loaded(tutorial(), 0, xp, 61007, 0, 0)
        .unwrap()
        .plan_loaded(tutorial(), 1, xp, 61008, 1, 0)
        .unwrap()
}

#[test]
fn actual_job9_route_has_six_room_first_deaths_including_observed_61012_actor401() {
    let profile = plan_native_fresh_role(9, 0, 0).unwrap();
    let mut xp = OriginalLevelXp::level_one();
    let mut ledger = NativeJob9TutorialXpLedger::start(tutorial(), &profile, xp, false).unwrap();
    let mut attempts = Vec::new();
    for room in ordinary_tutorial(9).unwrap().rooms {
        ledger = ledger
            .plan_loaded(tutorial(), ledger.revision(), xp, room.map, room.x, room.y)
            .unwrap();
        for (index, &actor) in room.enemies.iter().enumerate() {
            let q = request(&ledger, room.map, actor);
            let before = ledger.clone();
            let observed = observe_native_job9_first_wear(&ledger, xp, scope(), q).unwrap();
            assert_eq!(ledger, before);
            if index == 0 {
                let candidate = observed.unwrap();
                assert_eq!(candidate.scope(), scope());
                assert_eq!(candidate.tutorial(), tutorial());
                assert_eq!(candidate.prior_tutorial_revision(), ledger.revision());
                attempts.push((candidate.map(), candidate.actor()));
            } else {
                assert_eq!(observed, None);
            }
            // This is the independent existing pure XP projection, not a
            // committed role wear or actual RNG result.
            let plan = ledger.plan_observed_death(q.death, xp).unwrap();
            xp = plan.progression().unwrap().after;
            ledger = plan.next().clone();
            let replay = request(&ledger, room.map, actor);
            assert_eq!(
                observe_native_job9_first_wear(&ledger, xp, scope(), replay),
                Ok(None)
            );
        }
    }
    assert_eq!(
        attempts,
        [
            (61008, 401),
            (61009, 401),
            (61010, 401),
            (61011, 401),
            (61012, 401),
            (61013, 401)
        ]
    );
    assert_eq!(ledger.credited_count(), 16);
    assert_eq!(xp.total_exp(), 1248);
}

#[test]
fn first_death_is_first_actual_actor_not_a_fixed_actor_number() {
    let ledger = first_room_with_enemies();
    let xp = OriginalLevelXp::level_one();
    let second_number_first = request(&ledger, 61008, 402);
    let observation = observe_native_job9_first_wear(&ledger, xp, scope(), second_number_first)
        .unwrap()
        .unwrap();
    assert_eq!(observation.actor(), 402);
    let plan = ledger
        .plan_observed_death(second_number_first.death, xp)
        .unwrap();
    let new_ledger = plan.next();
    let new_xp = plan.progression().unwrap().after;
    let first_number_second = request(new_ledger, 61008, 401);
    assert_eq!(
        observe_native_job9_first_wear(new_ledger, new_xp, scope(), first_number_second),
        Ok(None)
    );
}

#[test]
fn unknown_ineligible_or_stale_event_never_creates_a_wear_boundary() {
    let ledger = first_room_with_enemies();
    let xp = OriginalLevelXp::level_one();
    let valid = request(&ledger, 61008, 401);
    let mut q = valid;
    q.scope.assets.revision += 1;
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::WrongScope)
    );
    q = valid;
    q.death.scope.run = NonZeroU64::new(9).unwrap();
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::WrongScope)
    );
    q = valid;
    q.death.expected_revision -= 1;
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::Death(NativeJob9TutorialXpError::Stale))
    );
    q = valid;
    q.death.actor = 409;
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::Death(NativeJob9TutorialXpError::UnknownActor))
    );
    q = valid;
    q.alive = None;
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::UnknownFacts)
    );
    q = valid;
    q.scene_removal = Some(true);
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::Ineligible)
    );
    q = valid;
    q.settlement_published = Some(true);
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::Ineligible)
    );
    q = valid;
    q.acceleration_active = Some(true);
    assert_eq!(
        observe_native_job9_first_wear(&ledger, xp, scope(), q),
        Err(E::Ineligible)
    );
    let incorrect_xp = OriginalLevelXp::restore(1, 78).unwrap();
    assert_eq!(
        observe_native_job9_first_wear(&ledger, incorrect_xp, scope(), valid),
        Err(E::Death(NativeJob9TutorialXpError::InconsistentExperience))
    );
}
