use dof100_domain::native_story_full_clear::{
    FullClearEntry, FullClearError, FullClearEvidence, FullClearSnapshot, FullClearStage,
    missing_rooms, plan_move_to_cell, plan_ready, plan_settlement_commit, plan_settlement_start,
    route, routes,
};
use dof100_domain::{AccountId, CharacterId};
use std::num::NonZeroU64;

fn entry() -> FullClearEntry {
    FullClearEntry {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(2).unwrap(),
        stamp: NonZeroU64::new(3).unwrap(),
    }
}

fn state(quest: u16, dungeon: u32, maze: u8, map: u32) -> FullClearSnapshot {
    FullClearSnapshot {
        entry: entry(),
        quest,
        dungeon,
        maze,
        map,
        current_player: true,
        ordinary_story: true,
        loaded: true,
        accepted: true,
        ready: false,
        stage: FullClearStage::Fighting,
    }
}

fn evidence(s: FullClearSnapshot, map: u32) -> FullClearEvidence {
    FullClearEvidence {
        entry: s.entry,
        map,
    }
}

fn complete(s: FullClearSnapshot) -> Vec<FullClearEvidence> {
    route(s.quest, s.dungeon, s.maze)
        .unwrap()
        .rooms
        .iter()
        .map(|r| evidence(s, r.map))
        .collect()
}

fn path_contract(quest: u16, dungeon: u32, maze: u8, expected: &[(u32, u8, u8)]) {
    let r = route(quest, dungeon, maze).unwrap();
    assert_eq!(
        r.rooms
            .iter()
            .map(|r| (r.map, r.x, r.y))
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(r.first, expected[0].0);
    assert_eq!(r.target, expected.last().unwrap().0);
    let mut s = state(quest, dungeon, maze, r.first);
    let mut proof = Vec::new();
    assert_eq!(missing_rooms(s, &proof), Ok(r.rooms.len()));
    for (i, room) in r.rooms.iter().enumerate() {
        assert_eq!(s.map, room.map);
        let next = r.rooms.get(i + 1);
        if let Some(next) = next {
            assert_eq!(
                plan_move_to_cell(s, next.x, next.y, &proof),
                Err(FullClearError::CurrentRoomUncleared)
            );
        }
        proof.push(evidence(s, room.map));
        assert_eq!(missing_rooms(s, &proof), Ok(r.rooms.len() - i - 1));
        if let Some(previous) = i.checked_sub(1).map(|i| r.rooms[i]) {
            assert_eq!(
                plan_move_to_cell(s, previous.x, previous.y, &proof),
                Ok(previous)
            );
        }
        if let Some(later) = r.rooms.get(i + 2) {
            assert_eq!(
                plan_move_to_cell(s, later.x, later.y, &proof),
                Err(FullClearError::NotAdjacent)
            );
        }
        if let Some(next) = next {
            assert_eq!(plan_move_to_cell(s, next.x, next.y, &proof), Ok(*next));
            s.map = next.map;
        }
    }
    // Even if the final room is cleared, each required original room matters.
    for i in 0..proof.len() {
        let mut partial = proof.clone();
        partial.remove(i);
        assert_eq!(missing_rooms(s, &partial), Ok(1));
        assert_eq!(plan_ready(s, &partial), Err(FullClearError::MissingClear));
    }
    assert_eq!(plan_ready(s, &proof), Ok(quest));
    assert_eq!(
        plan_settlement_start(s, &proof),
        Err(FullClearError::ReadyNotSaved)
    );
    let ready = FullClearSnapshot { ready: true, ..s };
    assert_eq!(plan_settlement_start(ready, &proof), Ok(s.entry));
    assert_eq!(
        plan_settlement_commit(ready, &proof, None),
        Err(FullClearError::WrongStage)
    );
    let started = FullClearSnapshot {
        stage: FullClearStage::Started,
        ..ready
    };
    assert_eq!(plan_settlement_commit(started, &proof, None), Ok(s.entry));
    assert_eq!(
        plan_settlement_commit(started, &proof, Some(s.entry)),
        Err(FullClearError::EntryAlreadySettled)
    );
}

#[test]
fn native_path_3536() {
    path_contract(
        3536,
        89,
        1,
        &[
            (92314, 5, 1),
            (92313, 4, 1),
            (92317, 4, 2),
            (92316, 3, 2),
            (92315, 2, 2),
            (92312, 2, 1),
            (92311, 2, 0),
            (92310, 1, 0),
            (92318, 0, 0),
        ],
    );
}

#[test]
fn native_path_3543() {
    path_contract(
        3543,
        83,
        4,
        &[
            (92370, 0, 0),
            (92371, 1, 0),
            (92372, 2, 0),
            (92373, 2, 1),
            (92374, 2, 2),
            (92375, 3, 2),
            (92377, 4, 2),
            (92376, 4, 1),
            (92378, 5, 1),
            (92379, 5, 2),
            (92380, 5, 3),
        ],
    );
}

#[test]
fn native_path_3551() {
    path_contract(
        3551,
        85,
        3,
        &[
            (92444, 0, 1),
            (92445, 1, 1),
            (92449, 1, 0),
            (92446, 2, 0),
            (92447, 3, 0),
            (92448, 4, 0),
            (92450, 5, 0),
            (92451, 5, 1),
            (92452, 6, 1),
        ],
    );
}

#[test]
fn native_path_3552() {
    path_contract(
        3552,
        85,
        4,
        &[
            (92453, 0, 1),
            (92454, 0, 2),
            (92458, 1, 2),
            (92455, 1, 1),
            (92457, 1, 0),
            (92456, 2, 0),
            (92459, 3, 0),
            (92460, 3, 1),
            (92461, 3, 2),
        ],
    );
}

#[test]
fn native_path_3553() {
    path_contract(
        3553,
        85,
        5,
        &[
            (92463, 0, 0),
            (92462, 1, 0),
            (92465, 1, 1),
            (92469, 1, 2),
            (92464, 2, 2),
            (92466, 3, 2),
            (92468, 4, 2),
            (92471, 5, 2),
            (92470, 5, 1),
            (92472, 6, 1),
        ],
    );
}

#[test]
fn native_path_3639() {
    path_contract(
        3639,
        72,
        1,
        &[
            (91831, 0, 1),
            (91832, 1, 1),
            (91833, 2, 1),
            (91834, 3, 1),
            (91835, 4, 1),
            (91839, 5, 1),
            (91838, 5, 0),
            (91836, 4, 0),
            (91837, 3, 0),
        ],
    );
}

#[test]
fn native_path_3666() {
    path_contract(
        3666,
        76,
        2,
        &[
            (313051, 0, 0),
            (313058, 1, 0),
            (313057, 1, 1),
            (313056, 2, 1),
            (313055, 2, 2),
            (313053, 2, 3),
            (313052, 1, 3),
            (313054, 1, 4),
            (313059, 0, 4),
        ],
    );
}

#[test]
fn native_path_3751() {
    path_contract(
        3751,
        104,
        2,
        &[
            (76620, 1, 0),
            (76621, 1, 1),
            (76622, 0, 1),
            (76623, 0, 2),
            (76624, 0, 3),
            (76625, 1, 3),
            (76626, 2, 3),
            (76627, 3, 3),
            (76628, 3, 2),
        ],
    );
}

#[test]
fn native_path_3876() {
    path_contract(
        3876,
        195,
        2,
        &[
            (70540, 3, 3),
            (70541, 2, 3),
            (70542, 1, 3),
            (70543, 0, 3),
            (70544, 0, 2),
            (70545, 1, 2),
            (70546, 2, 2),
            (70547, 2, 1),
            (70548, 2, 0),
        ],
    );
}

#[test]
fn exact_nine_routes_and_eighty_four_rooms() {
    assert_eq!(
        routes().iter().map(|r| r.quest).collect::<Vec<_>>(),
        [3536, 3543, 3551, 3552, 3553, 3639, 3666, 3751, 3876]
    );
    assert_eq!(routes().iter().map(|r| r.rooms.len()).sum::<usize>(), 84);
    assert_eq!(route(3553, 85, 4), None);
    assert_eq!(route(3553, 83, 5), None);
    assert_eq!(route(3581, 91, 0), None);
}

#[test]
fn pursuit_does_not_use_alternative_base_92467() {
    let r = route(3553, 85, 5).unwrap();
    assert!(!r.rooms.iter().any(|r| r.map == 92467));
    let s = state(3553, 85, 5, 92471);
    assert_eq!(
        plan_move_to_cell(s, 5, 1, &[evidence(s, 92471)])
            .unwrap()
            .map,
        92470
    );
    let wrong = FullClearSnapshot { map: 92467, ..s };
    assert_eq!(missing_rooms(wrong, &[]), Err(FullClearError::UnknownRoom));
}

#[test]
fn only_current_entry_proof_is_valid_and_duplicates_do_not_replace_missing() {
    let s = state(3536, 89, 1, 92318);
    let mut proof = complete(s);
    let first = proof.remove(0);
    proof.extend([proof[0], proof[0]]);
    for identity in [
        FullClearEntry {
            stamp: NonZeroU64::new(4).unwrap(),
            ..s.entry
        },
        FullClearEntry {
            account: AccountId::new(7).unwrap(),
            ..s.entry
        },
        FullClearEntry {
            character: CharacterId::new(8).unwrap(),
            ..s.entry
        },
    ] {
        proof.push(FullClearEvidence {
            entry: identity,
            ..first
        });
    }
    proof.push(evidence(s, 9999));
    assert_eq!(missing_rooms(s, &proof), Ok(1));
    assert_eq!(plan_ready(s, &proof), Err(FullClearError::MissingClear));
}

#[test]
fn all_rooms_but_wrong_position_cannot_ready_or_settle() {
    let s = state(3536, 89, 1, 92314);
    let proof = complete(s);
    assert_eq!(plan_ready(s, &proof), Err(FullClearError::NotTerminal));
    let ready = FullClearSnapshot { ready: true, ..s };
    assert_eq!(
        plan_settlement_start(ready, &proof),
        Err(FullClearError::NotTerminal)
    );
    let started = FullClearSnapshot {
        stage: FullClearStage::Started,
        ..ready
    };
    assert_eq!(
        plan_settlement_commit(started, &proof, None),
        Err(FullClearError::NotTerminal)
    );
}

#[test]
fn abandoned_or_already_ready_objective_does_not_get_new_ready_flag() {
    let s = state(3543, 83, 4, 92380);
    let proof = complete(s);
    assert_eq!(
        plan_ready(
            FullClearSnapshot {
                accepted: false,
                ..s
            },
            &proof
        ),
        Err(FullClearError::QuestNotAccepted)
    );
    assert_eq!(
        plan_ready(FullClearSnapshot { ready: true, ..s }, &proof),
        Err(FullClearError::AlreadyReady)
    );
}

#[test]
fn loaded_current_ordinary_player_is_required() {
    let s = state(3536, 89, 1, 92318);
    let proof = complete(s);
    for (invalid, error) in [
        (
            FullClearSnapshot {
                current_player: false,
                ..s
            },
            FullClearError::NotCurrentPlayer,
        ),
        (
            FullClearSnapshot {
                ordinary_story: false,
                ..s
            },
            FullClearError::NotOrdinaryStory,
        ),
        (
            FullClearSnapshot { loaded: false, ..s },
            FullClearError::RoomNotLoaded,
        ),
        (
            FullClearSnapshot { maze: 3, ..s },
            FullClearError::UnknownRoute,
        ),
    ] {
        assert_eq!(plan_ready(invalid, &proof), Err(error));
        assert_eq!(plan_move_to_cell(invalid, 1, 0, &proof), Err(error));
    }
}

#[test]
fn published_or_started_state_cannot_move_or_start_again() {
    let s = FullClearSnapshot {
        ready: true,
        ..state(3536, 89, 1, 92318)
    };
    let proof = complete(s);
    for stage in [FullClearStage::Started, FullClearStage::Published] {
        let invalid = FullClearSnapshot { stage, ..s };
        assert_eq!(
            plan_move_to_cell(invalid, 1, 0, &proof),
            Err(FullClearError::WrongStage)
        );
        assert_eq!(
            plan_settlement_start(invalid, &proof),
            Err(FullClearError::WrongStage)
        );
    }
    assert_eq!(
        plan_settlement_commit(
            FullClearSnapshot {
                stage: FullClearStage::Published,
                ..s
            },
            &proof,
            Some(s.entry)
        ),
        Err(FullClearError::WrongStage)
    );
}

#[test]
fn new_entry_requires_fresh_clear_evidence_before_ready_and_commit() {
    let old = state(3536, 89, 1, 92318);
    let mut fresh = FullClearSnapshot {
        entry: FullClearEntry {
            stamp: NonZeroU64::new(99).unwrap(),
            ..old.entry
        },
        ..old
    };
    assert_eq!(
        plan_ready(fresh, &complete(old)),
        Err(FullClearError::MissingClear)
    );
    let proof = complete(fresh);
    assert_eq!(plan_ready(fresh, &proof), Ok(fresh.quest));
    fresh.ready = true;
    fresh.stage = FullClearStage::Started;
    assert_eq!(
        plan_settlement_commit(fresh, &proof, Some(old.entry)),
        Ok(fresh.entry)
    );
}

#[test]
fn unknown_cell_and_same_cell_are_not_movement() {
    let s = state(3536, 89, 1, 92314);
    let proof = [evidence(s, s.map)];
    assert_eq!(
        plan_move_to_cell(s, 99, 99, &proof),
        Err(FullClearError::NoSuchCell)
    );
    assert_eq!(
        plan_move_to_cell(s, 5, 1, &proof),
        Err(FullClearError::NotAdjacent)
    );
}
