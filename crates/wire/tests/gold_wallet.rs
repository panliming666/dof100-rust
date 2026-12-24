use dof100_wire::{
    Direction, GOLD_WALLET14_KEY, GoldWallet14, InventoryNotification, WireError, check_exact,
    checksum,
};

#[test]
fn exact_original_gold_wallet_body_zero_and_signed_max() {
    for gold in [0u32, 1, 0x12345678, i32::MAX as u32] {
        let wallet = GoldWallet14::new(gold).unwrap();
        let bytes = wallet.encode();
        let mut expected = [0u8; 156];
        expected[1] = 1;
        expected[9..13].copy_from_slice(&gold.to_le_bytes());
        assert_eq!(bytes, expected);
        assert_eq!(wallet.total_gold(), gold);
        assert_eq!(GoldWallet14::decode(&bytes), Ok(wallet));
        // 普通 N14 在 slot0 的通用物品行仍不得误接受钱包。
        assert_eq!(
            InventoryNotification::decode(GOLD_WALLET14_KEY, &bytes),
            Err(WireError::InvalidBodyValue)
        );
        for cut in 0..bytes.len() {
            assert_eq!(
                GoldWallet14::decode(&bytes[..cut]),
                Err(WireError::InvalidBodyLength)
            );
        }
    }
    for invalid in [i32::MAX as u32 + 1, u32::MAX] {
        assert_eq!(GoldWallet14::new(invalid), Err(WireError::InvalidBodyValue));
        let mut bytes = GoldWallet14::new(1).unwrap().encode();
        bytes[9..13].copy_from_slice(&invalid.to_le_bytes());
        assert_eq!(
            GoldWallet14::decode(&bytes),
            Err(WireError::InvalidBodyValue)
        );
    }
}
#[test]
fn every_explicit_reserved_byte_and_trailing_byte_rejected() {
    let b = GoldWallet14::new(0).unwrap().encode();
    for at in (0..156).filter(|i| !(9..13).contains(i)) {
        let mut invalid = b;
        invalid[at] ^= 0x80;
        assert_eq!(
            GoldWallet14::decode(&invalid),
            Err(WireError::InvalidBodyValue),
            "at {at}"
        );
    }
    let mut long = b.to_vec();
    long.push(0);
    assert_eq!(
        GoldWallet14::decode(&long),
        Err(WireError::InvalidBodyLength)
    );
}
fn frame(direction: Direction, class: u8, opcode: u16, body: &[u8]) -> Vec<u8> {
    let h = direction.header_len();
    let mut f = vec![0u8; h + body.len()];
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
fn gold_wallet_frame_checks_direction_message_and_crc_not_authority() {
    let c = Direction::ClientToServer;
    let s = Direction::ServerToClient;
    let wallet = GoldWallet14::new(123).unwrap();
    let b = wallet.encode();
    assert_eq!((GOLD_WALLET14_KEY.class, GOLD_WALLET14_KEY.opcode), (0, 14));
    assert_eq!(
        GoldWallet14::inspect(check_exact(s, &frame(s, 0, 14, &b)).unwrap()),
        Ok(wallet)
    );
    assert_eq!(
        GoldWallet14::inspect(check_exact(c, &frame(c, 0, 14, &b)).unwrap()),
        Err(WireError::UnsupportedDirection)
    );
    assert_eq!(
        GoldWallet14::inspect(check_exact(s, &frame(s, 1, 14, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        GoldWallet14::inspect(check_exact(s, &frame(s, 0, 13, &b)).unwrap()),
        Err(WireError::UnsupportedMessage)
    );
    let mut bad = frame(s, 0, 14, &b);
    bad[16 + 9] ^= 1;
    assert_eq!(check_exact(s, &bad), Err(WireError::InvalidChecksum));
}
