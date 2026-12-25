use dof100_wire::{
    GROUND_PICKUP39_KEY, GROUND_PICKUP43_REPLY_KEY, GroundPickup39Fields, GroundPickup39Shape,
    GroundPickup43ReplyShape, GroundPickup43Request, WireError,
};

#[test]
fn actual_ordinary_item_pickup_request_and_source_derived_n39_shape() {
    // Actual C# NativePickupCargoMySqlRegression run51740551797
    // job159950215857, all27 assertions PASS, exact request key770001.
    // Actual ACK43 len1 success, N39 len19, role1 and saved target121
    // from same fixture's later C19 log. The following exact source
    // builder bytes are derived, not a full raw packet capture.
    let request_bytes = [0xd1, 0xbf, 0x0b, 0];
    let request = GroundPickup43Request::decode(&request_bytes).unwrap();
    assert_eq!(request.object_key_candidate(), 770001);
    assert_eq!(request.raw(), &request_bytes);
    assert!(request.opaque_tail().is_empty());
    assert_eq!(
        GroundPickup43ReplyShape::decode(GROUND_PICKUP43_REPLY_KEY, &[1]).unwrap(),
        GroundPickup43ReplyShape::Success
    );
    let candidate = [
        0xd1, 0xbf, 0x0b, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 121, 0, 0,
    ];
    let result = GroundPickup39Shape::decode(request, &candidate).unwrap();
    assert_eq!(result.raw(), &candidate);
    assert_eq!(
        result.fields(),
        GroundPickup39Fields::Item {
            object_key: 770001,
            reported_picker: 1,
            reported_target_slot: 121,
        }
    );
    assert_eq!(GROUND_PICKUP39_KEY.class, 0);
    assert_eq!(GROUND_PICKUP39_KEY.opcode, 39);
    // The same source reply may appear on a paid retry. No template/new
    // quantity is exposed by this N39 parser and it cannot produce N14.
}

#[test]
fn actual_solo_gold_request_and_source_derived_n39_shape() {
    // Same actual fixture: key770002, role1, amount5. Real length55 and
    // ACK43->N39->wallet14 order confirmed. Bytes from source constructor.
    let request = GroundPickup43Request::decode(&[0xd2, 0xbf, 0x0b, 0]).unwrap();
    let mut candidate = [0; 55];
    candidate[..12].copy_from_slice(&[0xd2, 0xbf, 0x0b, 0, 1, 0, 1, 5, 0, 0, 0, 1]);
    let result = GroundPickup39Shape::decode(request, &candidate).unwrap();
    assert_eq!(result.raw(), &candidate);
    assert_eq!(
        result.fields(),
        GroundPickup39Fields::Gold {
            object_key: 770002,
            reported_picker: 1,
            reported_amount: 5,
        }
    );
}

#[test]
fn wrong_key_unknown_envelope_or_nonordinary_constants_reject() {
    let request_bytes = [0xd1, 0xbf, 0x0b, 0];
    let request = GroundPickup43Request::decode(&request_bytes).unwrap();
    let item = [
        0xd1, 0xbf, 0x0b, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 121, 0, 0,
    ];
    let mut gold = [0; 55];
    gold[..12].copy_from_slice(&[0xd1, 0xbf, 0x0b, 0, 1, 0, 1, 5, 0, 0, 0, 1]);
    for n in 0..4 {
        assert_eq!(
            GroundPickup43Request::decode(&request_bytes[..n]),
            Err(WireError::InvalidBodyLength)
        );
    }
    let opaque = [0xd1, 0xbf, 0x0b, 0, 0xff];
    let other_request = GroundPickup43Request::decode(&opaque).unwrap();
    assert_eq!(other_request.opaque_tail(), &[0xff]);
    assert_eq!(
        GroundPickup39Shape::decode(other_request, &item),
        Err(WireError::InvalidBodyValue)
    );
    for n in [0, 18, 20, 54, 56] {
        assert_eq!(
            GroundPickup39Shape::decode(request, &vec![0; n]),
            Err(WireError::InvalidBodyLength)
        );
    }
    for offset in [0, 6, 13, 14, 15, 18] {
        let mut bad = item;
        bad[offset] ^= 1;
        assert_eq!(
            GroundPickup39Shape::decode(request, &bad),
            Err(WireError::InvalidBodyValue)
        );
    }
    for offset in [0, 6, 11, 12, 19, 20, 54] {
        let mut bad = gold;
        bad[offset] ^= 1;
        assert_eq!(
            GroundPickup39Shape::decode(request, &bad),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        GroundPickup43ReplyShape::decode(GROUND_PICKUP43_REPLY_KEY, &[0, 22, 0]),
        Ok(GroundPickup43ReplyShape::Rejected22)
    );
    assert_eq!(
        GroundPickup43ReplyShape::decode(GROUND_PICKUP43_REPLY_KEY, &[0, 7, 0]),
        Err(WireError::InvalidBodyValue)
    );
}
