use dof100_wire::{
    Direction, InventoryRow153, SERIA21_REPLY_KEY, Seria21Accepted, Seria21Reply, Seria21Request,
    WireError, check_exact, checksum,
};

const OFFERS: [(u32, u16, u32); 15] = [
    (3033, 363, i32::MAX as u32),
    (3034, 364, i32::MAX as u32),
    (3035, 365, i32::MAX as u32),
    (3036, 366, i32::MAX as u32),
    (1106, 65, i32::MAX as u32),
    (1107, 65, i32::MAX as u32),
    (1108, 65, i32::MAX as u32),
    (1112, 65, i32::MAX as u32),
    (1113, 65, i32::MAX as u32),
    (1114, 65, i32::MAX as u32),
    (2680313, 121, 1000),
    (2680314, 121, 1000),
    (2680328, 121, 1000),
    (2680329, 121, 1000),
    (400330062, 9, 1),
];

fn row(template: u32, slot: u16, quantity: u32) -> InventoryRow153 {
    InventoryRow153 {
        slot,
        template,
        quantity,
        attributes: [0xa5; 143],
    }
}
#[test]
fn exactly_fifteen_original_request_shapes_and_quantity_boundaries() {
    for (item, _, cap) in OFFERS {
        let max = cap.min(u32::from(u16::MAX));
        for quantity in [1, max] {
            let req = Seria21Request { item, quantity };
            let b = req.encode().unwrap();
            assert_eq!(&b[..4], &item.to_le_bytes());
            assert_eq!(&b[4..8], &quantity.to_le_bytes());
            assert_eq!(&b[8..], &[15, 0, 0, 0, 2, 0, 0, 0, 0]);
            assert_eq!(Seria21Request::decode(&b), Ok(req));
            for cut in 0..b.len() {
                assert_eq!(
                    Seria21Request::decode(&b[..cut]),
                    Err(WireError::InvalidBodyLength)
                );
            }
        }
        for quantity in [0, max + 1] {
            assert_eq!(
                Seria21Request { item, quantity }.encode(),
                Err(WireError::InvalidBodyValue)
            );
        }
    }
    for item in [
        0,
        3037,
        490711078,
        490711079,
        490711080,
        400330061,
        u32::MAX,
    ] {
        assert_eq!(
            Seria21Request { item, quantity: 1 }.encode(),
            Err(WireError::InvalidBodyValue)
        );
    }
    let b = Seria21Request {
        item: 1106,
        quantity: 3,
    }
    .encode()
    .unwrap();
    for (at, value) in [(8, 14), (12, 3), (16, 1)] {
        let mut invalid = b;
        invalid[at] = value;
        assert_eq!(
            Seria21Request::decode(&invalid),
            Err(WireError::InvalidBodyValue)
        );
    }
}
#[test]
fn exact_success_body_with_nonzero_cera_and_resulting_stack_not_purchase_delta() {
    let reply = Seria21Reply::Accepted(Seria21Accepted::new(123, 456, row(1106, 65, 17)).unwrap());
    let b = reply.encode();
    assert_eq!(b.len(), 171);
    assert_eq!(
        &b[..27],
        &[
            1, 123, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 200, 1, 0, 0, 65, 0, 82, 4, 0, 0, 17, 0, 0, 0
        ]
    );
    assert_eq!(&b[27..170], &[0xa5; 143]);
    assert_eq!(b[170], 0);
    assert_eq!(Seria21Reply::decode(&b).unwrap(), reply);
    for cut in 0..b.len() {
        assert!(Seria21Reply::decode(&b[..cut]).is_err());
    }
    let mut trailing = b.clone();
    trailing.push(0);
    assert_eq!(
        Seria21Reply::decode(&trailing),
        Err(WireError::InvalidBodyLength)
    );
    for (at, value) in [
        (5, 1),
        (12, 1),
        (170, 1),
        (17, 2),
        (23, 0),
        (4, 128),
        (16, 128),
    ] {
        let mut bad = b.clone();
        bad[at] = value;
        assert_eq!(Seria21Reply::decode(&bad), Err(WireError::InvalidBodyValue));
    }
    assert_eq!(Seria21Reply::Rejected.encode(), [0, 4, 0]);
    assert_eq!(Seria21Reply::decode(&[0, 4, 0]), Ok(Seria21Reply::Rejected));
    for b in [[0, 1, 0], [0, 4, 1], [2, 4, 0]] {
        assert!(Seria21Reply::decode(&b).is_err());
    }
}
#[test]
fn reward_shape_exact_known_item_slot_and_cap_contract() {
    for (item, slot, cap) in OFFERS {
        let reward = row(item, slot, cap);
        let result =
            Seria21Accepted::new(i32::MAX as u32, i32::MAX as u32, reward.clone()).unwrap();
        assert_eq!(
            (result.gold(), result.cera()),
            (i32::MAX as u32, i32::MAX as u32)
        );
        assert_eq!(result.reward(), &reward);
        let reply = Seria21Reply::Accepted(result);
        assert_eq!(Seria21Reply::decode(&reply.encode()).unwrap(), reply);
        assert!(Seria21Accepted::new(0, 0, row(item, slot, 0)).is_err());
        assert!(Seria21Accepted::new(0, 0, row(item, slot, cap + 1)).is_err());
        assert!(Seria21Accepted::new(0, 0, row(item, 0, 1)).is_err());
    }
    for (item, slot) in [
        (1106, 3),
        (1106, 8),
        (1106, 120),
        (2680313, 176),
        (400330062, 64),
    ] {
        assert!(Seria21Accepted::new(0, 0, row(item, slot, 1)).is_ok());
    }
    for (item, slot) in [
        (1106, 9),
        (1106, 121),
        (2680313, 120),
        (2680313, 177),
        (400330062, 65),
        (3033, 364),
    ] {
        assert!(Seria21Accepted::new(0, 0, row(item, slot, 1)).is_err());
    }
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
fn checked_frame_direction_and_key_strict_without_business_authority() {
    let c = Direction::ClientToServer;
    let s = Direction::ServerToClient;
    let req = Seria21Request {
        item: 3033,
        quantity: 1,
    };
    let b = req.encode().unwrap();
    for class in [0, 1, 7] {
        assert_eq!(
            Seria21Request::inspect(check_exact(c, &frame(c, class, 21, &b)).unwrap()),
            Ok(req)
        );
    }
    assert_eq!(
        Seria21Request::inspect(check_exact(c, &frame(c, 0, 25, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        Seria21Request::inspect(check_exact(s, &frame(s, 1, 21, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    assert_eq!((SERIA21_REPLY_KEY.class, SERIA21_REPLY_KEY.opcode), (1, 21));
    let reply = Seria21Reply::Rejected;
    let b = reply.encode();
    assert_eq!(
        Seria21Reply::inspect(check_exact(s, &frame(s, 1, 21, &b)).unwrap()),
        Ok(reply)
    );
    assert_eq!(
        Seria21Reply::inspect(check_exact(s, &frame(s, 0, 21, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        Seria21Reply::inspect(check_exact(c, &frame(c, 1, 21, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
}
