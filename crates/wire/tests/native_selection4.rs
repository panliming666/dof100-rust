use dof100_wire::{
    NATIVE_SELECTION4_NO_PERK_BYTES, NATIVE_SELECTION4_REPLY_KEY, NativeSelection4Refusal,
    NativeSelection4Request, OrdinarySelection4Facts, PreparedOrdinarySelection4Body, WireError,
};

fn fixture() -> OrdinarySelection4Facts {
    OrdinarySelection4Facts {
        ordinary_channel: true,
        channel_type: 22,
        town: 38,
        area: 1,
        x: 450,
        y: 234,
        direction: 5,
        pc_room: 0,
        black_diamond: false,
        pending_story_restoration: false,
        role_id: 0x3456,
        created_utc_seconds: 0x6543_210f,
        fatigue_remaining: 130,
        fatigue_limit: 156,
        tutorial_finished: true,
    }
}

fn hex(input: &str) -> Vec<u8> {
    input
        .split_whitespace()
        .map(|part| u8::from_str_radix(part, 16).unwrap())
        .collect()
}

#[test]
fn original_c4_display_index_and_opaque_tail_not_a_role_id() {
    assert_eq!(NATIVE_SELECTION4_REPLY_KEY.class, 1);
    assert_eq!(NATIVE_SELECTION4_REPLY_KEY.opcode, 4);
    let request = NativeSelection4Request::decode(&[2, 0, 0x56, 0x34, 255]).unwrap();
    assert_eq!(request.roster_index(), 2);
    assert_eq!(request.uninterpreted_tail(), &[0x56, 0x34, 255]);
    // Out-of-range index is still a parsed request, not an authorized role.
    assert_eq!(
        NativeSelection4Request::decode(&[255, 255])
            .unwrap()
            .roster_index(),
        u16::MAX
    );
    assert_eq!(
        NativeSelection4Request::decode(&[0, 0])
            .unwrap()
            .uninterpreted_tail(),
        &[]
    );
    for body in [&[][..], &[1][..]] {
        assert_eq!(
            NativeSelection4Request::decode(body),
            Err(WireError::InvalidBodyLength)
        );
    }
    assert_eq!(
        NativeSelection4Refusal::Unconfirmed1.encode_body(),
        [0, 1, 0]
    );
    assert_eq!(
        NativeSelection4Refusal::Rejected20.encode_body(),
        [0, 20, 0]
    );
}

#[test]
fn source_exact_ordinary_no_perks_full_literal_prepared_body() {
    // Independently transformed actual S100 SelectAck246 (not produced by
    // Rust encoder): current role/creation/fatigue writes, source retains
    // 219B and adds 11B, town patch then removes hardcoded nine-byte premium
    // row. This is the supported prepared body, not authorization or success.
    let expected = hex("
        01 00 00 00 00 0f 21 43 65 56 34 1a 00 9c 00 00 00 00 00 00
        00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00
        ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff
        00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00
        00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00
        ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff
        00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00
        00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00
        ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff
        00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00
        00 00 00 00 00 00 26 00 00 00 00 00 00 00 00 00 01 00 00 00
        00
    ");
    let prepared = PreparedOrdinarySelection4Body::new(fixture()).unwrap();
    assert_eq!(expected.len(), NATIVE_SELECTION4_NO_PERK_BYTES);
    assert_eq!(prepared.body().as_slice(), expected);
    assert_eq!(&prepared.body()[9..11], &[0x56, 0x34]);
    assert_eq!(&prepared.body()[11..15], &[26, 0, 156, 0]);
    assert_eq!(prepared.body()[17], 0);
    assert_eq!(&prepared.body()[206..210], &[38, 0, 0, 0]);
    assert_eq!(prepared.body()[216], 1);
    let mut fresh = fixture();
    fresh.tutorial_finished = false;
    fresh.fatigue_remaining = 156;
    let mut exact_fresh = expected;
    exact_fresh[216] = 0;
    exact_fresh[11] = 0;
    assert_eq!(
        PreparedOrdinarySelection4Body::new(fresh)
            .unwrap()
            .encode_body()
            .as_slice(),
        exact_fresh
    );
}

#[test]
fn rejects_unobserved_or_unsupported_scope_and_narrowing_overflow() {
    let f = fixture();
    // Even a room flag whose ACK premium list would be empty is outside
    // this closed no-perk state. There is no inferred special-channel scope.
    for bad in [
        OrdinarySelection4Facts {
            ordinary_channel: false,
            ..f
        },
        OrdinarySelection4Facts {
            channel_type: 21,
            ..f
        },
        OrdinarySelection4Facts { town: 37, ..f },
        OrdinarySelection4Facts { area: 0, ..f },
        OrdinarySelection4Facts { x: 1677, ..f },
        OrdinarySelection4Facts { y: 222, ..f },
        OrdinarySelection4Facts { direction: 4, ..f },
        OrdinarySelection4Facts { pc_room: 1, ..f },
        OrdinarySelection4Facts { pc_room: 2, ..f },
        OrdinarySelection4Facts { pc_room: 3, ..f },
        OrdinarySelection4Facts {
            black_diamond: true,
            ..f
        },
        OrdinarySelection4Facts {
            pending_story_restoration: true,
            ..f
        },
        OrdinarySelection4Facts { role_id: 0, ..f },
        OrdinarySelection4Facts {
            role_id: 65536,
            ..f
        },
        OrdinarySelection4Facts {
            created_utc_seconds: 0,
            ..f
        },
        OrdinarySelection4Facts {
            created_utc_seconds: -1,
            ..f
        },
        OrdinarySelection4Facts {
            created_utc_seconds: i64::from(u32::MAX) + 1,
            ..f
        },
        OrdinarySelection4Facts {
            fatigue_limit: 65536,
            ..f
        },
        OrdinarySelection4Facts {
            fatigue_remaining: 157,
            ..f
        },
    ] {
        assert_eq!(
            PreparedOrdinarySelection4Body::new(bad),
            Err(WireError::InvalidBodyValue)
        );
    }
    let boundary = OrdinarySelection4Facts {
        role_id: u64::from(u16::MAX),
        created_utc_seconds: i64::from(u32::MAX),
        fatigue_limit: u32::from(u16::MAX),
        fatigue_remaining: 0,
        ..f
    };
    let prepared = PreparedOrdinarySelection4Body::new(boundary).unwrap();
    assert_eq!(&prepared.body()[5..15], &[255; 10]);
}
