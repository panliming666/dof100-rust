use dof100_domain::{
    AccountId, CharacterId,
    black_crow_reset::{
        BLACK_CROW_LIMIT_TICKS, BLACK_CROW_SOLO_DUNGEON, BLACK_CROW_WEEKLY_DUNGEON,
        BlackCrowBattleMember, BlackCrowEntryObservation, BlackCrowEvidenceCompleteness,
        BlackCrowLoadedRoom, BlackCrowMode, BlackCrowPhase, BlackCrowResetError as E,
        BlackCrowResetObservation, BlackCrowResetRun, BlackCrowRole, BlackCrowRoomClear,
        BlackCrowRoute, BlackCrowRunKey,
    },
};
use std::{collections::BTreeSet, num::NonZeroU64};

const START: i64 = 639337000000000000;
fn role(n: u64) -> BlackCrowRole {
    BlackCrowRole {
        owner: AccountId::new(n).unwrap(),
        character: CharacterId::new(n + 100).unwrap(),
    }
}
fn key() -> BlackCrowRunKey {
    BlackCrowRunKey {
        run: NonZeroU64::new(17).unwrap(),
        party: 9,
    }
}
fn route(solo: bool, maze: u8) -> BlackCrowRoute {
    BlackCrowRoute::new(
        if solo {
            BLACK_CROW_SOLO_DUNGEON
        } else {
            BLACK_CROW_WEEKLY_DUNGEON
        },
        if solo { 6 } else { 0 },
        maze,
    )
    .unwrap()
}
fn entry(solo: bool, maze: u8, revision: u64) -> BlackCrowEntryObservation {
    BlackCrowEntryObservation {
        completeness: BlackCrowEvidenceCompleteness::CompleteTrustedSyntheticRoster,
        key: key(),
        route: route(solo, maze),
        started_at_ticks: START,
        members: if solo {
            vec![role(1)]
        } else {
            vec![role(1), role(2)]
        },
        revision,
    }
}
fn member(route: BlackCrowRoute, who: BlackCrowRole) -> BlackCrowBattleMember {
    let map = route.reset_map();
    BlackCrowBattleMember {
        role: who,
        key: key(),
        entry_dungeon: route.dungeon(),
        mode: route.native_mode(),
        special_kind: 11,
        phase: BlackCrowPhase::Dungeon,
        current_selected_owner: true,
        paid_open: true,
        entered_at_ticks: START,
        settlement_started: false,
        settlement_published: false,
        map,
        loaded_room: BlackCrowLoadedRoom::TrustedLoaded { map },
        clear: BlackCrowRoomClear::UnknownOrNotCleared,
        dead: false,
    }
}
fn observation(solo: bool, maze: u8, revision: u64) -> BlackCrowResetObservation {
    let r = route(solo, maze);
    BlackCrowResetObservation {
        completeness: BlackCrowEvidenceCompleteness::CompleteTrustedSyntheticRoster,
        key: key(),
        expected_revision: revision,
        now_ticks: START + 1,
        members: if solo {
            vec![member(r, role(1))]
        } else {
            vec![member(r, role(1)), member(r, role(2))]
        },
    }
}

#[test]
fn all_six_original_mazes_have_exact_directed_path_and_fosha_maps() {
    // Actual C# regression4c5535f6 used this exact directed path from the real first room.
    let first = [
        [100001852, 100002077, 100002112],
        [100003912, 100003947, 100003982],
    ];
    let reset = [
        [100001864, 100002089, 100002124],
        [100003924, 100003959, 100003994],
    ];
    let boss = [
        [100001870, 100002095, 100002130],
        [100003930, 100003965, 100004000],
    ];
    let mut all = BTreeSet::new();
    for (mode, solo) in [false, true].into_iter().enumerate() {
        for maze in 0..3u8 {
            let route = route(solo, maze);
            let i = usize::from(maze);
            assert_eq!(route.first_map(), first[mode][i]);
            assert_eq!(route.room_at(0, 1), Some(first[mode][i]));
            assert_eq!(route.reset_map(), reset[mode][i]);
            assert_eq!(route.room_at(10, 1), Some(reset[mode][i]));
            assert_eq!(route.boss_map(), boss[mode][i]);
            assert_eq!(route.room_at(14, 1), Some(boss[mode][i]));
            assert_eq!(route.maps().len(), 30);
            for id in route.maps() {
                assert!(all.insert(*id));
            }
            let mut from = route.first_map();
            for (x, y) in [
                (1, 2),
                (3, 2),
                (3, 1),
                (6, 2),
                (8, 2),
                (8, 1),
                (9, 1),
                (10, 1),
            ] {
                assert!(route.can_move(from, x, y));
                from = route.room_at(x, y).unwrap();
            }
            assert_eq!(from, route.reset_map());
            assert!(!route.can_move(from, 9, 1)); // directed warp, not a symmetric grid.
            assert!(route.can_move(from, 10, 0));
            assert!(!route.can_move(from, 11, 0));
            assert!(!route.can_move(route.first_map(), 10, 1));
            assert!(!route.can_move(route.boss_map(), 13, 1));
            assert_eq!(route.room_at(255, 255), None);
            assert!(!route.can_move(0, 1, 2));
        }
    }
    assert_eq!(all.len(), 180);
}
#[test]
fn mode_and_roster_bounds_are_closed() {
    assert_eq!(route(false, 0).mode(), BlackCrowMode::WeeklyParty);
    assert_eq!(route(true, 0).mode(), BlackCrowMode::Solo);
    for (dungeon, mode) in [
        (100000521, 6),
        (100002663, 0),
        (100000526, 2),
        (100000527, 5),
        (100000522, 0),
        (0, 0),
        (100002663, 2),
    ] {
        assert_eq!(
            BlackCrowRoute::new(dungeon, mode, 0),
            Err(E::UnsupportedMode)
        );
    }
    assert_eq!(
        BlackCrowRoute::new(BLACK_CROW_WEEKLY_DUNGEON, 0, 3),
        Err(E::InvalidMaze)
    );
    assert_eq!(
        BlackCrowRoute::new(BLACK_CROW_SOLO_DUNGEON, 6, 255),
        Err(E::InvalidMaze)
    );
    for members in [
        vec![],
        vec![role(1), role(1)],
        vec![role(1), role(2), role(3), role(4), role(5)],
    ] {
        let mut input = entry(false, 0, 0);
        input.members = members;
        assert_eq!(BlackCrowResetRun::new_trusted(input), Err(E::InvalidRoster));
    }
    let mut input = entry(true, 0, 0);
    input.members.push(role(2));
    assert_eq!(BlackCrowResetRun::new_trusted(input), Err(E::InvalidRoster));
    let mut input = entry(false, 0, 0);
    input.key.party = 0;
    assert_eq!(BlackCrowResetRun::new_trusted(input), Err(E::InvalidRoster));
    let mut input = entry(false, 0, 0);
    input.members = vec![role(1)];
    input.key.party = 0;
    assert!(BlackCrowResetRun::new_trusted(input).is_ok());
    let mut input = entry(false, 0, 0);
    input.members = vec![role(1), role(2), role(3), role(4)];
    assert!(BlackCrowResetRun::new_trusted(input).is_ok());
    let mut input = entry(false, 0, 0);
    input.completeness = BlackCrowEvidenceCompleteness::Unknown;
    assert_eq!(
        BlackCrowResetRun::new_trusted(input),
        Err(E::IncompleteAuthority)
    );
}
#[test]
fn actual_solo_preclear_and_party_postclear_per_character_once() {
    for maze in 0..3 {
        let mut solo = BlackCrowResetRun::new_trusted(entry(true, maze, 9)).unwrap();
        let mut obs = observation(true, maze, 9);
        let result = solo.record_reset(role(1), &obs).unwrap();
        assert_eq!(result.map, solo.route().reset_map());
        assert_eq!(result.role, role(1));
        assert_eq!((result.previous_revision, result.next_revision), (9, 10));
        assert_eq!(solo.used_by(role(1)), Ok(true));
        let unchanged = solo.clone();
        assert_eq!(solo.record_reset(role(1), &obs), Err(E::StaleVersion));
        obs.expected_revision = 10;
        assert_eq!(solo.record_reset(role(1), &obs), Err(E::AlreadyUsed));
        obs.members[0].clear = BlackCrowRoomClear::TrustedCleared;
        assert_eq!(solo.record_reset(role(1), &obs), Err(E::AlreadyUsed));
        assert_eq!(solo, unchanged);

        let mut party = BlackCrowResetRun::new_trusted(entry(false, maze, 9)).unwrap();
        let mut obs = observation(false, maze, 9);
        let empty = party.clone();
        assert_eq!(party.record_reset(role(1), &obs), Err(E::NotCleared));
        assert_eq!(party, empty);
        // The source only rejects the requesting player's dead flag; a dead peer is not an extra rule.
        obs.members[1].dead = true;
        obs.members[0].clear = BlackCrowRoomClear::TrustedCleared;
        assert!(party.record_reset(role(1), &obs).is_ok());
        obs.expected_revision = 10;
        let once = party.clone();
        assert_eq!(party.record_reset(role(1), &obs), Err(E::AlreadyUsed));
        assert_eq!(party.record_reset(role(2), &obs), Err(E::Dead));
        assert_eq!(party, once);
        obs.members[1].dead = false;
        obs.members[1].clear = BlackCrowRoomClear::TrustedCleared;
        assert!(party.record_reset(role(2), &obs).is_ok());
        assert_eq!(party.used_by(role(1)), Ok(true));
        assert_eq!(party.used_by(role(2)), Ok(true));
        assert_eq!(party.used_by(role(3)), Err(E::WrongOwner));
    }
}
#[test]
fn rejected_observation_never_consumes_reset() {
    let mut run = BlackCrowResetRun::new_trusted(entry(true, 0, 5)).unwrap();
    let before = run.clone();
    let base = observation(true, 0, 5);
    let mut cases = Vec::new();
    let mut bad = base.clone();
    bad.members[0].loaded_room = BlackCrowLoadedRoom::Unknown;
    cases.push((bad, E::NotLoaded));
    let mut bad = base.clone();
    bad.members[0].loaded_room = BlackCrowLoadedRoom::TrustedLoaded {
        map: run.route().first_map(),
    };
    cases.push((bad, E::NotLoaded));
    let mut bad = base.clone();
    bad.members[0].map = run.route().first_map();
    cases.push((bad, E::WrongRoom));
    let mut bad = base.clone();
    bad.members[0].map = route(true, 1).reset_map();
    cases.push((bad, E::WrongRoom));
    let mut bad = base.clone();
    bad.members[0].dead = true;
    cases.push((bad, E::Dead));
    let mut bad = base.clone();
    bad.members[0].paid_open = false;
    cases.push((bad, E::NotPaid));
    let mut bad = base.clone();
    bad.members[0].phase = BlackCrowPhase::Other;
    cases.push((bad, E::NotActive));
    let mut bad = base.clone();
    bad.members[0].current_selected_owner = false;
    cases.push((bad, E::NotActive));
    let mut bad = base.clone();
    bad.members[0].settlement_started = true;
    cases.push((bad, E::NotActive));
    let mut bad = base.clone();
    bad.members[0].settlement_published = true;
    cases.push((bad, E::NotActive));
    let mut bad = base.clone();
    bad.members[0].special_kind = 10;
    cases.push((bad, E::NotActive));
    let mut bad = base.clone();
    bad.members[0].entered_at_ticks = START - 1;
    cases.push((bad, E::NotActive));
    let mut bad = base.clone();
    bad.members[0].entered_at_ticks = START + 2;
    cases.push((bad, E::NotActive));
    let mut bad = base.clone();
    bad.members[0].key.party = 10;
    cases.push((bad, E::WrongRun));
    let mut bad = base.clone();
    bad.members[0].key.run = NonZeroU64::new(18).unwrap();
    cases.push((bad, E::WrongRun));
    let mut bad = base.clone();
    bad.members[0].mode = 0;
    cases.push((bad, E::WrongRun));
    let mut bad = base.clone();
    bad.members[0].entry_dungeon = BLACK_CROW_WEEKLY_DUNGEON;
    cases.push((bad, E::WrongRun));
    let mut bad = base.clone();
    bad.members[0].role = role(2);
    cases.push((bad, E::MemberMismatch));
    let mut bad = base.clone();
    bad.members.clear();
    cases.push((bad, E::MemberMismatch));
    let mut bad = base.clone();
    bad.key.party = 0;
    cases.push((bad, E::WrongRun));
    let mut bad = base.clone();
    bad.expected_revision = 4;
    cases.push((bad, E::StaleVersion));
    let mut bad = base.clone();
    bad.completeness = BlackCrowEvidenceCompleteness::Unknown;
    cases.push((bad, E::IncompleteAuthority));
    for (obs, expected) in cases {
        assert_eq!(run.record_reset(role(1), &obs), Err(expected));
        assert_eq!(run, before);
    }
    assert_eq!(run.record_reset(role(2), &base), Err(E::WrongOwner));
    assert_eq!(run, before);
    assert!(run.record_reset(role(1), &base).is_ok());
}
#[test]
fn party_membership_complete_and_same_active_room_required() {
    let mut run = BlackCrowResetRun::new_trusted(entry(false, 0, 5)).unwrap();
    let mut base = observation(false, 0, 5);
    base.members[0].clear = BlackCrowRoomClear::TrustedCleared;
    let before = run.clone();
    let mut bad = base.clone();
    bad.members[1] = bad.members[0];
    assert_eq!(run.record_reset(role(1), &bad), Err(E::MemberMismatch));
    let mut bad = base.clone();
    bad.members[1].paid_open = false;
    assert_eq!(run.record_reset(role(1), &bad), Err(E::NotPaid));
    let mut bad = base.clone();
    bad.members[1].map = run.route().first_map();
    assert_eq!(run.record_reset(role(1), &bad), Err(E::WrongRoom));
    let mut bad = base.clone();
    bad.members[1].settlement_started = true;
    assert_eq!(run.record_reset(role(1), &bad), Err(E::NotActive));
    assert_eq!(run, before);
    // A peer's C37 marker is not an additional source guard for the requester's reset.
    base.members[1].loaded_room = BlackCrowLoadedRoom::Unknown;
    assert!(run.record_reset(role(1), &base).is_ok());
}
#[test]
fn time_and_version_boundary_never_consume_on_failure() {
    let mut run = BlackCrowResetRun::new_trusted(entry(true, 0, 5)).unwrap();
    let before = run.clone();
    let mut obs = observation(true, 0, 5);
    obs.now_ticks = START - 1;
    assert_eq!(run.record_reset(role(1), &obs), Err(E::InvalidClock));
    obs.now_ticks = START + BLACK_CROW_LIMIT_TICKS;
    assert_eq!(run.record_reset(role(1), &obs), Err(E::Expired));
    obs.now_ticks += 1;
    assert_eq!(run.record_reset(role(1), &obs), Err(E::Expired));
    assert_eq!(run, before);
    obs.now_ticks = START + BLACK_CROW_LIMIT_TICKS - 1;
    assert!(run.record_reset(role(1), &obs).is_ok());
    let mut overflow = BlackCrowResetRun::new_trusted(entry(true, 0, u64::MAX)).unwrap();
    let before = overflow.clone();
    assert_eq!(
        overflow.record_reset(role(1), &observation(true, 0, u64::MAX)),
        Err(E::RevisionOverflow)
    );
    assert_eq!(overflow, before);
    let mut invalid = entry(true, 0, 0);
    invalid.started_at_ticks = i64::MAX;
    assert_eq!(
        BlackCrowResetRun::new_trusted(invalid),
        Err(E::InvalidClock)
    );
}
