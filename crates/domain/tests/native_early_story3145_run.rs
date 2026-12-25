use dof100_domain::{
    AccountId, CharacterId, native_early_story3145 as catalog, native_early_story3145_run::*,
    native_story::StoryEntry,
};
use std::num::NonZeroU64;

fn admission() -> AdmissionObservation {
    AdmissionObservation {
        entry: StoryEntry {
            account: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
            stamp: NonZeroU64::new(3).unwrap(),
        },
        quest: 3145,
        dungeon: 3,
        maze: 1,
        first_map: 76121,
        original_admission_confirmed: true,
    }
}

fn load(visit: RoomVisit) -> LoadObservation {
    LoadObservation {
        visit,
        original_load_confirmed: true,
    }
}

fn movement(visit: RoomVisit, to_map: u32) -> MoveObservation {
    MoveObservation {
        from: visit,
        to_map,
        original_move_confirmed: true,
    }
}

fn combat(visit: RoomVisit, placement: u16, template: u32) -> CombatObservation {
    CombatObservation {
        visit,
        placement,
        template,
        original_death_confirmed: true,
    }
}

#[test]
fn exact_original_door_masks_and_route() {
    let rooms = catalog::route(3145, 3, 1).unwrap();
    for i in 0..rooms.len() {
        for j in 0..rooms.len() {
            assert_eq!(
                has_original_door(rooms[i].map, rooms[j].map),
                i.abs_diff(j) == 1
            );
        }
    }
    assert!(!has_original_door(76121, 61007));
    assert!(!has_original_door(61007, 76121));
    assert_eq!(
        EarlyStoryRunObservation::start(AdmissionObservation {
            original_admission_confirmed: false,
            ..admission()
        }),
        Err(RunError::AdmissionNotConfirmed)
    );
    assert_eq!(
        EarlyStoryRunObservation::start(AdmissionObservation {
            first_map: 76122,
            ..admission()
        }),
        Err(RunError::UnsupportedRoute)
    );
    assert_eq!(
        EarlyStoryRunObservation::start(AdmissionObservation {
            maze: 0,
            ..admission()
        }),
        Err(RunError::UnsupportedRoute)
    );
}

#[test]
fn first_room_observations_and_move_load_split() {
    let mut run = EarlyStoryRunObservation::start(admission()).unwrap();
    let first = run.visit();
    assert_eq!(first.map, 76121);
    assert!(!run.loaded());
    let original = run.clone();
    assert_eq!(
        run.observe_combat(combat(first, 402, 1)),
        Err(RunError::NotLoaded)
    );
    assert_eq!(
        run.observe_move(movement(first, 76122)),
        Err(RunError::NotLoaded)
    );
    assert_eq!(run, original);
    assert_eq!(run.observe_load(load(first)), Ok(LoadResult::Loaded));
    for id in 402..=405 {
        assert!(matches!(
            run.observe_combat(combat(first, id, 1)),
            Ok(CombatResult::Observed(_))
        ));
    }
    assert!(run.current_enemy_set_observed());
    assert_eq!(
        run.observe_combat(combat(first, 402, 1)),
        Ok(CombatResult::AlreadyObserved)
    );
    assert_eq!(run.observe_load(load(first)), Ok(LoadResult::AlreadyLoaded));
    assert_eq!(
        run.observed_placements(76121).collect::<Vec<_>>(),
        [402, 403, 404, 405]
    );
    let second = run.observe_move(movement(first, 76122)).unwrap();
    assert_eq!(second.ordinal, 1);
    assert!(!run.loaded());
    assert!(!run.current_enemy_set_observed());
    let pending = run.clone();
    assert_eq!(run.observe_load(load(first)), Err(RunError::WrongVisit));
    assert_eq!(
        run.observe_combat(combat(second, 406, 1)),
        Err(RunError::NotLoaded)
    );
    assert_eq!(run, pending);
    assert_eq!(run.observe_load(load(second)), Ok(LoadResult::Loaded));
    assert!(matches!(
        run.observe_combat(combat(second, 406, 1)),
        Ok(CombatResult::Observed(_))
    ));
    let revisit = run.observe_move(movement(second, 76121)).unwrap();
    assert_eq!(revisit.ordinal, 2);
    assert_eq!(run.observe_load(load(revisit)), Ok(LoadResult::Loaded));
    assert!(run.current_enemy_set_observed());
    assert_eq!(
        run.observe_combat(combat(first, 402, 1)),
        Err(RunError::WrongVisit)
    );
    assert_eq!(
        run.observe_combat(combat(revisit, 402, 1)),
        Ok(CombatResult::AlreadyObserved)
    );
    assert_eq!(run.observed_placements(76122).collect::<Vec<_>>(), [406]);
}

#[test]
fn observing_all_source_rooms_does_not_generate_settlement() {
    let mut run = EarlyStoryRunObservation::start(admission()).unwrap();
    let rooms = catalog::route(3145, 3, 1).unwrap();
    let mut count = 0;
    for (i, room) in rooms.iter().enumerate() {
        let current = run.visit();
        assert_eq!(current.map, room.map);
        assert_eq!(run.observe_load(load(current)), Ok(LoadResult::Loaded));
        for actor in room.actors {
            let observation = combat(current, actor.placement, actor.template);
            if actor.hostile {
                assert_eq!(
                    run.observe_combat(observation),
                    Ok(CombatResult::Observed(*actor))
                );
                count += 1;
            } else {
                let before = run.clone();
                assert_eq!(
                    run.observe_combat(observation),
                    Err(RunError::InvalidActor(
                        catalog::ObservationError::NonHostile
                    ))
                );
                assert_eq!(run, before);
            }
        }
        assert!(run.current_enemy_set_observed());
        if let Some(next) = rooms.get(i + 1) {
            run.observe_move(movement(current, next.map)).unwrap();
        }
    }
    assert_eq!(count, 28);
    assert_eq!(run.visit().map, 76126);
    assert_eq!(run.observed_placements(76126).collect::<Vec<_>>(), [429]);
}

#[test]
fn wrong_context_and_unconfirmed_operations_do_not_change_observation() {
    let mut run = EarlyStoryRunObservation::start(admission()).unwrap();
    let first = run.visit();
    run.observe_load(load(first)).unwrap();
    let before = run.clone();
    assert_eq!(
        run.observe_combat(CombatObservation {
            original_death_confirmed: false,
            ..combat(first, 402, 1)
        }),
        Err(RunError::NotConfirmed)
    );
    assert_eq!(
        run.observe_combat(combat(first, 429, 107000903)),
        Err(RunError::InvalidActor(
            catalog::ObservationError::UnknownActor
        ))
    );
    assert_eq!(
        run.observe_combat(combat(first, 402, 2)),
        Err(RunError::InvalidActor(
            catalog::ObservationError::WrongTemplate
        ))
    );
    let mut foreign = first;
    foreign.entry.character = CharacterId::new(9).unwrap();
    assert_eq!(
        run.observe_combat(combat(foreign, 402, 1)),
        Err(RunError::WrongVisit)
    );
    assert_eq!(
        run.observe_move(movement(first, 76123)),
        Err(RunError::WrongDoor)
    );
    assert_eq!(
        run.observe_move(MoveObservation {
            original_move_confirmed: false,
            ..movement(first, 76122)
        }),
        Err(RunError::NotConfirmed)
    );
    assert_eq!(run, before);
    // 3145 does not have an extra server full-room clear gate. Here the
    // actual owner confirms movement; the pure observer does not grant it.
    assert!(!run.current_enemy_set_observed());
    assert!(run.observe_move(movement(first, 76122)).is_ok());
}
