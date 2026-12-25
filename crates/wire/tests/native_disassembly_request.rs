use dof100_wire::{NativeDisassemblyKind, NativeDisassemblyRequest, WireError};

#[test]
fn source_derived_c26_ordinary_and_extractor_shapes_preserve_all_fields() {
    // Independent fixtures derived from original AuctionHouse.cs
    // HandleDisassembleAsync L7390+, not actual captured client packets.
    let npc = [0, 255, 255, 0x11, 0x22, 0x33, 0x44, 2, 64, 0, 9, 0];
    let request = NativeDisassemblyRequest::decode(26, &npc).unwrap();
    assert_eq!(
        request.kind(),
        NativeDisassemblyKind::Ordinary26 {
            reference: u16::MAX,
            opaque_middle: [0x11, 0x22, 0x33, 0x44],
        }
    );
    assert_eq!(request.extractor_slot_candidate(), None);
    assert_eq!(request.equipment_slots(), &[64, 9]);
    assert_eq!(request.raw(), &npc);
    assert_eq!(request.encode(), npc);

    let extractor = [0, 65, 0, 0xaa, 0xbb, 0xcc, 0xdd, 1, 10, 0];
    let request = NativeDisassemblyRequest::decode(26, &extractor).unwrap();
    assert_eq!(
        request.kind(),
        NativeDisassemblyKind::Ordinary26 {
            reference: 65,
            opaque_middle: [0xaa, 0xbb, 0xcc, 0xdd],
        }
    );
    assert_eq!(request.extractor_slot_candidate(), Some(65));
    assert_eq!(request.equipment_slots(), &[10]);
    assert_eq!(request.encode(), extractor);
}

#[test]
fn source_derived_c235_owner_field_and_all_56_distinct_slots() {
    let mut bytes = vec![0x34, 0x12, 0, 56];
    for slot in (9u16..=64).rev() {
        bytes.extend(slot.to_le_bytes());
    }
    let request = NativeDisassemblyRequest::decode(235, &bytes).unwrap();
    assert_eq!(
        request.kind(),
        NativeDisassemblyKind::OwnMachine235 {
            owner_role_candidate: 0x1234,
        }
    );
    assert_eq!(request.extractor_slot_candidate(), None);
    assert_eq!(request.equipment_slots().len(), 56);
    assert_eq!(request.equipment_slots()[0], 64);
    assert_eq!(request.equipment_slots()[55], 9);
    assert_eq!(request.encode(), bytes);
}

#[test]
fn exact_count_length_list_and_selection_slots_or_reject() {
    let valid = [0, 255, 255, 0, 0, 0, 0, 2, 9, 0, 64, 0];
    for n in 0..valid.len() {
        assert_eq!(
            NativeDisassemblyRequest::decode(26, &valid[..n]),
            Err(WireError::InvalidBodyLength)
        );
    }
    let mut trailing = valid.to_vec();
    trailing.push(1);
    assert_eq!(
        NativeDisassemblyRequest::decode(26, &trailing),
        Err(WireError::InvalidBodyLength)
    );
    for count in [0, 57, 255] {
        let mut invalid = valid;
        invalid[7] = count;
        assert_eq!(
            NativeDisassemblyRequest::decode(26, &invalid),
            Err(WireError::InvalidBodyLength)
        );
    }
    for list in [1, 12, 47] {
        let mut invalid = valid;
        invalid[0] = list;
        assert_eq!(
            NativeDisassemblyRequest::decode(26, &invalid),
            Err(WireError::InvalidBodyValue)
        );
    }
    for slot in [0u8, 8, 9, 65] {
        let mut invalid = valid;
        invalid[10] = slot;
        assert_eq!(
            NativeDisassemblyRequest::decode(26, &invalid),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        NativeDisassemblyRequest::decode(235, &[1, 0, 0, 2, 9, 0, 9, 0]),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        NativeDisassemblyRequest::decode(235, &[1, 0, 0, 0]),
        Err(WireError::InvalidBodyLength)
    );
    assert_eq!(
        NativeDisassemblyRequest::decode(235, &[1, 0, 47, 1, 9, 0]),
        Err(WireError::InvalidBodyValue)
    );
    assert_eq!(
        NativeDisassemblyRequest::decode(238, &valid),
        Err(WireError::UnsupportedMessage)
    );
}
