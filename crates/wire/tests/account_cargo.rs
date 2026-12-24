use dof100_wire::{
    ACCOUNT_CARGO13_KEY, ACCOUNT_CARGO305_REPLY_KEY, AccountCargo305Reply, AccountCargo305Request,
    Direction, InitialAccountCargo13, InventoryRow153, WireError, check_exact, checksum,
};

fn row() -> InventoryRow153 {
    InventoryRow153 {
        slot: 0,
        template: 3037,
        quantity: 7,
        attributes: [0xa5; 143],
    }
}
#[test]
fn c305_exact_empty_request_and_reply_bytes() {
    assert_eq!(
        AccountCargo305Request::decode(&[]),
        Ok(AccountCargo305Request)
    );
    assert_eq!(AccountCargo305Request.encode(), []);
    for body in [&[0][..], &[1, 2][..], &[0; 9][..]] {
        assert_eq!(
            AccountCargo305Request::decode(body),
            Err(WireError::InvalidBodyLength)
        );
    }
    for (reply, bytes) in [
        (AccountCargo305Reply::Accepted, &[1][..]),
        (AccountCargo305Reply::Rejected, &[0, 20, 0][..]),
    ] {
        assert_eq!(reply.encode(), bytes);
        assert_eq!(AccountCargo305Reply::decode(bytes), Ok(reply));
    }
    for body in [
        &[][..],
        &[0][..],
        &[0, 20][..],
        &[1, 0][..],
        &[0, 20, 0, 0][..],
    ] {
        assert_eq!(
            AccountCargo305Reply::decode(body),
            Err(WireError::InvalidBodyLength)
        );
    }
    for body in [[0, 1, 0], [0, 20, 1], [2, 20, 0]] {
        assert_eq!(
            AccountCargo305Reply::decode(&body),
            Err(WireError::InvalidBodyValue)
        );
    }
}
#[test]
fn container12_known_header_and_explicit_nonempty_row_bytes() {
    for (cap, gold) in [(0, 0), (1, 0), (1, 0x12345678)] {
        let cargo = InitialAccountCargo13::new(cap, gold, vec![]).unwrap();
        let mut expected = vec![12];
        expected.extend(cap.to_le_bytes());
        expected.extend(gold.to_le_bytes());
        expected.extend([0, 0]);
        assert_eq!(cargo.encode(), expected);
        assert_eq!(InitialAccountCargo13::decode(&expected), Ok(cargo));
    }
    let cargo = InitialAccountCargo13::new(1, 123, vec![row()]).unwrap();
    let bytes = cargo.encode();
    assert_eq!(bytes.len(), 162);
    assert_eq!(
        &bytes[..19],
        &[
            12, 1, 0, 123, 0, 0, 0, 1, 0, 0, 0, 221, 11, 0, 0, 7, 0, 0, 0
        ]
    );
    assert_eq!(&bytes[19..], &[0xa5; 143]);
    assert_eq!(InitialAccountCargo13::decode(&bytes), Ok(cargo));
    for cut in 0..bytes.len() {
        assert!(InitialAccountCargo13::decode(&bytes[..cut]).is_err());
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert_eq!(
        InitialAccountCargo13::decode(&trailing),
        Err(WireError::InvalidBodyLength)
    );
}
#[test]
fn container12_out_of_scope_capacity_invalid_rows_gold_and_large_count_are_rejected() {
    assert_eq!(
        InitialAccountCargo13::new(8, 0, vec![]),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        InitialAccountCargo13::new(0, 1, vec![]),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        InitialAccountCargo13::new(0, 0, vec![row()]),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        InitialAccountCargo13::new(1, 0, vec![row(), row()]),
        Err(WireError::InvalidBodyValue)
    );
    for invalid in [
        InventoryRow153 { slot: 1, ..row() },
        InventoryRow153 {
            template: 0,
            ..row()
        },
        InventoryRow153 {
            template: 1,
            ..row()
        },
        InventoryRow153::cleared(0),
        InventoryRow153 {
            quantity: 0,
            ..row()
        },
    ] {
        assert_eq!(
            InitialAccountCargo13::new(1, 0, vec![invalid]),
            Err(WireError::InvalidBodyValue)
        );
    }
    let bytes = InitialAccountCargo13::new(1, 0, vec![row()])
        .unwrap()
        .encode();
    for (at, value, error) in [
        (0, 2, WireError::UnsupportedMessage),
        (1, 8, WireError::UnsupportedMessage),
        (7, 255, WireError::InvalidBodyValue),
        (8, 255, WireError::InvalidBodyValue),
        (9, 1, WireError::InvalidBodyValue),
        (15, 0, WireError::InvalidBodyValue),
    ] {
        let mut invalid = bytes.clone();
        invalid[at] = value;
        assert_eq!(InitialAccountCargo13::decode(&invalid), Err(error));
    }
}
fn frame(direction: Direction, class: u8, opcode: u16, body: &[u8]) -> Vec<u8> {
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
fn checked_frame_direction_and_key_only_not_authorization() {
    let c = Direction::ClientToServer;
    let s = Direction::ServerToClient;
    for class in [0, 1, 7] {
        assert_eq!(
            AccountCargo305Request::inspect(check_exact(c, &frame(c, class, 305, &[])).unwrap()),
            Ok(AccountCargo305Request)
        );
    }
    assert_eq!(
        AccountCargo305Request::inspect(check_exact(c, &frame(c, 0, 306, &[])).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        AccountCargo305Request::inspect(check_exact(s, &frame(s, 1, 305, &[])).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    assert_eq!(
        (
            ACCOUNT_CARGO305_REPLY_KEY.class,
            ACCOUNT_CARGO305_REPLY_KEY.opcode
        ),
        (1, 305)
    );
    assert_eq!(
        (ACCOUNT_CARGO13_KEY.class, ACCOUNT_CARGO13_KEY.opcode),
        (0, 13)
    );
    assert_eq!(
        AccountCargo305Reply::inspect(check_exact(s, &frame(s, 1, 305, &[1])).unwrap()),
        Ok(AccountCargo305Reply::Accepted)
    );
    assert_eq!(
        AccountCargo305Reply::inspect(check_exact(s, &frame(s, 0, 305, &[1])).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        AccountCargo305Reply::inspect(check_exact(c, &frame(c, 1, 305, &[1])).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    let cargo = InitialAccountCargo13::new(1, 9, vec![row()]).unwrap();
    let b = cargo.encode();
    assert_eq!(
        InitialAccountCargo13::inspect(check_exact(s, &frame(s, 0, 13, &b)).unwrap()),
        Ok(cargo)
    );
    assert_eq!(
        InitialAccountCargo13::inspect(check_exact(s, &frame(s, 1, 13, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        InitialAccountCargo13::inspect(check_exact(s, &frame(s, 0, 14, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        InitialAccountCargo13::inspect(check_exact(c, &frame(c, 0, 13, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
}
