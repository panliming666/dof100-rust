use dof100_domain::native_practice_room::{
    Difficulty, Disposition, LobbyContext, Notice, PracticeMode, PracticeState, RoomView,
    SOURCE_BLOB, SOURCE_COMMIT,
};

fn lobby() -> LobbyContext {
    LobbyContext {
        current_player: true,
        town_phase: true,
        channel_type: 13,
        town: 10,
        area: 0,
        level: 50,
        in_party: false,
        in_formal_room: false,
    }
}

fn request(kind: u8, difficulty: u8, name: &[u8]) -> Vec<u8> {
    let mut body = vec![0];
    body.extend((name.len() as i32).to_le_bytes());
    body.extend(name);
    body.extend([0, 0, 0, kind, difficulty]);
    body
}

fn apply(
    state: &mut PracticeState,
    context: LobbyContext,
    command: u16,
    body: &[u8],
) -> (Disposition, Vec<Notice>) {
    let mut notices = Vec::new();
    let result = state
        .apply(context, command, body, |notice| {
            notices.push(notice);
            Ok::<(), ()>(())
        })
        .unwrap();
    (result, notices)
}

fn room(mode: PracticeMode) -> RoomView {
    RoomView { room: 50000, mode }
}

fn reject(command: u16) -> (Disposition, Vec<Notice>) {
    (
        Disposition::Rejected,
        vec![Notice::Rejected {
            command,
            reason: 19,
        }],
    )
}

fn start(state: &mut PracticeState) -> RoomView {
    let room = room(PracticeMode::Standard);
    assert_eq!(
        apply(state, lobby(), 50, &request(1, 0, b"local")),
        (
            Disposition::Created { repeated: false },
            vec![Notice::CreateAccepted, Notice::LocalRoomList(room)]
        )
    );
    assert_eq!(state.room(), Some(room));
    room
}

#[test]
fn frozen_source_pin_and_outer_lobby_boundary() {
    assert_eq!(SOURCE_COMMIT, "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
    assert_eq!(SOURCE_BLOB, "b8a595983ad92b90a6532dc9bc055d47282e3dcc");
    for context in [
        LobbyContext {
            current_player: false,
            ..lobby()
        },
        LobbyContext {
            town_phase: false,
            ..lobby()
        },
        LobbyContext {
            channel_type: 22,
            ..lobby()
        },
        LobbyContext {
            channel_type: 0,
            ..lobby()
        },
        LobbyContext {
            town: 38,
            ..lobby()
        },
        LobbyContext { area: 1, ..lobby() },
        LobbyContext { area: 3, ..lobby() },
    ] {
        let mut state = PracticeState::default();
        assert_eq!(
            apply(&mut state, context, 50, &request(1, 0, b"local")),
            (Disposition::PassThrough, vec![])
        );
        assert!(!state.active());
        let active = start(&mut state);
        assert_eq!(
            apply(&mut state, context, 52, &[0, 254]),
            (Disposition::PassThrough, vec![])
        );
        assert_eq!(state.room(), Some(active));
    }
}

#[test]
fn allowed_creation_modes_and_shape_limits() {
    for channel in [8, 13] {
        for area in [0, 4] {
            for length in [0, 128] {
                let ctx = LobbyContext {
                    channel_type: channel,
                    area,
                    ..lobby()
                };
                let mut state = PracticeState::default();
                let expected = room(PracticeMode::Standard);
                assert_eq!(
                    apply(&mut state, ctx, 50, &request(1, 0, &vec![b'x'; length])),
                    (
                        Disposition::Created { repeated: false },
                        vec![Notice::CreateAccepted, Notice::LocalRoomList(expected)]
                    )
                );
                assert_eq!(state.room(), Some(expected));
                assert_eq!(expected.mode.source_mode(), 6);
            }
        }
        for (raw, difficulty) in [
            (1, Difficulty::One),
            (2, Difficulty::Two),
            (3, Difficulty::Three),
        ] {
            let mut state = PracticeState::default();
            let ctx = LobbyContext {
                channel_type: channel,
                area: 4,
                ..lobby()
            };
            let expected = room(PracticeMode::Difficulty(difficulty));
            assert_eq!(
                apply(&mut state, ctx, 50, &request(3, raw, b"")),
                (
                    Disposition::Created { repeated: false },
                    vec![Notice::CreateAccepted, Notice::LocalRoomList(expected)]
                )
            );
            assert_eq!(expected.mode.source_mode(), 10);
        }
    }

    let mut state = PracticeState::default();
    for ctx in [
        LobbyContext {
            level: 49,
            ..lobby()
        },
        LobbyContext {
            in_party: true,
            ..lobby()
        },
        LobbyContext {
            in_formal_room: true,
            ..lobby()
        },
    ] {
        assert_eq!(apply(&mut state, ctx, 50, &request(1, 0, b"")), reject(50));
        assert!(!state.active());
    }
    for (ctx, data) in [
        (lobby(), request(1, 1, b"")),
        (lobby(), request(3, 1, b"")),
        (LobbyContext { area: 4, ..lobby() }, request(3, 0, b"")),
        (LobbyContext { area: 4, ..lobby() }, request(3, 4, b"")),
        (lobby(), request(1, 0, &[0; 129])),
    ] {
        assert_eq!(apply(&mut state, ctx, 50, &data), reject(50));
        assert!(!state.active());
    }
    let mut invalid = request(1, 0, b"");
    invalid[0] = 1;
    assert_eq!(apply(&mut state, lobby(), 50, &invalid), reject(50));
    invalid = request(1, 0, b"");
    invalid[1..5].copy_from_slice(&(-1i32).to_le_bytes());
    assert_eq!(apply(&mut state, lobby(), 50, &invalid), reject(50));
    invalid = request(1, 0, b"");
    invalid[1..5].copy_from_slice(&1i32.to_le_bytes());
    assert_eq!(apply(&mut state, lobby(), 50, &invalid), reject(50));
    for reserved in 5..8 {
        invalid = request(1, 0, b"");
        invalid[reserved] = 1;
        assert_eq!(apply(&mut state, lobby(), 50, &invalid), reject(50));
    }
    assert_eq!(
        apply(&mut state, lobby(), 50, &[0; 9]),
        (Disposition::PassThrough, vec![])
    );
    assert_eq!(
        apply(&mut state, lobby(), 50, &request(2, 0, b"")),
        (Disposition::PassThrough, vec![])
    );
    assert!(!state.active());
}

#[test]
fn original_request_identity_and_exclusive_practice_actions() {
    let mut state = PracticeState::default();
    let original = start(&mut state);
    let snapshot = state.clone();
    assert_eq!(
        apply(&mut state, lobby(), 50, &request(1, 0, b"local")),
        (
            Disposition::Created { repeated: true },
            vec![Notice::CreateAccepted, Notice::LocalRoomList(original)]
        )
    );
    assert_eq!(state, snapshot);
    assert_eq!(
        apply(&mut state, lobby(), 50, &request(1, 0, b"other")),
        reject(50)
    );
    assert_eq!(
        apply(
            &mut state,
            LobbyContext { area: 4, ..lobby() },
            50,
            &request(3, 1, b"local")
        ),
        reject(50)
    );
    for cmd in 50..=59 {
        assert_eq!(apply(&mut state, lobby(), cmd, &[]), reject(cmd));
    }
    for body in [&[][..], &[0, 1], &[0, 254, 0]] {
        assert_eq!(apply(&mut state, lobby(), 52, body), reject(52));
    }
    for body in [&[][..], &[0], &[1, 2, 3]] {
        assert_eq!(
            apply(&mut state, lobby(), 1279, body),
            (Disposition::Silent, vec![])
        );
    }
    // Formal-room restrictions are not inferred from practice activity.
    for cmd in [4, 7, 36, 38, 42, 115, 116, 469, 1715] {
        assert_eq!(
            apply(&mut state, lobby(), cmd, &[]),
            (Disposition::PassThrough, vec![])
        );
    }
    assert_eq!(state, snapshot);
    assert_eq!(
        apply(&mut state, lobby(), 52, &[0, 254]),
        (
            Disposition::Exited,
            vec![
                Notice::WaitingRoom(original),
                Notice::LocalSeatLeft(original),
                Notice::RemovedRoom(original),
                Notice::RestoreLobbyArea,
                Notice::RestoreLobbyUsers,
            ]
        )
    );
    assert!(!state.active());
    assert_eq!(
        apply(&mut state, lobby(), 1279, &[]),
        (Disposition::PassThrough, vec![])
    );
    assert_eq!(
        apply(&mut state, lobby(), 52, &[0, 254]),
        (Disposition::PassThrough, vec![])
    );
}

#[test]
fn create_publication_failure_keeps_the_original_local_state() {
    let r = room(PracticeMode::Standard);
    let expected = [Notice::CreateAccepted, Notice::LocalRoomList(r)];
    for fail in 0..expected.len() {
        let mut state = PracticeState::default();
        let mut prefix = Vec::new();
        let result = state.apply(lobby(), 50, &request(1, 0, b"test"), |notice| {
            if prefix.len() == fail {
                return Err(fail);
            }
            prefix.push(notice);
            Ok(())
        });
        assert_eq!(result, Err(fail));
        assert_eq!(prefix, expected[..fail]);
        assert_eq!(state.room(), Some(r));
        assert_eq!(
            apply(&mut state, lobby(), 50, &request(1, 0, b"test")),
            (Disposition::Created { repeated: true }, expected.to_vec())
        );
    }
}

#[test]
fn exit_publication_failure_keeps_exact_prefix_and_cleanup_stage() {
    for fail in 0..5 {
        let mut state = PracticeState::default();
        let room = start(&mut state);
        let expected = [
            Notice::WaitingRoom(room),
            Notice::LocalSeatLeft(room),
            Notice::RemovedRoom(room),
            Notice::RestoreLobbyArea,
            Notice::RestoreLobbyUsers,
        ];
        let mut prefix = Vec::new();
        let result = state.apply(lobby(), 52, &[0, 254], |notice| {
            if prefix.len() == fail {
                return Err(fail);
            }
            prefix.push(notice);
            Ok(())
        });
        assert_eq!(result, Err(fail));
        assert_eq!(prefix, expected[..fail]);
        if fail < 3 {
            assert_eq!(state.room(), Some(room));
            assert_eq!(
                apply(&mut state, lobby(), 52, &[0, 254]),
                (Disposition::Exited, expected.to_vec())
            );
        } else {
            assert!(!state.active());
            assert_eq!(
                apply(&mut state, lobby(), 52, &[0, 254]),
                (Disposition::PassThrough, vec![])
            );
        }
        assert!(!state.active());
    }
}

#[test]
fn local_disconnect_cleanup_does_not_cross_sessions_or_publish() {
    let mut first = PracticeState::default();
    let mut independent = PracticeState::default();
    let first_room = start(&mut first);
    let other = apply(
        &mut independent,
        LobbyContext { area: 4, ..lobby() },
        50,
        &request(3, 1, b"second"),
    );
    assert_eq!(other.0, Disposition::Created { repeated: false });
    let independent_before = independent.clone();
    first.clear_on_disconnect();
    assert!(!first.active());
    assert_eq!(independent, independent_before);
    first.clear_on_disconnect();
    assert_eq!(start(&mut first), first_room);
    assert_eq!(independent, independent_before);
    independent.clear_on_disconnect();
    assert!(!independent.active());
    assert!(first.active());
    println!(
        "NATIVE_PRACTICE_DOMAIN_PASS tests=6 disconnected_state_is_local=true host_route=false"
    );
}
