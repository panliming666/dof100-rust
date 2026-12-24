use dof100_wire::{
    ACCOUNT_CARGO306_REPLY_KEY, AccountCargo305Reply, AccountCargo305Request, AccountCargo306Reply,
    AccountCargo306Request, Direction, WireError, check_exact, checksum,
};
#[test]
fn exact_empty_c306_request_and_known_replies() {
    assert_eq!(
        AccountCargo306Request::decode(&[]),
        Ok(AccountCargo306Request)
    );
    assert_eq!(AccountCargo306Request.encode(), []);
    for b in [&[0][..], &[1, 2][..], &[0; 9][..]] {
        assert_eq!(
            AccountCargo306Request::decode(b),
            Err(WireError::InvalidBodyLength)
        );
    }
    assert_eq!(AccountCargo306Reply::Accepted.encode(), [1]);
    assert_eq!(AccountCargo306Reply::Rejected.encode(), [0, 20, 0]);
    assert_eq!(
        AccountCargo306Reply::decode(&[1]),
        Ok(AccountCargo306Reply::Accepted)
    );
    assert_eq!(
        AccountCargo306Reply::decode(&[0, 20, 0]),
        Ok(AccountCargo306Reply::Rejected)
    );
    for b in [
        &[][..],
        &[0][..],
        &[0, 20][..],
        &[1, 0][..],
        &[0, 20, 0, 0][..],
    ] {
        assert_eq!(
            AccountCargo306Reply::decode(b),
            Err(WireError::InvalidBodyLength)
        );
    }
    for b in [[0, 1, 0], [0, 20, 1], [2, 20, 0]] {
        assert_eq!(
            AccountCargo306Reply::decode(&b),
            Err(WireError::InvalidBodyValue)
        );
    }
}
fn frame(direction: Direction, class: u8, opcode: u16, body: &[u8]) -> Vec<u8> {
    let h = direction.header_len();
    let mut f = vec![0; h + body.len()];
    let len = f.len() as u32;
    f[0] = class;
    f[1..3].copy_from_slice(&opcode.to_le_bytes());
    f[3..7].copy_from_slice(&len.to_le_bytes());
    f[h..].copy_from_slice(body);
    let crc = checksum(&f[11..]);
    f[7..11].copy_from_slice(&crc.to_le_bytes());
    f
}
#[test]
fn c306_direction_key_and_c305_are_distinct_even_same_body() {
    let c = Direction::ClientToServer;
    let s = Direction::ServerToClient;
    assert_eq!(
        (
            ACCOUNT_CARGO306_REPLY_KEY.class,
            ACCOUNT_CARGO306_REPLY_KEY.opcode
        ),
        (1, 306)
    );
    for class in [0, 1, 7] {
        assert_eq!(
            AccountCargo306Request::inspect(check_exact(c, &frame(c, class, 306, &[])).unwrap()),
            Ok(AccountCargo306Request)
        );
    }
    assert_eq!(
        AccountCargo306Request::inspect(check_exact(c, &frame(c, 0, 305, &[])).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        AccountCargo305Request::inspect(check_exact(c, &frame(c, 0, 306, &[])).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        AccountCargo306Request::inspect(check_exact(s, &frame(s, 1, 306, &[])).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    assert_eq!(
        AccountCargo306Reply::inspect(check_exact(s, &frame(s, 1, 306, &[1])).unwrap()),
        Ok(AccountCargo306Reply::Accepted)
    );
    assert_eq!(
        AccountCargo306Reply::inspect(check_exact(s, &frame(s, 1, 306, &[0, 20, 0])).unwrap()),
        Ok(AccountCargo306Reply::Rejected)
    );
    assert_eq!(
        AccountCargo306Reply::inspect(check_exact(s, &frame(s, 1, 305, &[1])).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        AccountCargo305Reply::inspect(check_exact(s, &frame(s, 1, 306, &[1])).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        AccountCargo306Reply::inspect(check_exact(s, &frame(s, 0, 306, &[1])).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        AccountCargo306Reply::inspect(check_exact(c, &frame(c, 1, 306, &[1])).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
}
