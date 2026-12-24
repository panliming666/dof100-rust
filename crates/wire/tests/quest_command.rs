use dof100_wire::{
    CLIENT_HEADER_LENGTH, Direction, MAX_FRAME_LENGTH, MessageKey, QUEST_ACCEPT31, QUEST_GIVEUP32,
    QuestCommandReply, QuestCommandRequest, QuestRejectCode, ServerBody, WireError, check_exact,
    checksum,
};

fn key(opcode: u16) -> MessageKey {
    MessageKey { class: 1, opcode }
}
#[test]
fn c31_accept_reads_u16_at_offset2_and_preserves_opaque_prefix_tail() {
    for quest_id in [0u16, 1, 3515, 65535] {
        for tail in [&[][..], &[0][..], &[7, 0x99, 0xff, 1][..]] {
            let mut data = vec![0xa3, 0xfe];
            data.extend(quest_id.to_le_bytes());
            data.extend(tail);
            let request = QuestCommandRequest::decode(QUEST_ACCEPT31, &data).unwrap();
            assert_eq!(
                request,
                QuestCommandRequest::Accept31 {
                    prefix: [0xa3, 0xfe],
                    quest_id,
                    opaque_tail: tail
                }
            );
            assert_eq!(request.quest_id(), quest_id);
            assert_eq!(request.opcode(), QUEST_ACCEPT31);
            assert_eq!(request.encode().unwrap(), data);
            for cut in 0..4 {
                assert_eq!(
                    QuestCommandRequest::decode(QUEST_ACCEPT31, &data[..cut]),
                    Err(WireError::InvalidBodyLength)
                );
            }
        }
    }
}
#[test]
fn c32_exact_short_long_compatibility_not_inferred_from_prefix_bytes() {
    for quest_id in [1u16, 3515, 29999] {
        let q = quest_id.to_le_bytes();
        for suffix in [None, Some(0xA5)] {
            let req = QuestCommandRequest::Giveup32Short {
                quest_id,
                opaque_tail: suffix,
            };
            let mut expected = q.to_vec();
            if let Some(s) = suffix {
                expected.push(s);
            }
            assert_eq!(req.encode().unwrap(), expected);
            assert_eq!(
                QuestCommandRequest::decode(QUEST_GIVEUP32, &expected).unwrap(),
                req
            );
        }
        for tail in [&[][..], &[0x12, 0x34][..]] {
            let req = QuestCommandRequest::Giveup32Long {
                prefix: [0xff, 0xff],
                quest_id,
                opaque_tail: tail,
            };
            let mut expected = vec![0xff, 0xff];
            expected.extend(q);
            expected.extend_from_slice(tail);
            assert_eq!(req.encode().unwrap(), expected);
            assert_eq!(
                QuestCommandRequest::decode(QUEST_GIVEUP32, &expected).unwrap(),
                req
            );
            assert_eq!(req.opcode(), QUEST_GIVEUP32);
            assert_eq!(req.quest_id(), quest_id);
        }
    }
    // 第4个字节到达后解析规则切换到offset2，不能沿用3B兼容分支的任务号。
    assert_eq!(
        QuestCommandRequest::decode(QUEST_GIVEUP32, &[1, 0, 2])
            .unwrap()
            .quest_id(),
        1
    );
    assert_eq!(
        QuestCommandRequest::decode(QUEST_GIVEUP32, &[1, 0, 2, 0])
            .unwrap()
            .quest_id(),
        2
    );
    for data in [&[][..], &[1][..]] {
        assert_eq!(
            QuestCommandRequest::decode(QUEST_GIVEUP32, data),
            Err(WireError::InvalidBodyLength)
        );
    }
}
#[test]
fn c32_invalid_range_rejected_and_max_body_borrowed_without_allocating() {
    for id in [0u16, 30000, u16::MAX] {
        let q = id.to_le_bytes();
        for body in [q.to_vec(), vec![q[0], q[1], 0], vec![1, 2, q[0], q[1]]] {
            assert_eq!(
                QuestCommandRequest::decode(QUEST_GIVEUP32, &body),
                Err(WireError::InvalidBodyValue)
            );
        }
        assert_eq!(
            QuestCommandRequest::Giveup32Short {
                quest_id: id,
                opaque_tail: None
            }
            .encode(),
            Err(WireError::InvalidBodyValue)
        );
        assert_eq!(
            QuestCommandRequest::Giveup32Long {
                prefix: [1, 2],
                quest_id: id,
                opaque_tail: &[]
            }
            .encode(),
            Err(WireError::InvalidBodyValue)
        );
        assert_eq!(
            QuestCommandReply::GivenUp32 { quest_id: id }.encode(),
            Err(WireError::InvalidBodyValue)
        );
    }
    let max = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
    let mut body = vec![0xaa; max];
    body[2] = 1;
    body[3] = 0;
    let request = QuestCommandRequest::decode(QUEST_ACCEPT31, &body).unwrap();
    let QuestCommandRequest::Accept31 { opaque_tail, .. } = request else {
        panic!("shape")
    };
    assert_eq!(opaque_tail.as_ptr(), body[4..].as_ptr());
    assert_eq!(request.encode().unwrap(), body);
    body.push(0);
    assert_eq!(
        QuestCommandRequest::decode(QUEST_ACCEPT31, &body),
        Err(WireError::FrameTooLarge)
    );
    assert_eq!(
        QuestCommandRequest::Accept31 {
            prefix: [0, 0],
            quest_id: 1,
            opaque_tail: &body[4..]
        }
        .encode(),
        Err(WireError::FrameTooLarge)
    );
}
#[test]
fn exact_known_failure_and_existing_success_reused() {
    let id = 3515u16;
    let q = id.to_le_bytes();
    for (reply, existing, expected) in [
        (
            QuestCommandReply::Accepted31 { quest_id: id },
            ServerBody::QuestAccepted { quest_id: id },
            vec![1, q[0], q[1], 1, 0, 0, 0, 0],
        ),
        (
            QuestCommandReply::GivenUp32 { quest_id: id },
            ServerBody::QuestGivenUp { quest_id: id },
            vec![1, q[0], q[1]],
        ),
    ] {
        assert_eq!(reply.key(), existing.key());
        assert_eq!(reply.encode().unwrap(), expected);
        assert_eq!(existing.encode(), expected);
        assert_eq!(QuestCommandReply::decode(reply.key(), &expected), Ok(reply));
        for cut in 0..expected.len() {
            assert!(QuestCommandReply::decode(reply.key(), &expected[..cut]).is_err());
        }
        let mut trailing = expected;
        trailing.push(0);
        assert_eq!(
            QuestCommandReply::decode(reply.key(), &trailing),
            Err(WireError::InvalidBodyLength)
        );
    }
    for (code, b) in [(QuestRejectCode::Code7, 7), (QuestRejectCode::Code20, 20)] {
        for (op, reply) in [
            (QUEST_ACCEPT31, QuestCommandReply::Rejected31(code)),
            (QUEST_GIVEUP32, QuestCommandReply::Rejected32(code)),
        ] {
            assert_eq!(reply.encode().unwrap(), [0, b, 0]);
            assert_eq!(QuestCommandReply::decode(key(op), &[0, b, 0]), Ok(reply));
            for malformed in [[0, 1, 0], [0, b, 1], [2, b, 0]] {
                assert!(QuestCommandReply::decode(key(op), &malformed).is_err());
            }
        }
    }
    assert_eq!(
        QuestCommandReply::decode(key(QUEST_GIVEUP32), &[1, 0, 0]),
        Err(WireError::InvalidBodyValue)
    );
}
#[test]
fn reply_echo_only_does_not_confer_request_authority() {
    let a = QuestCommandRequest::Accept31 {
        prefix: [0, 0],
        quest_id: 3515,
        opaque_tail: &[42],
    };
    let g = QuestCommandRequest::Giveup32Short {
        quest_id: 3515,
        opaque_tail: None,
    };
    assert!(QuestCommandReply::Accepted31 { quest_id: 3515 }.matches_request(a));
    assert!(!QuestCommandReply::Accepted31 { quest_id: 3516 }.matches_request(a));
    assert!(!QuestCommandReply::Accepted31 { quest_id: 3515 }.matches_request(g));
    assert!(QuestCommandReply::GivenUp32 { quest_id: 3515 }.matches_request(g));
    assert!(QuestCommandReply::Rejected31(QuestRejectCode::Code7).matches_request(a));
    assert!(!QuestCommandReply::Rejected31(QuestRejectCode::Code7).matches_request(g));
    assert_eq!(
        QuestCommandReply::decode(key(33), &[0, 7, 0]),
        Err(WireError::UnsupportedMessage)
    );
}
fn frame(direction: Direction, class: u8, opcode: u16, body: &[u8]) -> Vec<u8> {
    let h = direction.header_len();
    let mut f = vec![0; h + body.len()];
    let length = f.len() as u32;
    f[0] = class;
    f[1..3].copy_from_slice(&opcode.to_le_bytes());
    f[3..7].copy_from_slice(&length.to_le_bytes());
    f[h..].copy_from_slice(body);
    let crc = checksum(&f[11..]);
    f[7..11].copy_from_slice(&crc.to_le_bytes());
    f
}
#[test]
fn checked_frame_direction_opcode_and_class_not_identity() {
    let c = Direction::ClientToServer;
    let s = Direction::ServerToClient;
    let b = [0xA5, 0xff, 1, 0, 99];
    let bytes = frame(c, 7, QUEST_ACCEPT31, &b);
    assert_eq!(
        QuestCommandRequest::inspect(check_exact(c, &bytes).unwrap())
            .unwrap()
            .quest_id(),
        1
    );
    assert_eq!(
        QuestCommandRequest::inspect(check_exact(s, &frame(s, 1, QUEST_ACCEPT31, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    assert_eq!(
        QuestCommandRequest::inspect(check_exact(c, &frame(c, 1, 33, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    let reply = QuestCommandReply::Rejected32(QuestRejectCode::Code20);
    let b = reply.encode().unwrap();
    assert_eq!(
        QuestCommandReply::inspect(check_exact(s, &frame(s, 1, QUEST_GIVEUP32, &b)).unwrap()),
        Ok(reply)
    );
    assert_eq!(
        QuestCommandReply::inspect(check_exact(s, &frame(s, 0, QUEST_GIVEUP32, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        QuestCommandReply::inspect(check_exact(c, &frame(c, 1, QUEST_GIVEUP32, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
}
