use dof100_wire::{
    Direction, InventoryRow153, Production25Accepted, Production25Debit, Production25Reply,
    Production25Request, ROGER_PRODUCTION_REPLY_KEY, WireError, check_exact, checksum,
};

fn sample() -> Production25Reply {
    Production25Reply::Accepted(
        Production25Accepted::new(
            vec![
                Production25Debit {
                    slot: 121,
                    quantity: 2,
                },
                Production25Debit {
                    slot: 122,
                    quantity: 3,
                },
                Production25Debit {
                    slot: 0,
                    quantity: 250,
                },
            ],
            InventoryRow153 {
                slot: 123,
                template: 3134,
                quantity: 5,
                attributes: [0xA5; 143],
            },
        )
        .unwrap(),
    )
}
#[test]
fn all_known_c25_request_shapes_and_truncation() {
    for recipe in (5057..=5085).chain([5101, 5102]) {
        for quantity in [1u16, 65535] {
            let r = Production25Request { recipe, quantity };
            let bytes = r.encode().unwrap();
            assert_eq!(&bytes[..4], &recipe.to_le_bytes());
            assert_eq!(
                &bytes[4..],
                &[1, quantity as u8, (quantity >> 8) as u8, 0, 1]
            );
            assert_eq!(Production25Request::decode(&bytes).unwrap(), r);
            for cut in 0..9 {
                assert_eq!(
                    Production25Request::decode(&bytes[..cut]),
                    Err(WireError::InvalidBodyLength)
                );
            }
        }
    }
    for recipe in [0, 5056, 5086, 5100, 5103, u32::MAX] {
        assert_eq!(
            Production25Request {
                recipe,
                quantity: 1
            }
            .encode(),
            Err(WireError::InvalidBodyValue)
        );
    }
    let valid = Production25Request {
        recipe: 5057,
        quantity: 1,
    }
    .encode()
    .unwrap();
    for (at, value) in [(4, 0), (5, 0), (7, 1), (8, 0)] {
        let mut bad = valid;
        bad[at] = value;
        assert_eq!(
            Production25Request::decode(&bad),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        Production25Request::decode(&[0; 10]),
        Err(WireError::InvalidBodyLength)
    );
}
#[test]
fn fixed_original_split_debits_and_opaque_reward_row() {
    let reply = sample();
    let bytes = reply.encode();
    assert_eq!(bytes.len(), 179);
    assert_eq!(
        &bytes[..36],
        &[
            1, 3, 0, 121, 0, 2, 0, 0, 0, 0, 122, 0, 3, 0, 0, 0, 0, 0, 0, 250, 0, 0, 0, 0, 1, 0,
            123, 0, 62, 12, 0, 0, 5, 0, 0, 0
        ]
    );
    assert_eq!(&bytes[36..], &[0xA5; 143]);
    assert_eq!(Production25Reply::decode(&bytes).unwrap(), reply);
    for cut in 0..bytes.len() {
        assert!(Production25Reply::decode(&bytes[..cut]).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert_eq!(
        Production25Reply::decode(&trailing),
        Err(WireError::InvalidBodyLength)
    );
    assert_eq!(Production25Reply::Rejected.encode(), [0, 1, 0]);
    assert_eq!(
        Production25Reply::decode(&[0, 1, 0]).unwrap(),
        Production25Reply::Rejected
    );
    for body in [[0, 2, 0], [0, 1, 1], [2, 1, 0]] {
        assert!(Production25Reply::decode(&body).is_err());
    }
}
#[test]
fn invalid_count_slot_order_currency_trailer_and_reward_rejected() {
    let bytes = sample().encode();
    for (at, value) in [
        (1, 0),
        (1, 1),
        (1, 58),
        (2, 1),
        (3, 120),
        (3, 177),
        (5, 0),
        (10, 121),
        (10, 120),
        (16, 1),
        (17, 1),
        (19, 0),
        (23, 1),
        (24, 0),
        (25, 1),
        (26, 120),
        (26, 177),
        (28, 0),
        (32, 0),
        (34, 1),
    ] {
        let mut bad = bytes.clone();
        bad[at] = value;
        assert!(
            Production25Reply::decode(&bad).is_err(),
            "accepted index {at} value {value}"
        );
    }
    let many: Vec<_> = (121..=176)
        .map(|slot| Production25Debit { slot, quantity: 1 })
        .chain([Production25Debit {
            slot: 0,
            quantity: 50,
        }])
        .collect();
    let row = InventoryRow153 {
        slot: 176,
        template: 3240,
        quantity: 65535,
        attributes: [7; 143],
    };
    let valid =
        Production25Reply::Accepted(Production25Accepted::new(many.clone(), row.clone()).unwrap());
    assert_eq!(valid.encode().len(), 557);
    assert_eq!(Production25Reply::decode(&valid.encode()).unwrap(), valid);
    let mut too_many = many;
    too_many.insert(
        0,
        Production25Debit {
            slot: 121,
            quantity: 1,
        },
    );
    assert!(Production25Accepted::new(too_many, row).is_err());
}
fn frame(direction: Direction, class: u8, opcode: u16, body: &[u8]) -> Vec<u8> {
    // 离线测试样例，不是实际网络发送或认证。
    let h = direction.header_len();
    let mut f = vec![0u8; h + body.len()];
    f[0] = class;
    f[1..3].copy_from_slice(&opcode.to_le_bytes());
    let length = f.len() as u32;
    f[3..7].copy_from_slice(&length.to_le_bytes());
    f[h..].copy_from_slice(body);
    let crc = checksum(&f[11..]);
    f[7..11].copy_from_slice(&crc.to_le_bytes());
    f
}
#[test]
fn checked_frames_exact_direction_and_message_key_without_authentication() {
    let request = Production25Request {
        recipe: 5057,
        quantity: 1,
    };
    let b = request.encode().unwrap();
    let c = Direction::ClientToServer;
    let s = Direction::ServerToClient;
    for class in [0, 1, 7] {
        assert_eq!(
            Production25Request::inspect(check_exact(c, &frame(c, class, 25, &b)).unwrap())
                .unwrap(),
            request
        );
    }
    assert_eq!(
        Production25Request::inspect(check_exact(c, &frame(c, 0, 19, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        Production25Request::inspect(check_exact(s, &frame(s, 1, 25, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    let reply = sample();
    let b = reply.encode();
    assert_eq!(ROGER_PRODUCTION_REPLY_KEY.class, 1);
    assert_eq!(ROGER_PRODUCTION_REPLY_KEY.opcode, 25);
    assert_eq!(
        Production25Reply::inspect(check_exact(s, &frame(s, 1, 25, &b)).unwrap()).unwrap(),
        reply
    );
    assert_eq!(
        Production25Reply::inspect(check_exact(s, &frame(s, 0, 25, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        Production25Reply::inspect(check_exact(s, &frame(s, 1, 19, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        Production25Reply::inspect(check_exact(c, &frame(c, 1, 25, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
}
