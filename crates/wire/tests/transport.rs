use dof100_wire::{
    Direction, FrameAssembler, InventoryNotification, InventoryRow153, MAX_FRAME_LENGTH, MainBag13,
    MessageKey, MoveItemspaceReply, MoveItemspaceRequest, MovePosition, ServerBody, WireError,
    check_exact, check_prefix, checksum, encode_c19_fixture, encode_inventory_frame,
    encode_server_body_frame,
};
fn raw_fixture(direction: Direction, key: MessageKey, seq: u16, body: &[u8]) -> Vec<u8> {
    let h = direction.header_len();
    let mut bytes = vec![0; h + body.len()];
    bytes[0] = key.class;
    bytes[1..3].copy_from_slice(&key.opcode.to_le_bytes());
    let length = i32::try_from(bytes.len()).unwrap();
    bytes[3..7].copy_from_slice(&length.to_le_bytes());
    bytes[11..13].copy_from_slice(&seq.to_le_bytes());
    bytes[h..].copy_from_slice(body);
    // 独立逐bit参考实现，不能调用被测的表实现。
    let mut state = u32::MAX;
    for b in &bytes[11..] {
        state ^= u32::from(*b);
        for _ in 0..8 {
            state = (state >> 1) ^ if state & 1 != 0 { 0x4db89129 } else { 0 };
        }
    }
    bytes[7..11].copy_from_slice(&(!state).to_le_bytes());
    bytes
}
fn key(class: u8, opcode: u16) -> MessageKey {
    MessageKey { class, opcode }
}
fn c19() -> MoveItemspaceRequest {
    MoveItemspaceRequest {
        source: MovePosition {
            list: 0,
            slot: 65,
            code: 1106,
        },
        count: 2,
        destination: MovePosition {
            list: 0,
            slot: 66,
            code: 0,
        },
        destination_stack: 0,
        actor: 0,
        opaque_tail: [0x11, 0x22],
    }
}
#[test]
fn crc_matches_independent_csharp_table_and_bit_reference_vectors() {
    // 这些常量由固定 C# 表构造的独立测试计算，不使用被测实现。
    assert_eq!(checksum(b""), 0);
    assert_eq!(checksum(b"123456789"), 0xdeefc3e9);
    assert_eq!(checksum(&[0x34, 0x12]), 0xbe82d980);
    assert_eq!(checksum(&[0x34, 0x12, 0, 0, 0, 1, 18, 52]), 0xa284c01b);
    assert_eq!(checksum(&[0xff; 4]), u32::MAX);
    assert_eq!(checksum(&(0..=255).collect::<Vec<u8>>()), 0x852da155);
}
#[test]
fn ordinary_known_server_frames_and_c19_fixture_match_independent_reference() {
    let replies = [
        ServerBody::Fatigue {
            used: 1,
            limit: 156,
        },
        ServerBody::QuestAccepted { quest_id: 12 },
        ServerBody::QuestGivenUp { quest_id: 12 },
        ServerBody::MoveItemspace(MoveItemspaceReply::Accepted {
            source_list: 0,
            source_slot: 65,
            move_value: 2,
            destination_list: 0,
            destination_slot: 66,
        }),
    ];
    for message in replies {
        let actual = encode_server_body_frame(0x1234, message).unwrap();
        assert_eq!(
            actual,
            raw_fixture(
                Direction::ServerToClient,
                message.key(),
                0x1234,
                &message.encode()
            )
        );
        let checked = check_exact(Direction::ServerToClient, &actual)
            .unwrap()
            .view();
        assert_eq!(checked.extension(), [0, 0, 0]);
        assert_eq!(checked.sequence(), 0x1234);
        assert_eq!(checked.inspect_supported_server_body(), Ok(message));
    }
    let r = c19();
    let bytes = encode_c19_fixture(1, 0x1234, r).unwrap();
    assert_eq!(
        bytes,
        raw_fixture(Direction::ClientToServer, key(1, 19), 0x1234, &r.encode())
    );
    assert_eq!(
        check_exact(Direction::ClientToServer, &bytes)
            .unwrap()
            .view()
            .inspect_move_itemspace(),
        Ok(r)
    );
    let body = InventoryNotification::MainBag(
        MainBag13::new(
            0,
            vec![
                InventoryRow153 {
                    slot: 0,
                    template: 0,
                    quantity: 9,
                    attributes: [0; 143],
                },
                InventoryRow153 {
                    slot: 1,
                    template: 1,
                    quantity: 0,
                    attributes: [0; 143],
                },
            ],
        )
        .unwrap(),
    );
    for msg in [
        body,
        InventoryNotification::WornTitleDelta(InventoryRow153::cleared(13)),
    ] {
        let frame = encode_inventory_frame(9, &msg).unwrap();
        assert_eq!(
            frame,
            raw_fixture(
                Direction::ServerToClient,
                msg.key(),
                9,
                &msg.encode().unwrap()
            )
        );
        assert_eq!(
            check_exact(Direction::ServerToClient, &frame)
                .unwrap()
                .view()
                .inspect_inventory_notification(),
            Ok(msg)
        );
    }
}
#[test]
fn checksum_covers_sequence_body_not_header_which_is_not_authentication() {
    let b = encode_server_body_frame(
        7,
        ServerBody::Fatigue {
            used: 1,
            limit: 156,
        },
    )
    .unwrap();
    for index in [7, 8, 9, 10, 11, 12, 16, 17, 25] {
        let mut bad = b.clone();
        bad[index] ^= 1;
        assert_eq!(
            check_exact(Direction::ServerToClient, &bad),
            Err(WireError::InvalidChecksum)
        );
    }
    let mut unknown = b.clone();
    unknown[0] = 255;
    unknown[1] = 0xee;
    let view = check_exact(Direction::ServerToClient, &unknown)
        .unwrap()
        .view();
    assert_eq!(view.key(), key(255, 0xee));
    assert_eq!(
        view.inspect_supported_server_body(),
        Err(WireError::UnsupportedMessage)
    );
    // 相同字节在错误的可信方向下有时CRC也成立，绝不能从CRC推断方向。
    let wrong_direction = check_exact(Direction::ClientToServer, &b).unwrap().view();
    assert_eq!(
        wrong_direction.inspect_supported_server_body(),
        Err(WireError::UnsupportedDirection)
    );
    assert_eq!(
        wrong_direction.inspect_move_itemspace(),
        Err(WireError::UnsupportedMessage)
    );
    // class/opcode不被checksum覆盖；长度仍单独严格验证。
    let mut bad = b.clone();
    bad[3] ^= 1;
    assert!(check_exact(Direction::ServerToClient, &bad).is_err());
}
#[test]
fn special_channel_login_and_nonzero_server_extension_fail_closed() {
    let c = encode_c19_fixture(1, 0, c19()).unwrap();
    let mut special = c.clone();
    special[1..3].copy_from_slice(&1u16.to_le_bytes());
    assert_eq!(
        check_exact(Direction::ClientToServer, &special),
        Err(WireError::UnsupportedMessage)
    );
    let b = encode_server_body_frame(
        1,
        ServerBody::Fatigue {
            used: 1,
            limit: 156,
        },
    )
    .unwrap();
    let mut special = b.clone();
    special[1..3].copy_from_slice(&1u16.to_le_bytes());
    assert_eq!(
        check_exact(Direction::ServerToClient, &special),
        Err(WireError::UnsupportedMessage)
    );
    for i in 13..16 {
        let mut ext = b.clone();
        ext[i] = 1;
        assert_eq!(
            check_exact(Direction::ServerToClient, &ext),
            Err(WireError::UnsupportedExtension)
        );
    }
    // 已观察的压缩特殊头也不经过普通校验或解压。
    let mut compressed = b.clone();
    compressed[7..11].copy_from_slice(&1u32.to_le_bytes());
    compressed[11..16].fill(0);
    compressed[15] = 1;
    assert_eq!(
        check_exact(Direction::ServerToClient, &compressed),
        Err(WireError::UnsupportedExtension)
    );
}
#[test]
fn every_truncation_zero_and_max_bounds_rejected_before_exposing_partial_frame() {
    for direction in [Direction::ClientToServer, Direction::ServerToClient] {
        let first = raw_fixture(direction, key(8, 77), 0, &[1, 2, 3]);
        for end in 0..first.len() {
            assert_eq!(
                check_exact(direction, &first[..end]),
                Err(WireError::NeedMore {
                    total: if end < 7 { 7 } else { first.len() }
                })
            );
        }
        let min = raw_fixture(direction, key(8, 77), 0, &[]);
        let max = raw_fixture(
            direction,
            key(8, 77),
            0,
            &vec![9; MAX_FRAME_LENGTH - direction.header_len()],
        );
        assert!(check_exact(direction, &min).is_ok());
        assert!(check_exact(direction, &max).is_ok());
        for bad_len in [
            -1,
            0,
            (direction.header_len() - 1) as i32,
            (MAX_FRAME_LENGTH + 1) as i32,
            i32::MAX,
        ] {
            let mut header = [0; 7];
            header[3..7].copy_from_slice(&bad_len.to_le_bytes());
            let err = if bad_len > MAX_FRAME_LENGTH as i32 {
                WireError::FrameTooLarge
            } else {
                WireError::InvalidLength
            };
            assert_eq!(check_exact(direction, &header), Err(err));
        }
    }
}
#[test]
fn stream_every_split_and_one_byte_chunks_exact_ordinary_frame() {
    let bytes = encode_c19_fixture(1, 65535, c19()).unwrap();
    for first in 0..bytes.len() {
        let mut decoder = FrameAssembler::new(Direction::ClientToServer);
        assert_eq!(decoder.feed(&bytes[..first]), Ok((first, None)));
        let (used, frame) = decoder.feed(&bytes[first..]).unwrap();
        assert_eq!(used, bytes.len() - first);
        assert_eq!(frame.unwrap().raw(), bytes);
        assert_eq!(decoder.buffered_len(), 0);
        assert_eq!(decoder.finish(), Ok(()));
        assert_eq!(decoder.feed(&bytes), Err(WireError::StreamClosed));
        decoder.reset();
        assert!(decoder.feed(&bytes).unwrap().1.is_some());
    }
    let mut decoder = FrameAssembler::new(Direction::ClientToServer);
    for (idx, byte) in bytes.iter().enumerate() {
        let (used, frame) = decoder.feed(std::slice::from_ref(byte)).unwrap();
        assert_eq!(used, 1);
        if idx + 1 == bytes.len() {
            assert_eq!(
                frame.unwrap().view().view().inspect_move_itemspace(),
                Ok(c19())
            );
        } else {
            assert!(frame.is_none());
            assert_eq!(decoder.buffered_len(), idx + 1);
        }
    }
}
#[test]
fn multi_frame_one_feed_consumes_exactly_one_then_tail_retained_by_caller() {
    let a = encode_server_body_frame(1, ServerBody::QuestGivenUp { quest_id: 1 }).unwrap();
    let b = encode_server_body_frame(
        2,
        ServerBody::Fatigue {
            used: 1,
            limit: 156,
        },
    )
    .unwrap();
    let mut input = a.clone();
    input.extend(&b);
    input.extend(&a[..5]);
    let (checked, tail) = check_prefix(Direction::ServerToClient, &input).unwrap();
    assert_eq!(checked.view().sequence(), 1);
    assert_eq!(tail.len(), b.len() + 5);
    assert_eq!(
        check_exact(Direction::ServerToClient, &input),
        Err(WireError::TrailingBytes)
    );
    let mut decoder = FrameAssembler::new(Direction::ServerToClient);
    let (used, frame) = decoder.feed(&input).unwrap();
    assert_eq!(used, a.len());
    assert_eq!(frame.unwrap().raw(), a);
    let (next, frame) = decoder.feed(&input[used..]).unwrap();
    assert_eq!(next, b.len());
    assert_eq!(frame.unwrap().raw(), b);
    assert_eq!(decoder.feed(&input[used + next..]), Ok((5, None)));
    assert_eq!(decoder.finish(), Err(WireError::NeedMore { total: 7 }));
    assert!(decoder.is_poisoned());
}
#[test]
fn stream_invalid_length_crc_or_extension_poisons_never_resyncs_no_unbounded_buffer() {
    let ok = encode_server_body_frame(
        5,
        ServerBody::Fatigue {
            used: 1,
            limit: 156,
        },
    )
    .unwrap();
    for (mut bad, expected) in [
        (ok.clone(), WireError::InvalidChecksum),
        (ok.clone(), WireError::UnsupportedExtension),
        (vec![0; 7], WireError::InvalidLength),
        (vec![0; 7], WireError::FrameTooLarge),
    ] {
        match expected {
            WireError::InvalidChecksum => {
                bad[16] ^= 1;
            }
            WireError::UnsupportedExtension => {
                bad[15] = 1;
            }
            WireError::FrameTooLarge => {
                bad[3..7].copy_from_slice(&((MAX_FRAME_LENGTH + 1) as i32).to_le_bytes())
            }
            _ => {}
        }
        bad.extend(&ok);
        let mut decoder = FrameAssembler::new(Direction::ServerToClient);
        assert_eq!(decoder.feed(&bad), Err(expected));
        assert!(decoder.is_poisoned());
        assert_eq!(decoder.buffered_len(), 0);
        assert_eq!(decoder.feed(&ok), Err(WireError::StreamPoisoned));
        assert_eq!(decoder.finish(), Err(WireError::StreamPoisoned));
        decoder.reset();
        assert_eq!(decoder.feed(&ok).unwrap().1.unwrap().raw(), ok);
    }
    let max = raw_fixture(
        Direction::ServerToClient,
        key(8, 77),
        0,
        &vec![0; MAX_FRAME_LENGTH - 16],
    );
    let mut input = max.clone();
    input.extend(&ok);
    let mut d = FrameAssembler::new(Direction::ServerToClient);
    assert_eq!(d.feed(&input[..7]), Ok((7, None)));
    assert_eq!(d.buffered_len(), 7);
    let (used, frame) = d.feed(&input[7..]).unwrap();
    assert_eq!(used, MAX_FRAME_LENGTH - 7);
    assert_eq!(frame.unwrap().raw(), max);
    assert_eq!(d.buffered_len(), 0);
}
