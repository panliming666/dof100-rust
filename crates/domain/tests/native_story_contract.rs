use dof100_domain::native_story::{
    LayerTransition, LoadedStoryBase, RoomPhase, SettlementStage, StoryActor, StoryEntry,
    StoryError, StoryRoom, StorySnapshot, VerifiedStoryDeath, VisitPayload, plan_layer_visit,
    plan_settlement_commit, plan_settlement_start, route,
};
use dof100_domain::{AccountId, CharacterId};
use std::num::NonZeroU64;

fn entry() -> StoryEntry {
    StoryEntry {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        stamp: NonZeroU64::new(7).unwrap(),
    }
}

fn snapshot(quest: u16, dungeon: u32, maze: u8, map: u32) -> StorySnapshot {
    StorySnapshot {
        entry: entry(),
        quest,
        dungeon,
        maze,
        map,
        phase: RoomPhase::Loaded,
        settlement: SettlementStage::Fighting,
        current_player: true,
        ordinary_story: true,
    }
}

fn noire_ferra() -> StorySnapshot {
    snapshot(3275, 239, 2, 70171)
}

fn ghost_train() -> StorySnapshot {
    snapshot(3581, 91, 0, 70078)
}

fn enemy(id: u16, monster: u32) -> StoryActor {
    StoryActor {
        placement: id,
        monster,
    }
}

fn death(s: StorySnapshot, actor: StoryActor) -> VerifiedStoryDeath {
    VerifiedStoryDeath {
        entry: s.entry,
        map: s.map,
        actor,
    }
}

fn train_death() -> VerifiedStoryDeath {
    death(ghost_train(), enemy(415, 70136))
}

fn noire_death() -> VerifiedStoryDeath {
    death(noire_ferra(), enemy(437, 70150))
}

fn loaded(s: StorySnapshot, map: u32) -> LoadedStoryBase {
    LoadedStoryBase {
        entry: s.entry,
        room: route(s.quest, s.dungeon, s.maze)
            .unwrap()
            .room(map)
            .unwrap(),
    }
}

#[test]
fn native_noire_ferra_route_has_original_rooms_and_terminal() {
    let r = route(3275, 239, 2).unwrap();
    assert_eq!(r.first, 70162);
    assert_eq!(r.opening_boss, 70168);
    assert_eq!(r.terminal, 70171);
    assert_eq!(
        r.rooms
            .iter()
            .map(|room| (room.map, room.x, room.y, room.is_layer))
            .collect::<Vec<_>>(),
        [
            (70162, 0, 1, false),
            (70163, 1, 1, false),
            (70164, 2, 1, false),
            (70165, 3, 1, false),
            (70166, 3, 0, false),
            (70167, 4, 0, false),
            (70168, 5, 0, false),
            (70171, 5, 0, true),
        ]
    );
    assert_eq!(r.opening_enemy, enemy(436, 70150));
    assert_eq!(r.terminal_enemy, enemy(437, 70150));
}

#[test]
fn native_ghost_train_route_preserves_intro_and_final_layer() {
    let r = route(3581, 91, 0).unwrap();
    assert_eq!((r.first, r.opening_boss, r.terminal), (70072, 70077, 70078));
    assert_eq!(
        r.rooms
            .iter()
            .map(|room| (room.map, room.x, room.y, room.is_layer))
            .collect::<Vec<_>>(),
        [
            (70072, 0, 0, false),
            (70074, 1, 0, false),
            (70075, 2, 0, false),
            (70076, 3, 0, false),
            (70077, 4, 0, false),
            (70073, 0, 0, true),
            (70078, 4, 0, true),
        ]
    );
    assert_eq!(r.opening_enemy, enemy(414, 70136));
    assert_eq!(r.terminal_enemy, enemy(415, 70136));
}

#[test]
fn wrong_route_dungeon_or_maze_cannot_resolve() {
    for (q, d, m) in [
        (3582, 91, 0),
        (3581, 92, 0),
        (3581, 91, 1),
        (3275, 239, 0),
        (3275, 91, 2),
    ] {
        assert_eq!(route(q, d, m), None);
    }
    assert_eq!(
        plan_settlement_start(
            StorySnapshot {
                maze: 1,
                ..ghost_train()
            },
            &[train_death()]
        ),
        Err(StoryError::UnsupportedRoute)
    );
}

#[test]
fn same_cell_entry_always_full_even_if_base_cached() {
    for (s, base, x, y) in [(ghost_train(), 70077, 4, 0), (noire_ferra(), 70168, 5, 0)] {
        let open = StorySnapshot { map: base, ..s };
        let visit = plan_layer_visit(open, x, y, Some(loaded(s, base))).unwrap();
        assert_eq!(visit.target.map, s.map);
        assert_eq!(visit.transition, LayerTransition::EnterLayer);
        assert_eq!(visit.payload, VisitPayload::Full);
    }
}

#[test]
fn loaded_base_return_revisits_without_rebuilding() {
    for (s, base, x, y) in [(ghost_train(), 70077, 4, 0), (noire_ferra(), 70168, 5, 0)] {
        let visit = plan_layer_visit(s, x, y, Some(loaded(s, base))).unwrap();
        assert_eq!(visit.target.map, base);
        assert_eq!(visit.transition, LayerTransition::ReturnToBase);
        assert_eq!(visit.payload, VisitPayload::Revisit);
    }
}

#[test]
fn intro_layer_return_uses_actual_base_cache() {
    let open = StorySnapshot {
        map: 70072,
        ..ghost_train()
    };
    let layer = plan_layer_visit(open, 0, 0, None).unwrap();
    assert_eq!(layer.target.map, 70073);
    assert_eq!(layer.payload, VisitPayload::Full);
    let back = plan_layer_visit(
        StorySnapshot { map: 70073, ..open },
        0,
        0,
        Some(loaded(open, 70072)),
    )
    .unwrap();
    assert_eq!(back.target.map, 70072);
    assert_eq!(back.payload, VisitPayload::Revisit);
    assert_eq!(back.transition, LayerTransition::ReturnToBase);
}

#[test]
fn unconfirmed_base_always_loads_full() {
    for (s, x, y) in [(ghost_train(), 4, 0), (noire_ferra(), 5, 0)] {
        let visit = plan_layer_visit(s, x, y, None).unwrap();
        assert_eq!(visit.transition, LayerTransition::ReturnToBase);
        assert_eq!(visit.payload, VisitPayload::Full);
    }
}

#[test]
fn stale_cache_is_never_reused() {
    let s = ghost_train();
    let old = LoadedStoryBase {
        entry: StoryEntry {
            stamp: NonZeroU64::new(6).unwrap(),
            ..s.entry
        },
        ..loaded(s, 70077)
    };
    assert_eq!(
        plan_layer_visit(s, 4, 0, Some(old)).unwrap().payload,
        VisitPayload::Full
    );
}

#[test]
fn wrong_character_or_account_cache_is_never_reused() {
    let s = ghost_train();
    for owner in [
        StoryEntry {
            character: CharacterId::new(3).unwrap(),
            ..s.entry
        },
        StoryEntry {
            account: AccountId::new(9).unwrap(),
            ..s.entry
        },
    ] {
        let cache = LoadedStoryBase {
            entry: owner,
            ..loaded(s, 70077)
        };
        assert_eq!(
            plan_layer_visit(s, 4, 0, Some(cache)).unwrap().payload,
            VisitPayload::Full
        );
    }
}

#[test]
fn wrong_map_or_cell_cache_is_never_reused() {
    let s = ghost_train();
    let base = loaded(s, 70077);
    for wrong in [
        loaded(s, 70072),
        LoadedStoryBase {
            room: StoryRoom {
                map: 789,
                ..base.room
            },
            ..base
        },
        LoadedStoryBase {
            room: StoryRoom { x: 2, ..base.room },
            ..base
        },
        LoadedStoryBase {
            room: StoryRoom {
                is_layer: true,
                ..base.room
            },
            ..base
        },
    ] {
        assert_eq!(
            plan_layer_visit(s, 4, 0, Some(wrong)).unwrap().payload,
            VisitPayload::Full
        );
    }
}

#[test]
fn wrong_cell_and_cell_without_layer_do_not_move() {
    let s = ghost_train();
    assert_eq!(plan_layer_visit(s, 3, 0, None), Err(StoryError::WrongCell));
    assert_eq!(
        plan_layer_visit(StorySnapshot { map: 70074, ..s }, 1, 0, None),
        Err(StoryError::NoLayer)
    );
    assert_eq!(
        plan_layer_visit(StorySnapshot { map: 12345, ..s }, 4, 0, None),
        Err(StoryError::WrongRoom)
    );
}

#[test]
fn loading_or_nonplayer_or_special_session_cannot_move() {
    let s = ghost_train();
    for (state, error) in [
        (
            StorySnapshot {
                phase: RoomPhase::Loading,
                ..s
            },
            StoryError::RoomNotLoaded,
        ),
        (
            StorySnapshot {
                phase: RoomPhase::Other,
                ..s
            },
            StoryError::RoomNotLoaded,
        ),
        (
            StorySnapshot {
                current_player: false,
                ..s
            },
            StoryError::NotCurrentPlayer,
        ),
        (
            StorySnapshot {
                ordinary_story: false,
                ..s
            },
            StoryError::NotOrdinaryStory,
        ),
    ] {
        assert_eq!(plan_layer_visit(state, 4, 0, None), Err(error));
    }
}

#[test]
fn both_opening_boss_kills_must_not_settle() {
    for (s, base, actor) in [
        (ghost_train(), 70077, enemy(414, 70136)),
        (noire_ferra(), 70168, enemy(436, 70150)),
    ] {
        let open = StorySnapshot { map: base, ..s };
        let proof = death(open, actor);
        assert_eq!(
            plan_settlement_start(open, &[proof]),
            Err(StoryError::WrongRoom)
        );
        let started = StorySnapshot {
            settlement: SettlementStage::Started,
            ..open
        };
        assert_eq!(
            plan_settlement_commit(started, &[proof], None),
            Err(StoryError::WrongRoom)
        );
    }
}

#[test]
fn exact_final_actor_qualifies_for_start() {
    let s = ghost_train();
    assert_eq!(plan_settlement_start(s, &[train_death()]), Ok(s.entry));
    let s = noire_ferra();
    assert_eq!(plan_settlement_start(s, &[noire_death()]), Ok(s.entry));
}

#[test]
fn arrival_without_death_does_not_settle() {
    for s in [ghost_train(), noire_ferra()] {
        assert_eq!(
            plan_settlement_start(s, &[]),
            Err(StoryError::MissingTerminalDeath)
        );
        let started = StorySnapshot {
            settlement: SettlementStage::Started,
            ..s
        };
        assert_eq!(
            plan_settlement_commit(started, &[], None),
            Err(StoryError::MissingTerminalDeath)
        );
    }
}

#[test]
fn nonenemy_and_prior_room_actor_do_not_satisfy_ending() {
    let s = ghost_train();
    let bad = [
        death(s, enemy(416, 65478)),
        death(s, enemy(414, 70136)),
        VerifiedStoryDeath {
            map: 70077,
            ..train_death()
        },
        death(s, enemy(415, 70137)),
    ];
    for bad_death in bad {
        assert_eq!(
            plan_settlement_start(s, &[bad_death]),
            Err(StoryError::MissingTerminalDeath)
        );
    }
    assert_eq!(
        plan_settlement_start(s, &bad),
        Err(StoryError::MissingTerminalDeath)
    );
    assert_eq!(
        plan_settlement_start(s, &[bad[0], train_death()]),
        Ok(s.entry)
    );
}

#[test]
fn death_evidence_is_bound_to_current_entry_and_owner() {
    let s = ghost_train();
    for identity in [
        StoryEntry {
            stamp: NonZeroU64::new(8).unwrap(),
            ..s.entry
        },
        StoryEntry {
            account: AccountId::new(5).unwrap(),
            ..s.entry
        },
        StoryEntry {
            character: CharacterId::new(6).unwrap(),
            ..s.entry
        },
    ] {
        let stale = VerifiedStoryDeath {
            entry: identity,
            ..train_death()
        };
        assert_eq!(
            plan_settlement_start(s, &[stale]),
            Err(StoryError::MissingTerminalDeath)
        );
    }
}

#[test]
fn nonordinary_or_unloaded_session_cannot_settle() {
    let s = ghost_train();
    for (state, error) in [
        (
            StorySnapshot {
                phase: RoomPhase::Loading,
                ..s
            },
            StoryError::RoomNotLoaded,
        ),
        (
            StorySnapshot {
                phase: RoomPhase::Other,
                ..s
            },
            StoryError::RoomNotLoaded,
        ),
        (
            StorySnapshot {
                current_player: false,
                ..s
            },
            StoryError::NotCurrentPlayer,
        ),
        (
            StorySnapshot {
                ordinary_story: false,
                ..s
            },
            StoryError::NotOrdinaryStory,
        ),
    ] {
        assert_eq!(plan_settlement_start(state, &[train_death()]), Err(error));
        let started = StorySnapshot {
            settlement: SettlementStage::Started,
            ..state
        };
        assert_eq!(
            plan_settlement_commit(started, &[train_death()], None),
            Err(error)
        );
    }
}

#[test]
fn repeated_start_and_premature_commit_are_rejected() {
    let s = ghost_train();
    assert_eq!(
        plan_settlement_commit(s, &[train_death()], None),
        Err(StoryError::WrongSettlementStage)
    );
    for stage in [SettlementStage::Started, SettlementStage::Published] {
        assert_eq!(
            plan_settlement_start(
                StorySnapshot {
                    settlement: stage,
                    ..s
                },
                &[train_death()]
            ),
            Err(StoryError::WrongSettlementStage)
        );
    }
}

#[test]
fn started_terminal_can_propose_one_actual_commit_key() {
    for (s, proof) in [
        (ghost_train(), train_death()),
        (noire_ferra(), noire_death()),
    ] {
        let started = StorySnapshot {
            settlement: SettlementStage::Started,
            ..s
        };
        assert_eq!(plan_settlement_commit(started, &[proof], None), Ok(s.entry));
        assert_eq!(
            plan_settlement_commit(started, &[proof], Some(s.entry)),
            Err(StoryError::EntryAlreadySettled)
        );
        let published = StorySnapshot {
            settlement: SettlementStage::Published,
            ..s
        };
        assert_eq!(
            plan_settlement_commit(published, &[proof], Some(s.entry)),
            Err(StoryError::WrongSettlementStage)
        );
    }
}

#[test]
fn new_entry_may_commit_but_requires_fresh_death_proof() {
    let old = ghost_train();
    let next = StorySnapshot {
        entry: StoryEntry {
            stamp: NonZeroU64::new(8).unwrap(),
            ..old.entry
        },
        settlement: SettlementStage::Started,
        ..old
    };
    assert_eq!(
        plan_settlement_commit(next, &[train_death()], Some(old.entry)),
        Err(StoryError::MissingTerminalDeath)
    );
    assert_eq!(
        plan_settlement_commit(next, &[death(next, enemy(415, 70136))], Some(old.entry)),
        Ok(next.entry)
    );
}

#[test]
fn returning_to_opening_layer_does_not_commit_after_real_final_death() {
    let s = StorySnapshot {
        map: 70077,
        settlement: SettlementStage::Started,
        ..ghost_train()
    };
    assert_eq!(
        plan_settlement_commit(s, &[train_death()], None),
        Err(StoryError::WrongRoom)
    );
}
