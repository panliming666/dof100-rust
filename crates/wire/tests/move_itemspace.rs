use dof100_wire::{
    Direction, MessageKey, MoveItemspaceReply, MoveItemspaceRequest, MovePosition, ServerBody,
    WireError, parse_exact,
};

fn frame(direction: Direction, class: u8, opcode: u16, body: &[u8]) -> Vec<u8> {
    let mut f = vec![0; direction.header_len()];
    f[0] = class;
    f[1..3].copy_from_slice(&opcode.to_le_bytes());
    let length = i32::try_from(f.len() + body.len()).unwrap();
    f[3..7].copy_from_slice(&length.to_le_bytes());
    f.extend_from_slice(body);
    f
}

#[test]
fn exact_request_offsets_opaque_suffix_and_little_endian() {
    let bytes = [
        0x11, 0x34, 0x12, 0x78, 0x56, 0x34, 0x12, 0xef, 0xcd, 0xab, 0x90, 0x22, 0xcd, 0xab, 0xff,
        0xff, 0xff, 0xff, 1, 2, 3, 4, 5, 6, 7, 8, 0xa5, 0x5a,
    ];
    let request = MoveItemspaceRequest::decode(&bytes).unwrap();
    assert_eq!(
        request.source,
        MovePosition {
            list: 0x11,
            slot: 0x1234,
            code: 0x12345678
        }
    );
    assert_eq!(request.count, 0x90abcdef);
    assert_eq!(
        request.destination,
        MovePosition {
            list: 0x22,
            slot: 0xabcd,
            code: u32::MAX
        }
    );
    assert_eq!(request.destination.template(), None);
    assert_eq!(
        MovePosition {
            code: 0,
            ..request.source
        }
        .template(),
        None
    );
    assert_eq!(request.source.template(), Some(0x12345678));
    assert_eq!(request.destination_stack, 0x04030201);
    assert_eq!(request.actor, 0x08070605);
    assert_eq!(request.opaque_tail, [0xa5, 0x5a]);
    assert_eq!(request.encode(), bytes);
}
#[test]
fn client_frame_opcode_direction_and_exact_body_only() {
    let body = [0; 28];
    for class in [0, 1, 255] {
        let f = frame(Direction::ClientToServer, class, 19, &body);
        assert_eq!(
            parse_exact(Direction::ClientToServer, &f)
                .unwrap()
                .inspect_move_itemspace(),
            MoveItemspaceRequest::decode(&body)
        );
    }
    let f = frame(Direction::ClientToServer, 1, 20, &body);
    assert_eq!(
        parse_exact(Direction::ClientToServer, &f)
            .unwrap()
            .inspect_move_itemspace(),
        Err(WireError::UnsupportedMessage)
    );
    let f = frame(Direction::ServerToClient, 1, 19, &body);
    assert_eq!(
        parse_exact(Direction::ServerToClient, &f)
            .unwrap()
            .inspect_move_itemspace(),
        Err(WireError::UnsupportedDirection)
    );
    for size in (0..=32).filter(|n| *n != 28) {
        assert_eq!(
            MoveItemspaceRequest::decode(&vec![0; size]),
            Err(WireError::InvalidBodyLength)
        );
    }
}
#[test]
fn response_layout_exact_flags_endianness_and_no_extra() {
    let key = MessageKey {
        class: 1,
        opcode: 19,
    };
    for (reply, bytes) in [
        (
            MoveItemspaceReply::Accepted {
                source_list: 17,
                source_slot: 0x1234,
                move_value: 0x90abcdef,
                destination_list: 0,
                destination_slot: 0x5678,
            },
            vec![1, 17, 0x34, 0x12, 0xef, 0xcd, 0xab, 0x90, 0, 0x78, 0x56],
        ),
        (
            MoveItemspaceReply::Rejected {
                error: 2,
                source_list: 17,
                destination_list: 0,
                raw_source_code: u32::MAX,
            },
            vec![0, 2, 0, 17, 0, 255, 255, 255, 255],
        ),
    ] {
        let msg = ServerBody::MoveItemspace(reply);
        assert_eq!(msg.key(), key);
        assert_eq!(msg.encode(), bytes);
        assert_eq!(ServerBody::decode(key, &bytes), Ok(msg));
        for n in 0..bytes.len() {
            assert_eq!(
                ServerBody::decode(key, &bytes[..n]),
                Err(WireError::InvalidBodyLength)
            );
        }
        let mut extra = bytes.clone();
        extra.push(0);
        assert_eq!(
            ServerBody::decode(key, &extra),
            Err(WireError::InvalidBodyLength)
        );
        let f = frame(Direction::ServerToClient, 1, 19, &bytes);
        assert_eq!(
            parse_exact(Direction::ServerToClient, &f)
                .unwrap()
                .inspect_supported_server_body(),
            Ok(msg)
        );
        assert_eq!(
            ServerBody::decode(
                MessageKey {
                    class: 0,
                    opcode: 19
                },
                &bytes
            ),
            Err(WireError::UnsupportedMessage)
        );
        extra[0] = 2;
        assert_eq!(
            ServerBody::decode(key, &extra),
            Err(WireError::InvalidBodyValue)
        );
    }
}
