use dof100_wire::{
    Direction, MAX_FRAME_LENGTH, MessageKey, ServerBody, WireError, parse_exact, parse_prefix,
};

fn fixture(direction: Direction, key: MessageKey, seq: u16, body: &[u8]) -> Vec<u8> {
    let h = direction.header_len();
    let mut frame = vec![0; h + body.len()];
    let length = i32::try_from(frame.len()).unwrap();
    frame[0] = key.class;
    frame[1..3].copy_from_slice(&key.opcode.to_le_bytes());
    frame[3..7].copy_from_slice(&length.to_le_bytes());
    // Opaque sentinel, deliberately not computed or verified.
    frame[7..11].copy_from_slice(&[0x12, 0x34, 0x56, 0x78]);
    frame[11..13].copy_from_slice(&seq.to_le_bytes());
    frame[h..].copy_from_slice(body);
    frame
}
fn key(class: u8, opcode: u16) -> MessageKey {
    MessageKey { class, opcode }
}

#[test]
fn direction_specific_header_length_and_little_endian_fields() {
    for direction in [Direction::ClientToServer, Direction::ServerToClient] {
        let bytes = fixture(direction, key(0x42, 0x1234), 0x5678, &[5, 6, 7]);
        let frame = parse_exact(direction, &bytes).unwrap();
        assert_eq!(frame.direction(), direction);
        assert_eq!(frame.key(), key(0x42, 0x1234));
        assert_eq!(frame.sequence(), 0x5678);
        assert_eq!(frame.integrity_field(), [0x12, 0x34, 0x56, 0x78]);
        assert_eq!(frame.body(), [5, 6, 7]);
        assert_eq!(
            frame.extension(),
            if direction == Direction::ClientToServer {
                &[][..]
            } else {
                &[0, 0, 0]
            }
        );
        assert_eq!(
            frame.body().as_ptr(),
            bytes[direction.header_len()..].as_ptr()
        );
    }
}

#[test]
fn every_truncation_reports_required_bytes_no_partial_frame() {
    let direction = Direction::ServerToClient;
    let bytes = fixture(direction, key(0, 36), 1, &[0; 10]);
    for end in 0..bytes.len() {
        assert_eq!(
            parse_prefix(direction, &bytes[..end]),
            Err(WireError::NeedMore {
                total: if end < 7 { 7 } else { bytes.len() }
            })
        );
    }
}

#[test]
fn rejects_signed_negative_too_small_and_oversized_length_before_body() {
    for direction in [Direction::ClientToServer, Direction::ServerToClient] {
        for n in [-1, i32::MIN, 0, (direction.header_len() - 1) as i32] {
            let mut header = [0; 7];
            header[3..7].copy_from_slice(&n.to_le_bytes());
            assert_eq!(
                parse_prefix(direction, &header),
                Err(WireError::InvalidLength)
            );
        }
        for n in [(MAX_FRAME_LENGTH + 1) as i32, i32::MAX] {
            let mut header = [0; 7];
            header[3..7].copy_from_slice(&n.to_le_bytes());
            assert_eq!(
                parse_prefix(direction, &header),
                Err(WireError::FrameTooLarge)
            );
        }
    }
}

#[test]
fn accepts_exact_minimum_and_maximum_for_both_directions() {
    for direction in [Direction::ClientToServer, Direction::ServerToClient] {
        let a = fixture(direction, key(1, 1), 0, &[]);
        assert!(parse_exact(direction, &a).unwrap().body().is_empty());
        let b = fixture(
            direction,
            key(1, 1),
            0,
            &vec![0; MAX_FRAME_LENGTH - direction.header_len()],
        );
        assert_eq!(
            parse_exact(direction, &b).unwrap().body().len(),
            MAX_FRAME_LENGTH - direction.header_len()
        );
    }
}

#[test]
fn splits_multiple_frames_and_retains_incomplete_tail_exact_mode_rejects_extra() {
    let first = fixture(Direction::ServerToClient, key(0, 36), 1, &[0; 10]);
    let second = fixture(Direction::ServerToClient, key(1, 32), 2, &[1, 0, 0]);
    let mut bytes = first.clone();
    bytes.extend_from_slice(&second);
    bytes.extend_from_slice(&first[..5]);
    assert_eq!(
        parse_exact(Direction::ServerToClient, &bytes),
        Err(WireError::TrailingBytes)
    );
    let (a, rest) = parse_prefix(Direction::ServerToClient, &bytes).unwrap();
    let (b, remaining) = parse_prefix(Direction::ServerToClient, rest).unwrap();
    assert_eq!(a.sequence(), 1);
    assert_eq!(b.sequence(), 2);
    assert_eq!(remaining, &first[..5]);
    assert_eq!(
        parse_prefix(Direction::ServerToClient, remaining),
        Err(WireError::NeedMore { total: 7 })
    );
}

#[test]
fn observed_body_fixtures_use_exact_sizes_and_little_endian() {
    for (message, expected, key) in [
        (
            ServerBody::Fatigue {
                used: 0x1234,
                limit: 0xabcd,
            },
            vec![0x34, 0x12, 0xcd, 0xab, 0, 0, 0, 0, 0, 0],
            key(0, 36),
        ),
        (
            ServerBody::QuestAccepted { quest_id: 0x5678 },
            vec![1, 0x78, 0x56, 1, 0, 0, 0, 0],
            key(1, 31),
        ),
        (
            ServerBody::QuestGivenUp { quest_id: 0x1234 },
            vec![1, 0x34, 0x12],
            key(1, 32),
        ),
    ] {
        assert_eq!(message.key(), key);
        assert_eq!(message.encode(), expected);
        assert_eq!(ServerBody::decode(key, &expected), Ok(message));
        let frame = fixture(Direction::ServerToClient, key, 33, &expected);
        assert_eq!(
            parse_exact(Direction::ServerToClient, &frame)
                .unwrap()
                .inspect_supported_server_body(),
            Ok(message)
        );
        for end in 0..expected.len() {
            assert_eq!(
                ServerBody::decode(key, &expected[..end]),
                Err(WireError::InvalidBodyLength)
            );
        }
        let mut extra = expected;
        extra.push(0);
        assert_eq!(
            ServerBody::decode(key, &extra),
            Err(WireError::InvalidBodyLength)
        );
    }
}

#[test]
fn wrong_direction_unknown_class_opcode_extension_and_body_flags_are_rejected() {
    let body = ServerBody::QuestAccepted { quest_id: 1 }.encode();
    for unsupported in [key(0, 31), key(1, 36), key(255, 31), key(1, 65535)] {
        assert_eq!(
            ServerBody::decode(unsupported, &body),
            Err(WireError::UnsupportedMessage)
        );
    }
    let client = fixture(Direction::ClientToServer, key(1, 31), 1, &body);
    assert_eq!(
        parse_exact(Direction::ClientToServer, &client)
            .unwrap()
            .inspect_supported_server_body(),
        Err(WireError::UnsupportedDirection)
    );
    let mut server = fixture(Direction::ServerToClient, key(1, 31), 1, &body);
    server[15] = 1;
    assert_eq!(
        parse_exact(Direction::ServerToClient, &server)
            .unwrap()
            .inspect_supported_server_body(),
        Err(WireError::UnsupportedExtension)
    );
    for (message, bad_indices) in [
        (ServerBody::QuestAccepted { quest_id: 1 }, vec![0, 3, 4, 7]),
        (ServerBody::QuestGivenUp { quest_id: 2 }, vec![0]),
        (ServerBody::Fatigue { used: 1, limit: 2 }, vec![4, 9]),
    ] {
        for index in bad_indices {
            let mut bad = message.encode();
            bad[index] ^= 1;
            assert_eq!(
                ServerBody::decode(message.key(), &bad),
                Err(WireError::InvalidBodyValue)
            );
        }
    }
}

#[test]
fn unsigned_16bit_fields_preserve_boundaries_without_invented_game_constraints() {
    for message in [
        ServerBody::Fatigue {
            used: u16::MAX,
            limit: 0,
        },
        ServerBody::QuestAccepted { quest_id: 0 },
        ServerBody::QuestGivenUp { quest_id: u16::MAX },
    ] {
        assert_eq!(
            ServerBody::decode(message.key(), &message.encode()),
            Ok(message)
        );
    }
}
