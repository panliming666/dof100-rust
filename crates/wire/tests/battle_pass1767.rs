use dof100_wire::{
    BATTLE_PASS1767_REPLY_KEY, BattlePass1767Intent, BattlePass1767Reply, BattlePass1767Request,
    MessageKey, WireError,
};

fn body(mode: u8, mission: u16, a: i32, b: i32) -> [u8; 29] {
    let mut raw = [0; 29];
    raw[..13].copy_from_slice(&[0xa5; 13]);
    raw[13] = mode;
    raw[14..16].copy_from_slice(&mission.to_le_bytes());
    raw[16..20].copy_from_slice(&a.to_le_bytes());
    raw[20..24].copy_from_slice(&b.to_le_bytes());
    raw
}

#[test]
fn exact_original_payload_echo_and_opaque_prefix() {
    let raw = body(0, 2, i32::MAX, 0);
    let request = BattlePass1767Request::decode(&raw).unwrap();
    assert_eq!(request.encode(), raw);
    assert_eq!(
        request.payload().intent(),
        BattlePass1767Intent::ShopVisit {
            mission_id: 2,
            visit_count: i32::MAX
        }
    );
    let reply = BattlePass1767Reply::Accepted(request.payload());
    let mut echo = vec![1];
    echo.extend_from_slice(&raw[13..]);
    assert_eq!(reply.encode(), echo);
    assert_eq!(echo.len(), 17);
    assert_eq!(
        BattlePass1767Reply::decode(BATTLE_PASS1767_REPLY_KEY, &echo),
        Ok(reply)
    );
    assert_eq!(BattlePass1767Reply::Rejected20.encode(), [0, 20, 0]);
    assert_eq!(
        BattlePass1767Reply::decode(BATTLE_PASS1767_REPLY_KEY, &[0, 20, 0]),
        Ok(BattlePass1767Reply::Rejected20)
    );
    for (cat, index) in [(0, 5), (1, 5), (2, 31)] {
        let req = BattlePass1767Request::decode(&body(1, 2, cat, index)).unwrap();
        assert_eq!(
            req.payload().intent(),
            BattlePass1767Intent::ClaimXp {
                mission_id: 2,
                category: cat as u8,
                index: index as u8,
            }
        );
    }
}

#[test]
fn invalid_mode_fields_tail_lengths_key_and_other_failure_rejected() {
    let mut tail = body(0, 2, 1, 0);
    tail[28] = 1;
    for invalid in [
        tail,
        body(0, 3, 1, 0),
        body(0, 2, 0, 0),
        body(0, 2, -1, 0),
        body(0, 2, 1, 1),
        body(1, 2, -1, 0),
        body(1, 2, 3, 0),
        body(1, 2, 0, -1),
        body(1, 2, 0, 6),
        body(1, 2, 1, 6),
        body(1, 2, 2, 32),
        body(2, 2, 1, 0),
    ] {
        assert_eq!(
            BattlePass1767Request::decode(&invalid),
            Err(WireError::InvalidBodyValue)
        );
    }
    let valid = body(1, 2, 0, 5);
    for n in 0..29 {
        assert_eq!(
            BattlePass1767Request::decode(&valid[..n]),
            Err(WireError::InvalidBodyLength)
        );
    }
    let mut longer = valid.to_vec();
    longer.push(0);
    assert_eq!(
        BattlePass1767Request::decode(&longer),
        Err(WireError::InvalidBodyLength)
    );
    assert_eq!(
        BattlePass1767Reply::decode(
            MessageKey {
                class: 0,
                opcode: 1767
            },
            &[0, 20, 0]
        ),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        BattlePass1767Reply::decode(BATTLE_PASS1767_REPLY_KEY, &[0, 7, 0]),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        BattlePass1767Reply::decode(BATTLE_PASS1767_REPLY_KEY, &[1; 17]),
        Err(WireError::InvalidBodyValue)
    );
}
