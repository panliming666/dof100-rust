use dof100_wire::{
    Direction, EMBLEM907, EMBLEM908, Emblem907Entry, Emblem907Remaining, EmblemReply,
    EmblemRequest, MessageKey, WireError, check_exact, checksum,
};

fn key(opcode: u16) -> MessageKey {
    MessageKey { class: 1, opcode }
}
fn entry(source_slot: u16, source_item: u32, socket: u8) -> Emblem907Entry {
    Emblem907Entry {
        source_slot,
        source_item,
        socket,
    }
}
fn request(entries: Vec<Emblem907Entry>) -> EmblemRequest {
    EmblemRequest::Embed907 {
        target_slot: 9,
        target_item: 0x12345678,
        entries,
    }
}
fn remaining(source_slot: u16, remaining: u32) -> Emblem907Remaining {
    Emblem907Remaining {
        source_slot,
        remaining,
    }
}
#[test]
fn c908_exact_eight_request_and_five_success_body() {
    let r = EmblemRequest::Open908 {
        target_slot: 9,
        target_item: 0x12345678,
        tool_slot: 0x3456,
    };
    let b = [9, 0, 0x78, 0x56, 0x34, 0x12, 0x56, 0x34];
    assert_eq!(r.opcode(), EMBLEM908);
    assert_eq!(r.encode().unwrap(), b);
    assert_eq!(EmblemRequest::decode(EMBLEM908, &b).unwrap(), r);
    for cut in 0..b.len() {
        assert_eq!(
            EmblemRequest::decode(EMBLEM908, &b[..cut]),
            Err(WireError::InvalidBodyLength)
        );
    }
    assert_eq!(
        EmblemRequest::decode(EMBLEM908, &[0; 9]),
        Err(WireError::InvalidBodyLength)
    );
    let reply = EmblemReply::Opened908 {
        target_slot: 9,
        tool_slot: 0x3456,
    };
    assert_eq!(reply.key(), key(EMBLEM908));
    assert_eq!(reply.encode().unwrap(), [1, 9, 0, 0x56, 0x34]);
    assert_eq!(
        EmblemReply::decode(key(EMBLEM908), &reply.encode().unwrap()),
        Ok(reply.clone())
    );
    assert!(reply.matches_request(&r));
    assert!(
        !EmblemReply::Opened908 {
            target_slot: 10,
            tool_slot: 0x3456
        }
        .matches_request(&r)
    );
    assert!(
        !EmblemReply::Opened908 {
            target_slot: 9,
            tool_slot: 0x3457
        }
        .matches_request(&r)
    );
    for cut in 0..5 {
        assert!(EmblemReply::decode(key(EMBLEM908), &reply.encode().unwrap()[..cut]).is_err());
    }
    assert_eq!(
        EmblemReply::decode(key(EMBLEM908), &[1; 6]),
        Err(WireError::InvalidBodyLength)
    );
}
#[test]
fn c907_exact_one_two_and_opaque_socket_codes() {
    let e = entry(65, 0x01020304, 0xff);
    let f = entry(66, 0x87654321, 0x80);
    for entries in [vec![e], vec![e, f], vec![e, e]] {
        let r = request(entries.clone());
        let body = r.encode().unwrap();
        assert_eq!(
            &body[..7],
            &[9, 0, 0x78, 0x56, 0x34, 0x12, entries.len() as u8]
        );
        assert_eq!(&body[7..14], &[65, 0, 4, 3, 2, 1, 0xff]);
        assert_eq!(body.len(), 7 + entries.len() * 7);
        assert_eq!(EmblemRequest::decode(EMBLEM907, &body).unwrap(), r);
        for cut in 0..body.len() {
            assert!(EmblemRequest::decode(EMBLEM907, &body[..cut]).is_err());
        }
        let mut trailing = body;
        trailing.push(0);
        assert_eq!(
            EmblemRequest::decode(EMBLEM907, &trailing),
            Err(WireError::InvalidBodyLength)
        );
    }
    for entries in [vec![], vec![e, f, e]] {
        assert_eq!(request(entries).encode(), Err(WireError::InvalidBodyValue));
    }
    for count in [0, 3, 255] {
        let mut b = request(vec![e]).encode().unwrap();
        b[6] = count;
        assert_eq!(
            EmblemRequest::decode(EMBLEM907, &b),
            Err(WireError::InvalidBodyValue)
        );
    }
}
#[test]
fn c907_remaining_is_absolute_and_first_occurrence_distinct() {
    let one = EmblemReply::Embedded907 {
        remaining: vec![remaining(70, 0)],
    };
    let both = EmblemReply::Embedded907 {
        remaining: vec![remaining(70, 0), remaining(65, 0x12345678)],
    };
    assert_eq!(one.encode().unwrap(), [1, 1, 70, 0, 0, 0, 0, 0]);
    assert_eq!(
        both.encode().unwrap(),
        [1, 2, 70, 0, 0, 0, 0, 0, 65, 0, 0x78, 0x56, 0x34, 0x12]
    );
    for reply in [&one, &both] {
        let bytes = reply.encode().unwrap();
        assert_eq!(EmblemReply::decode(key(EMBLEM907), &bytes).unwrap(), *reply);
        for cut in 0..bytes.len() {
            assert!(EmblemReply::decode(key(EMBLEM907), &bytes[..cut]).is_err());
        }
    }
    let repeated = request(vec![entry(70, 100, 0), entry(70, 100, 1)]);
    let distinct = request(vec![entry(70, 100, 0), entry(65, 200, 1)]);
    assert!(one.matches_request(&repeated));
    assert!(both.matches_request(&distinct));
    assert!(!one.matches_request(&distinct));
    assert!(!both.matches_request(&repeated));
    assert!(
        !EmblemReply::Embedded907 {
            remaining: vec![remaining(65, 0), remaining(70, 0)]
        }
        .matches_request(&distinct)
    );
    let duplicated = EmblemReply::Embedded907 {
        remaining: vec![remaining(70, 0), remaining(70, 2)],
    };
    assert_eq!(duplicated.encode(), Err(WireError::InvalidBodyValue));
    assert_eq!(
        EmblemReply::decode(
            key(EMBLEM907),
            &[1, 2, 70, 0, 0, 0, 0, 0, 70, 0, 2, 0, 0, 0]
        ),
        Err(WireError::InvalidBodyValue)
    );
    for n in [0, 3, 255] {
        assert_eq!(
            EmblemReply::decode(key(EMBLEM907), &[1, n]),
            Err(WireError::InvalidBodyValue)
        );
    }
}
#[test]
fn exact_known_rejection_layout_direction_and_opcode() {
    for (op, r) in [
        (EMBLEM907, EmblemReply::Rejected907),
        (EMBLEM908, EmblemReply::Rejected908),
    ] {
        assert_eq!(r.encode().unwrap(), [0, 1, 0]);
        assert_eq!(EmblemReply::decode(key(op), &[0, 1, 0]), Ok(r));
        for body in [[0, 2, 0], [0, 1, 1], [2, 1, 0]] {
            assert_eq!(
                EmblemReply::decode(key(op), &body),
                Err(WireError::InvalidBodyValue)
            );
        }
    }
    assert_eq!(
        EmblemRequest::decode(909, &[0; 8]),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        EmblemReply::decode(key(909), &[0, 1, 0]),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        EmblemReply::decode(
            MessageKey {
                class: 0,
                opcode: EMBLEM907
            },
            &[0, 1, 0]
        ),
        Err(WireError::UnsupportedMessage)
    );
}
fn frame(direction: Direction, class: u8, opcode: u16, body: &[u8]) -> Vec<u8> {
    let h = direction.header_len();
    let mut bytes = vec![0; h + body.len()];
    let len = bytes.len() as u32;
    bytes[0] = class;
    bytes[1..3].copy_from_slice(&opcode.to_le_bytes());
    bytes[3..7].copy_from_slice(&len.to_le_bytes());
    bytes[h..].copy_from_slice(body);
    let crc = checksum(&bytes[11..]);
    bytes[7..11].copy_from_slice(&crc.to_le_bytes());
    bytes
}
#[test]
fn checked_frame_is_shape_only_not_identity_or_business_permission() {
    let c = Direction::ClientToServer;
    let s = Direction::ServerToClient;
    let r = request(vec![entry(65, 100, 255)]);
    let b = r.encode().unwrap();
    assert_eq!(
        EmblemRequest::inspect(check_exact(c, &frame(c, 7, EMBLEM907, &b)).unwrap()),
        Ok(r)
    );
    assert_eq!(
        EmblemRequest::inspect(check_exact(s, &frame(s, 1, EMBLEM907, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    assert_eq!(
        EmblemRequest::inspect(check_exact(c, &frame(c, 1, 909, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    let r = EmblemReply::Rejected908;
    let b = r.encode().unwrap();
    assert_eq!(
        EmblemReply::inspect(check_exact(s, &frame(s, 1, EMBLEM908, &b)).unwrap()),
        Ok(r)
    );
    assert_eq!(
        EmblemReply::inspect(check_exact(s, &frame(s, 0, EMBLEM908, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        EmblemReply::inspect(check_exact(c, &frame(c, 1, EMBLEM908, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
}
