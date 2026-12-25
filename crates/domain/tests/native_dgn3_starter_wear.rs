use dof100_domain::{
    AccountId, CharacterId,
    native_birth_item_ledger::{
        BirthEquipmentInstance, BirthEquipmentPosition as Position, NativeBirthItemLedger,
    },
    native_dgn3_starter_wear::{
        NativeDgn3WearDraw as Draw, NativeDgn3WearError as E, NativeDgn3WearObservation,
        NativeDgn3WearRequest, NativeDgn3WearScope, plan_native_dgn3_starter_wear,
    },
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, FIRST_MAP, MAZE, ObservationError,
        QUEST, TARGET_MAP, route,
    },
    native_fresh_role::{NativeFreshRoleProfile, plan_native_fresh_role},
    native_starter_move::{
        NativeStarterMoveState, StarterMoveRequest, StarterMoveScope, StarterMoveTarget,
    },
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;

fn scope() -> NativeDgn3WearScope {
    NativeDgn3WearScope {
        role_revision: 11,
        assets: StarterMoveScope {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
            revision: 7,
        },
    }
}
fn entry() -> StoryEntry {
    StoryEntry {
        account: scope().assets.owner,
        character: scope().assets.character,
        stamp: NonZeroU64::new(3).unwrap(),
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
) -> NativeDgn3WearObservation<'a> {
    NativeDgn3WearObservation {
        scope: scope(),
        profile,
        complete_starter_only: true,
        instances,
    }
}
fn request(map: u32, placement: u16, template: u32) -> NativeDgn3WearRequest {
    NativeDgn3WearRequest {
        scope: scope(),
        room: CurrentRoomObservation {
            entry: entry(),
            quest: QUEST,
            dungeon: DUNGEON,
            maze: MAZE,
            map,
            phase: RoomPhase::Loaded,
            selected: true,
            ordinary_story: true,
            active_eligible_quest: true,
            completed_quest: false,
        },
        actor: ActorObservation {
            entry: entry(),
            map,
            placement,
            template,
        },
        first_confirmed_actor_death: Some(true),
        preceding_room_deaths: Some(0),
        scene_removal: Some(false),
        alive: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        acceleration_active: Some(false),
        draw: Some(Draw {
            weapon: 0,
            armor: 0,
            armor_part: Some(15),
        }),
    }
}

#[test]
fn first_actor_death_selects_weapon_and_exact_armor_without_mutating_instances() {
    let p = profile();
    let mut r = rows(&p);
    // Combat wear does not exempt locked equipment or clear its lock.
    r[0].locked = true;
    let before = r;
    let plan =
        plan_native_dgn3_starter_wear(&observation(&p, &r), request(FIRST_MAP, 402, 1)).unwrap();
    assert!(plan.attempted);
    assert_eq!(plan.scope, scope());
    assert_eq!(plan.changes.len(), 2);
    assert_eq!(plan.changes[0].canonical_key, 65547);
    assert_eq!(plan.changes[0].before, r[0]);
    assert_eq!(
        plan.changes[0].after_durability,
        r[0].current_durability - 1
    );
    assert_eq!(plan.changes[1].canonical_key, 65551);
    assert_eq!(plan.changes[1].before, r[4]);
    assert_eq!(
        plan.changes[1].after_durability,
        r[4].current_durability - 1
    );
    assert_eq!(r, before);
}

#[test]
fn each_original_room_uses_independent_draws_once_and_no_wear_does_not_propose_a_write() {
    let p = profile();
    let r = rows(&p);
    for room in route(QUEST, DUNGEON, MAZE).unwrap() {
        let actor = room.actors.iter().find(|actor| actor.hostile).unwrap();
        let mut q = request(room.map, actor.placement, actor.template);
        q.draw = Some(Draw {
            weapon: 11,
            armor: 17,
            armor_part: None,
        });
        let plan = plan_native_dgn3_starter_wear(&observation(&p, &r), q).unwrap();
        assert!(plan.attempted);
        assert!(plan.changes.is_empty());
        if let Some(second) = room.actors.iter().filter(|actor| actor.hostile).nth(1) {
            q.actor.placement = second.placement;
            q.actor.template = second.template;
            q.preceding_room_deaths = Some(1);
            assert_eq!(
                plan_native_dgn3_starter_wear(&observation(&p, &r), q),
                Err(E::InvalidDraw)
            );
            q.draw = None;
            let plan = plan_native_dgn3_starter_wear(&observation(&p, &r), q).unwrap();
            assert!(!plan.attempted);
            assert!(plan.changes.is_empty());
        }
    }
}

#[test]
fn empty_selected_position_and_broken_gear_do_not_redirect_wear() {
    let p = profile();
    let mut r = rows(&p);
    r[0].current_durability = 0;
    r[4].position = Position::Bag(9);
    let plan =
        plan_native_dgn3_starter_wear(&observation(&p, &r), request(FIRST_MAP, 402, 1)).unwrap();
    assert!(plan.attempted);
    assert!(plan.changes.is_empty());

    let mut q = request(FIRST_MAP, 402, 1);
    q.draw = Some(Draw {
        weapon: 1,
        armor: 0,
        armor_part: Some(12),
    });
    let plan = plan_native_dgn3_starter_wear(&observation(&p, &r), q).unwrap();
    assert_eq!(plan.changes.len(), 1);
    assert_eq!(plan.changes[0].canonical_key, 65548);
}

#[test]
fn rejects_unknown_wrong_scope_duplicate_actor_and_invalid_rng_or_asset_snapshot() {
    let p = profile();
    let mut r = rows(&p);
    let valid = request(FIRST_MAP, 402, 1);
    let mut wrong = valid;
    wrong.scope.role_revision += 1;
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::WrongScope)
    );
    wrong = valid;
    wrong.scope.assets.revision += 1;
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::WrongScope)
    );
    wrong = valid;
    wrong.first_confirmed_actor_death = Some(false);
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::Ineligible)
    );
    wrong = valid;
    wrong.alive = None;
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::UnknownFacts)
    );
    wrong = valid;
    wrong.scene_removal = Some(true);
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::Ineligible)
    );
    wrong = valid;
    wrong.settlement_started = Some(true);
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::Ineligible)
    );
    wrong = valid;
    wrong.draw = Some(Draw {
        weapon: 12,
        armor: 0,
        armor_part: Some(11),
    });
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::InvalidDraw)
    );
    wrong = request(TARGET_MAP, 430, 107000906);
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), wrong),
        Err(E::Route(ObservationError::NonHostile))
    );
    let mut incomplete = observation(&p, &r);
    incomplete.complete_starter_only = false;
    assert_eq!(
        plan_native_dgn3_starter_wear(&incomplete, valid),
        Err(E::IncompleteEquipment)
    );
    r[1].local_id = r[0].local_id;
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), valid),
        Err(E::InvalidInstance)
    );
    r = rows(&p);
    r[0].current_durability = u16::MAX;
    assert_eq!(
        plan_native_dgn3_starter_wear(&observation(&p, &r), valid),
        Err(E::InvalidDurability)
    );
}

#[test]
fn checked_apply_changes_only_actual_current_durability_and_one_asset_revision() {
    let p = profile();
    let ledger = NativeBirthItemLedger::from_starter(p.starter_equipment()).unwrap();
    let mut state = NativeStarterMoveState::from_birth(scope().assets, &p, &ledger).unwrap();
    let before = *state.instances();
    let next_id = state.next_instance();
    let q = request(FIRST_MAP, 402, 1);
    let plan = state.apply_dgn3_first_wear(q).unwrap();
    assert_eq!(plan.scope, scope());
    assert_eq!(plan.changes.len(), 2);
    assert_eq!(state.scope().revision, scope().assets.revision + 1);
    assert_eq!(state.next_instance(), next_id);
    let mut expected = before;
    expected[0].current_durability -= 1;
    expected[4].current_durability -= 1;
    assert_eq!(state.instances(), &expected);
    let committed_candidate = state.clone();
    assert_eq!(state.apply_dgn3_first_wear(q), Err(E::WrongScope));
    assert_eq!(state, committed_candidate);
    // Wrong scope or malformed draw cannot overwrite an accepted candidate.
    let mut q = q;
    q.scope.assets = state.scope();
    q.draw = Some(Draw {
        weapon: 12,
        armor: 1,
        armor_part: None,
    });
    assert_eq!(state.apply_dgn3_first_wear(q), Err(E::InvalidDraw));
    assert_eq!(state, committed_candidate);
}

#[test]
fn checked_apply_empty_worn_slot_no_draw_and_overflow_never_change_assets() {
    let p = profile();
    let ledger = NativeBirthItemLedger::from_starter(p.starter_equipment()).unwrap();
    let mut state = NativeStarterMoveState::from_birth(scope().assets, &p, &ledger).unwrap();
    let weapon = state.instances()[0];
    state
        .apply(StarterMoveRequest {
            scope: state.scope(),
            local_id: weapon.local_id,
            item: weapon.item,
            source: weapon.position,
            target: StarterMoveTarget::AutoBag,
        })
        .unwrap();
    let mut q = request(FIRST_MAP, 402, 1);
    q.scope.assets = state.scope();
    q.draw = Some(Draw {
        weapon: 0,
        armor: 1,
        armor_part: None,
    });
    let before = state.clone();
    assert!(state.apply_dgn3_first_wear(q).unwrap().changes.is_empty());
    assert_eq!(state, before);
    q.preceding_room_deaths = Some(1);
    q.draw = None;
    let plan = state.apply_dgn3_first_wear(q).unwrap();
    assert!(!plan.attempted);
    assert!(plan.changes.is_empty());
    assert_eq!(state, before);

    let maximal = StarterMoveScope {
        revision: u64::MAX,
        ..scope().assets
    };
    let mut state = NativeStarterMoveState::from_birth(maximal, &p, &ledger).unwrap();
    q = request(FIRST_MAP, 402, 1);
    q.scope.assets = maximal;
    let before = state.clone();
    assert_eq!(state.apply_dgn3_first_wear(q), Err(E::RevisionOverflow));
    assert_eq!(state, before);
    q.draw = Some(Draw {
        weapon: 1,
        armor: 1,
        armor_part: None,
    });
    assert!(state.apply_dgn3_first_wear(q).unwrap().changes.is_empty());
    assert_eq!(state, before);
}
