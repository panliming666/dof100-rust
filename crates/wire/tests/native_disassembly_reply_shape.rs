use dof100_wire::{
    NativeDisassemblyGrantRow, NativeDisassemblyReplyShape, NativeDisassemblyRequest,
    NativeOwnMachineReplyFields, WireError,
};

// These are independent synthetic byte fixtures derived from the original
// C# reply builder, not real captured C26/C235 success responses.
const C26_REQUEST: [u8; 12] = [0, 255, 255, 0x11, 0x22, 0x33, 0x44, 2, 64, 0, 9, 0];
const C26_REPLY: [u8; 40] = [
    1, 2, 64, 0, 9, 0, 0, 255, 255, 3,
    // Two independent 3037 grants to the same original fixed position367.
    0x6f, 1, 0xdd, 0x0b, 0, 0, 5, 0, 0, 0, 0x6f, 1, 0xdd, 0x0b, 0, 0, 7, 0, 0, 0,
    // Independent ordinary non-pool grant, not an account balance.
    121, 0, 0x62, 0x0c, 0, 0, 1, 0, 0, 0,
];

#[test]
fn original_c26_success_shape_retains_repeated_slot_grants_in_order() {
    let request = NativeDisassemblyRequest::decode(26, &C26_REQUEST).unwrap();
    let result = NativeDisassemblyReplyShape::decode(&request, &C26_REPLY).unwrap();
    assert_eq!(result.raw(), &C26_REPLY);
    assert_eq!(result.own_machine_fields(), None);
    assert_eq!(
        result.grants_in_source_order(),
        &[
            NativeDisassemblyGrantRow {
                slot: 367,
                item: 3037,
                granted: 5
            },
            NativeDisassemblyGrantRow {
                slot: 367,
                item: 3037,
                granted: 7
            },
            NativeDisassemblyGrantRow {
                slot: 121,
                item: 3170,
                granted: 1
            },
        ]
    );
}

#[test]
fn original_c235_only_has_two_trailing_reported_fields() {
    let request_bytes = [0x34, 0x12, 0, 1, 10, 0];
    let request = NativeDisassemblyRequest::decode(235, &request_bytes).unwrap();
    let reply = [
        1, 1, 10, 0, 0, 0x34, 0x12, 1, 0x70, 1, 0xbe, 0x0c, 0, 0, 3, 0, 0, 0, 0x78, 0x56, 0x34,
        0x12, 0x22, 0, 0, 0,
    ];
    let result = NativeDisassemblyReplyShape::decode(&request, &reply).unwrap();
    assert_eq!(result.raw(), &reply);
    assert_eq!(
        result.grants_in_source_order(),
        &[NativeDisassemblyGrantRow {
            slot: 368,
            item: 3262,
            granted: 3
        }]
    );
    assert_eq!(
        result.own_machine_fields(),
        Some(NativeOwnMachineReplyFields {
            reported_gold: 0x12345678,
            reported_durability: 0x22,
        })
    );
    assert_eq!(
        NativeDisassemblyReplyShape::decode(&request, &reply[..18]),
        Err(WireError::InvalidBodyLength)
    );
    let mut extra = C26_REPLY.to_vec();
    extra.extend([0; 8]);
    let ordinary = NativeDisassemblyRequest::decode(26, &C26_REQUEST).unwrap();
    assert_eq!(
        NativeDisassemblyReplyShape::decode(&ordinary, &extra),
        Err(WireError::InvalidBodyLength)
    );
}

#[test]
fn wrong_request_echo_incomplete_rows_or_invalid_grants_are_not_valid_shapes() {
    let request = NativeDisassemblyRequest::decode(26, &C26_REQUEST).unwrap();
    for n in 0..C26_REPLY.len() {
        assert!(NativeDisassemblyReplyShape::decode(&request, &C26_REPLY[..n]).is_err());
    }
    for (offset, byte) in [(0, 0), (1, 1), (2, 9), (4, 64), (6, 12), (7, 1)] {
        let mut bad = C26_REPLY;
        bad[offset] = byte;
        assert_eq!(
            NativeDisassemblyReplyShape::decode(&request, &bad),
            Err(WireError::InvalidBodyValue)
        );
    }
    let mut bad = C26_REPLY;
    bad[9] = 0;
    assert_eq!(
        NativeDisassemblyReplyShape::decode(&request, &bad),
        Err(WireError::InvalidBodyLength)
    );
    let mut bad = C26_REPLY;
    bad[12..16].fill(0);
    assert_eq!(
        NativeDisassemblyReplyShape::decode(&request, &bad),
        Err(WireError::InvalidBodyValue)
    );
    for granted in [0u32, 0x80000000] {
        let mut bad = C26_REPLY;
        bad[16..20].copy_from_slice(&granted.to_le_bytes());
        assert_eq!(
            NativeDisassemblyReplyShape::decode(&request, &bad),
            Err(WireError::InvalidBodyValue)
        );
    }
}
