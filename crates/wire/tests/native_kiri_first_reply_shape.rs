use dof100_wire::{
    FixedMaterialProjectionScope, GoldWallet14, InventoryNotification, InventoryRow153,
    NATIVE_FIXED_MATERIAL_WIRE_SLOTS, NATIVE_KIRI_FIRST_ACK80_KEY, NATIVE_KIRI_FIRST_FAIL19_BODY,
    NativeKiriFirstReplyFacts, NativeKiriFirstReplyPosition as Position,
    NativeKiriFirstReplyShape as Shape, PreparedFixedMaterialBagRows, WireError as E,
};

// Exact source-derived bodies independently checked by C# synthetic C80
// fixture SequenceEqual: tests/NativeReinforcementDurabilityRegression/
// Program.cs bc405088, real run51750401101/job159981749844, 45 assertions.
// No raw original client capture or actual Rust transaction.
const BAG: [u8; 27] = [
    1, 0, 0x6f, 1, 90, 0, 0, 0, 0xff, 0xff, 0, 0, 0, 1, 0, 9, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0,
    0, 0, 0,
];
const WORN: [u8; 27] = [
    1, 0, 0x6f, 1, 90, 0, 0, 0, 0xff, 0xff, 0, 0, 0, 1, 3, 12, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0,
    0, 0, 0,
];

fn facts(target: Position) -> NativeKiriFirstReplyFacts {
    NativeKiriFirstReplyFacts {
        method: 0,
        material_slot: 367,
        material_remaining: 90,
        protection_slot: None,
        protection_consumed: false,
        previous_upgrade: 0,
        result: 0,
        current_upgrade: 1,
        target,
    }
}

#[test]
fn source_derived_exact_27_byte_bag_and_worn_golden_shapes() {
    assert_eq!(NATIVE_KIRI_FIRST_ACK80_KEY.class, 1);
    assert_eq!(NATIVE_KIRI_FIRST_ACK80_KEY.opcode, 80);
    for (target, golden) in [(Position::Bag(9), BAG), (Position::WornWeapon, WORN)] {
        let expected = facts(target);
        let shape = Shape::from_observed(expected).unwrap();
        assert_eq!(shape.encode_body(), golden);
        assert_eq!(Shape::decode_body(&golden).unwrap().facts(), expected);
    }
    // Isolated actual Packets.Fail(19) body. Not a successful C80 shape or
    // a decision to deny anything.
    assert_eq!(NATIVE_KIRI_FIRST_FAIL19_BODY, [0, 19, 0]);
    assert_eq!(
        Shape::decode_body(&NATIVE_KIRI_FIRST_FAIL19_BODY),
        Err(E::InvalidBodyLength)
    );
}

#[test]
fn exact_closed_source_facts_other_methods_guard_and_unknown_results_reject() {
    let valid = facts(Position::Bag(9));
    for changed in [
        NativeKiriFirstReplyFacts { method: 1, ..valid },
        NativeKiriFirstReplyFacts {
            material_slot: 121,
            ..valid
        },
        NativeKiriFirstReplyFacts {
            protection_slot: Some(10),
            ..valid
        },
        NativeKiriFirstReplyFacts {
            protection_consumed: true,
            ..valid
        },
        NativeKiriFirstReplyFacts {
            previous_upgrade: 1,
            ..valid
        },
        NativeKiriFirstReplyFacts { result: 1, ..valid },
        NativeKiriFirstReplyFacts {
            current_upgrade: 2,
            ..valid
        },
        NativeKiriFirstReplyFacts {
            target: Position::Bag(2),
            ..valid
        },
        NativeKiriFirstReplyFacts {
            target: Position::Bag(65),
            ..valid
        },
        NativeKiriFirstReplyFacts {
            material_remaining: i32::MAX as u32 + 1,
            ..valid
        },
    ] {
        assert_eq!(Shape::from_observed(changed), Err(E::InvalidBodyValue));
    }
    // A committed exact source quantity can become zero; not a positive
    // grant or inferred current balance from a pending plan.
    let zero = NativeKiriFirstReplyFacts {
        material_remaining: 0,
        ..valid
    };
    let shape = Shape::from_observed(zero).unwrap();
    assert_eq!(&shape.encode_body()[4..8], &[0; 4]);
    assert_eq!(
        Shape::decode_body(&shape.encode_body()).unwrap().facts(),
        zero
    );
}

#[test]
fn strict_shape_rejects_corrupt_reserved_fields_and_invalid_target() {
    for index in [
        0, 1, 2, 3, 8, 9, 10, 11, 12, 13, 14, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26,
    ] {
        let mut invalid = BAG;
        invalid[index] ^= 0x80;
        assert_eq!(Shape::decode_body(&invalid), Err(E::InvalidBodyValue));
    }
    let mut invalid = WORN;
    invalid[15] = 11; // internal slot cannot replace native actor12
    assert_eq!(Shape::decode_body(&invalid), Err(E::InvalidBodyValue));
    let mut invalid = BAG;
    invalid[15] = 0;
    assert_eq!(Shape::decode_body(&invalid), Err(E::InvalidBodyValue));
    assert_eq!(Shape::decode_body(&BAG[..26]), Err(E::InvalidBodyLength));
    let mut trailing = BAG.to_vec();
    trailing.push(0);
    assert_eq!(Shape::decode_body(&trailing), Err(E::InvalidBodyLength));
}

fn observed_pool(scope: FixedMaterialProjectionScope, cubes: u32) -> PreparedFixedMaterialBagRows {
    // Explicit complete canonical plain pool row observations in the closed
    // synthetic data fixture, not inferred from C80 success or copied from
    // role inventory. Only the observed 3037 row changes.
    PreparedFixedMaterialBagRows::new(
        scope,
        NATIVE_FIXED_MATERIAL_WIRE_SLOTS.map(|(slot, template)| InventoryRow153 {
            slot,
            template,
            quantity: if template == 3037 { cubes } else { 0 },
            attributes: [0; 143],
        }),
    )
    .unwrap()
}

#[test]
fn existing_wire_helpers_project_explicit_plain_pool_delta_and_gold_separately() {
    let before_scope = FixedMaterialProjectionScope {
        owner_id: 2,
        role_id: 3,
        account_revision: 9,
        role_revision: 80,
    };
    let before = observed_pool(before_scope, 100);
    let after = observed_pool(
        FixedMaterialProjectionScope {
            account_revision: 10,
            role_revision: 81,
            ..before_scope
        },
        90,
    );
    let deltas = after.changed_deltas(&before).unwrap();
    assert_eq!(deltas.len(), 1);
    let InventoryNotification::BagDelta(ref row) = deltas[0] else {
        panic!("original fixed material count delta");
    };
    assert_eq!((row.slot, row.template, row.quantity), (367, 3037, 90));
    let body = deltas[0].encode().unwrap();
    assert_eq!(body.len(), 156);
    assert_eq!(
        &body[..13],
        &[0, 1, 0, 0x6f, 1, 0xdd, 0x0b, 0, 0, 90, 0, 0, 0]
    );
    assert!(body[13..].iter().all(|&byte| byte == 0));

    // The actual C# fixture asserts committed 1_000_000 -> 645400.
    // Gold is a separately observed balance, never calculated from shape.
    let gold = GoldWallet14::new(645400).unwrap().encode();
    assert_eq!(&gold[9..13], &[0x18, 0xd9, 0x09, 0]);
    assert_eq!(gold[1], 1);
    assert!(gold[13..].iter().all(|&byte| byte == 0));
    // These independent rows do not construct the missing target N14
    // attribute projection, optional pass refresh or N2 full reply.
}
