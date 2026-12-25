use dof100_domain::{
    AccountId, CharacterId,
    native_early_story3145::*,
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;

fn entry() -> StoryEntry {
    StoryEntry {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        stamp: NonZeroU64::new(3).unwrap(),
    }
}

fn current(map: u32) -> CurrentRoomObservation {
    CurrentRoomObservation {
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
    }
}

fn actor(map: u32, placement: u16, template: u32) -> ActorObservation {
    ActorObservation {
        entry: entry(),
        map,
        placement,
        template,
    }
}

#[test]
fn exact_layout_and_original_gate_metadata() {
    assert_eq!(
        (QUEST, DUNGEON, MAZE, FIRST_MAP, TARGET_MAP),
        (3145, 3, 1, 76121, 76126)
    );
    assert_eq!(
        (
            GATE_TOWN,
            GATE_AREA,
            GATE_ID,
            MIN_LEVEL,
            FIXED_DIFFICULTY,
            START_COST
        ),
        (38, 2, 2, 1, 0, 1)
    );
    let rooms = route(3145, 3, 1).unwrap();
    assert_eq!(
        rooms.iter().map(|r| (r.map, r.x, r.y)).collect::<Vec<_>>(),
        [
            (76121, 0, 1),
            (76122, 1, 1),
            (76123, 2, 1),
            (76124, 2, 0),
            (76125, 3, 0),
            (76126, 4, 0)
        ]
    );
    for i in 0..rooms.len() {
        for j in 0..rooms.len() {
            assert_eq!(
                adjacent_cells(rooms[i].map, rooms[j].map),
                i.abs_diff(j) == 1
            );
        }
    }
    assert!(!adjacent_cells(76121, 61007));
    assert!(route(4873, 3, 1).is_none());
    assert!(route(3145, 3, 0).is_none());
    assert!(route(3145, 10001, 1).is_none());
    assert!(room(3145, 3, 1, 61007).is_none());
}

#[test]
fn every_actor_matches_only_original_room_placement_and_template() {
    let facts: &[(u32, &[(u16, u32)])] = &[
        (76121, &[(402, 1), (403, 1), (404, 1), (405, 1)]),
        (76122, &[(406, 1), (407, 1), (408, 1), (409, 1), (410, 2)]),
        (
            76123,
            &[
                (411, 1),
                (412, 1),
                (413, 1),
                (414, 2),
                (415, 2),
                (416, 2),
                (417, 1),
            ],
        ),
        (76124, &[(418, 1), (419, 11), (420, 1), (421, 1), (422, 1)]),
        (
            76125,
            &[(423, 11), (424, 2), (425, 2), (426, 11), (427, 1), (428, 2)],
        ),
        (76126, &[(429, 107000903)]),
    ];
    let mut observed = 0;
    for &(map, rows) in facts {
        let original = room(QUEST, DUNGEON, MAZE, map).unwrap();
        assert_eq!(
            original
                .actors
                .iter()
                .filter(|a| a.hostile)
                .map(|a| (a.placement, a.template))
                .collect::<Vec<_>>(),
            rows
        );
        for &(id, template) in rows {
            let found = hostile_membership(current(map), actor(map, id, template)).unwrap();
            assert_eq!(found.level, if id == 427 { 5 } else { 3 });
            assert_eq!(found.team_override, (id == 429).then_some(100));
            assert_eq!(found.boss, id == 429);
            assert_eq!(
                hostile_membership(current(map), actor(map, id, u32::MAX)),
                Err(ObservationError::WrongTemplate)
            );
            for &(other, _) in facts {
                if other != map {
                    assert_eq!(
                        hostile_membership(current(other), actor(other, id, template)),
                        Err(ObservationError::UnknownActor)
                    );
                }
            }
            observed += 1;
        }
    }
    assert_eq!(observed, 28);
    let last = room(QUEST, DUNGEON, MAZE, TARGET_MAP).unwrap();
    assert_eq!(last.actors.len(), 2);
    assert_eq!(
        last.actors[1],
        Actor {
            placement: 430,
            template: 107000906,
            level: 3,
            team_override: Some(0),
            hostile: false,
            boss: false
        }
    );
    assert_eq!(
        hostile_membership(current(TARGET_MAP), actor(TARGET_MAP, 430, 107000906)),
        Err(ObservationError::NonHostile)
    );
}

#[test]
fn membership_fails_closed_on_foreign_and_ineligible_context() {
    let here = current(TARGET_MAP);
    let death = actor(TARGET_MAP, 429, 107000903);
    let mut foreign = death;
    foreign.entry.account = AccountId::new(4).unwrap();
    assert_eq!(
        hostile_membership(here, foreign),
        Err(ObservationError::WrongEntry)
    );
    foreign = death;
    foreign.entry.character = CharacterId::new(4).unwrap();
    assert_eq!(
        hostile_membership(here, foreign),
        Err(ObservationError::WrongEntry)
    );
    foreign = death;
    foreign.entry.stamp = NonZeroU64::new(4).unwrap();
    assert_eq!(
        hostile_membership(here, foreign),
        Err(ObservationError::WrongEntry)
    );
    assert_eq!(
        hostile_membership(
            CurrentRoomObservation {
                quest: 4873,
                ..here
            },
            death
        ),
        Err(ObservationError::RouteMismatch)
    );
    assert_eq!(
        hostile_membership(CurrentRoomObservation { maze: 0, ..here }, death),
        Err(ObservationError::RouteMismatch)
    );
    for context in [
        CurrentRoomObservation {
            selected: false,
            ..here
        },
        CurrentRoomObservation {
            ordinary_story: false,
            ..here
        },
        CurrentRoomObservation {
            active_eligible_quest: false,
            ..here
        },
        CurrentRoomObservation {
            completed_quest: true,
            ..here
        },
    ] {
        assert_eq!(
            hostile_membership(context, death),
            Err(ObservationError::Ineligible)
        );
    }
    assert_eq!(
        hostile_membership(
            CurrentRoomObservation {
                phase: RoomPhase::Loading,
                ..here
            },
            death
        ),
        Err(ObservationError::NotLoaded)
    );
    assert_eq!(
        hostile_membership(
            here,
            ActorObservation {
                map: FIRST_MAP,
                ..death
            }
        ),
        Err(ObservationError::WrongMap)
    );
    assert_eq!(
        hostile_membership(
            CurrentRoomObservation { map: 61007, ..here },
            ActorObservation {
                map: 61007,
                ..death
            }
        ),
        Err(ObservationError::WrongMap)
    );
    // This pure membership check is intentionally not a single-use death receipt.
    assert_eq!(
        hostile_membership(here, death),
        hostile_membership(here, death)
    );
}
