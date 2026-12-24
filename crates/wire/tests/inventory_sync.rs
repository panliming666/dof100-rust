use dof100_wire::{
    Direction, InventoryNotification as N, InventoryRow153 as Row, MAX_FRAME_LENGTH, MainBag13,
    MessageKey, ROW_LENGTH, SERVER_HEADER_LENGTH, WireError, parse_exact,
};
fn row(slot: u16, template: u32, quantity: u32) -> Row {
    let mut attributes = [0; 143];
    attributes[2] = 0x48;
    attributes[142] = 0xff;
    Row {
        slot,
        template,
        quantity,
        attributes,
    }
}
fn main_rows() -> Vec<Row> {
    vec![
        row(0, 0, 0x12345678),
        row(1, 1, 0x1234),
        row(9, 400330062, 1),
        row(65, 1106, 2),
    ]
}
fn key(opcode: u16) -> MessageKey {
    MessageKey { class: 0, opcode }
}
#[test]
fn wire_main13_exact_rows_little_endian_and_opaque_roundtrip() {
    let r = main_rows();
    let n = N::MainBag(MainBag13::new(8, r.clone()).unwrap());
    let b = n.encode().unwrap();
    assert_eq!(
        &b[..15],
        &[0, 8, 0, 4, 0, 0, 0, 0, 0, 0, 0, 0x78, 0x56, 0x34, 0x12]
    );
    assert_eq!(b.len(), 5 + 4 * 153);
    assert_eq!(&b[5 + 2 * 153..5 + 2 * 153 + 10], &r[2].encode()[..10]);
    assert_eq!(b[5 + 2 * 153 + 12], 0x48);
    assert_eq!(b[5 + 3 * 153 - 1], 0xff);
    assert_eq!(N::decode(n.key(), &b), Ok(n));
}
#[test]
fn wire_main13_rejects_count_length_duplicate_wallet_wrong_order_and_overlong() {
    let base = main_rows();
    let n = N::MainBag(MainBag13::new(0, base.clone()).unwrap());
    let b = n.encode().unwrap();
    for len in 0..b.len() {
        assert!(N::decode(key(13), &b[..len]).is_err());
    }
    let mut extra = b.clone();
    extra.push(0);
    assert_eq!(
        N::decode(key(13), &extra),
        Err(WireError::InvalidBodyLength)
    );
    let mut wrong = b.clone();
    wrong[3] = 5;
    assert_eq!(
        N::decode(key(13), &wrong),
        Err(WireError::InvalidBodyLength)
    );
    let mut wrong = b.clone();
    wrong[0] = 3;
    assert_eq!(
        N::decode(key(13), &wrong),
        Err(WireError::UnsupportedMessage)
    );
    for bad in [
        vec![],
        vec![row(0, 0, 5)],
        vec![row(0, 0, 5), row(1, 2, 0)],
        vec![
            row(0, 0, 5),
            row(1, 1, 0),
            row(2, 400330062, 1),
            row(2, 1106, 5),
        ],
        vec![row(0, 0, 5), row(1, 1, 0), row(4, 1106, 2), row(3, 1106, 1)],
        vec![row(0, 0, 5), row(1, 1, 0), Row::cleared(4)],
    ] {
        assert_eq!(MainBag13::new(0, bad), Err(WireError::InvalidBodyValue));
    }
    let count = (MAX_FRAME_LENGTH - SERVER_HEADER_LENGTH - 5) / ROW_LENGTH + 1;
    assert_eq!(
        MainBag13::new(0, vec![row(0, 0, 0); count]),
        Err(WireError::FrameTooLarge)
    );
}
#[test]
fn wire_n14_cleared_bag_and_title_only_exact_156_and_strict_flags() {
    for n in [
        N::BagDelta(Row::cleared(9)),
        N::BagDelta(row(65, 1106, 2)),
        N::WornTitleDelta(Row::cleared(13)),
        N::WornTitleDelta(row(13, 400330062, 1)),
    ] {
        let b = n.encode().unwrap();
        assert_eq!(b.len(), 156);
        assert_eq!(&b[1..3], &[1, 0]);
        assert_eq!(N::decode(key(14), &b), Ok(n));
        for i in 0..b.len() {
            assert!(N::decode(key(14), &b[..i]).is_err())
        }
        let mut bad = b.clone();
        bad[1] = 2;
        assert_eq!(N::decode(key(14), &bad), Err(WireError::InvalidBodyValue));
        let mut extra = b;
        extra.extend([0; 12]);
        assert_eq!(
            N::decode(key(14), &extra),
            Err(WireError::InvalidBodyLength)
        );
    }
    let mut bad = Row::cleared(13);
    bad.attributes[0] = 1;
    assert_eq!(
        N::WornTitleDelta(bad).encode(),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        N::WornTitleDelta(row(14, 400330062, 1)).encode(),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        N::WornTitleDelta(row(13, 400330063, 1)).encode(),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        N::WornTitleDelta(row(13, 400330062, 2)).encode(),
        Err(WireError::InvalidBodyValue)
    );
}
#[test]
fn wire_inventory_frame_requires_server_direction_class_and_uncompressed_extension() {
    let n = N::BagDelta(Row::cleared(9));
    let b = n.encode().unwrap();
    let build = |direction: Direction, class: u8, ext: u8| {
        let mut f = vec![0; direction.header_len()];
        f[0] = class;
        f[1..3].copy_from_slice(&14u16.to_le_bytes());
        let len = i32::try_from(f.len() + b.len()).unwrap();
        f[3..7].copy_from_slice(&len.to_le_bytes());
        if direction == Direction::ServerToClient {
            f[15] = ext;
        }
        f.extend_from_slice(&b);
        f
    };
    for (direction, class, ext, expected) in [
        (Direction::ServerToClient, 0, 0, Ok(n)),
        (
            Direction::ServerToClient,
            1,
            0,
            Err(WireError::UnsupportedMessage),
        ),
        (
            Direction::ServerToClient,
            0,
            1,
            Err(WireError::UnsupportedExtension),
        ),
        (
            Direction::ClientToServer,
            0,
            0,
            Err(WireError::UnsupportedDirection),
        ),
    ] {
        let f = build(direction, class, ext);
        assert_eq!(
            parse_exact(direction, &f)
                .unwrap()
                .inspect_inventory_notification(),
            expected
        );
    }
}
