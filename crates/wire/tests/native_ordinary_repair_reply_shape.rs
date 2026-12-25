use dof100_wire::{
    GoldWallet14, NATIVE_ORDINARY_REPAIR_ACK23_KEY, NATIVE_ORDINARY_REPAIR_FAIL17_BODY,
    NativeOrdinaryRepairReplyFacts, NativeOrdinaryRepairReplyShape as Shape,
    NativeOrdinaryRepairReplyTarget as Target, WireError as E,
};

// Source-derived builder goldens (not raw capture): C# actual run51675235491
// job159737053513, original single fixture a8ce1f5b (9 checks) and full
// fixture 02481cfb (10 checks). Both compare original RepairSuccess body
// exactly. Single actual price source 640/grade1/max45/current20 yields
// fee18 and gold99982. Full actual logged control gold9918340.
const SINGLE: [u8; 10] = [1, 0x8e, 0x86, 1, 0, 0, 9, 0, 0, 0];
const ALL: [u8; 10] = [1, 0x84, 0x57, 0x97, 0, 0, 0xff, 0xff, 0, 0];

fn facts(gold_after: u32, target: Target) -> NativeOrdinaryRepairReplyFacts {
    NativeOrdinaryRepairReplyFacts { gold_after, target }
}

#[test]
fn actual_original_single_and_full_repair_source_derived_goldens() {
    assert_eq!(NATIVE_ORDINARY_REPAIR_ACK23_KEY.class, 1);
    assert_eq!(NATIVE_ORDINARY_REPAIR_ACK23_KEY.opcode, 23);
    for (observed, golden) in [
        (facts(99982, Target::Bag(9)), SINGLE),
        (facts(9918340, Target::All), ALL),
    ] {
        let shape = Shape::from_observed(observed).unwrap();
        assert_eq!(shape.encode_body(), golden);
        assert_eq!(Shape::decode_body(&golden).unwrap().facts(), observed);
    }
    // Actual raw duplicate/ambiguous target failures printed by source.
    assert_eq!(NATIVE_ORDINARY_REPAIR_FAIL17_BODY, [0, 17, 0]);
    assert_eq!(
        Shape::decode_body(&NATIVE_ORDINARY_REPAIR_FAIL17_BODY),
        Err(E::InvalidBodyLength)
    );
}

#[test]
fn explicitly_observed_already_full_or_paid_balance_not_a_payment_claim() {
    // Original already-full source returns only ACK, no write. This
    // descriptive shape does not assert a new commit occurred.
    let full = facts(100, Target::Bag(9));
    assert_eq!(
        Shape::decode_body(&Shape::from_observed(full).unwrap().encode_body())
            .unwrap()
            .facts(),
        full
    );
    for actor in [12, 14, 15, 16, 17, 18] {
        let observed = facts(0, Target::WornStarter(actor));
        let body = Shape::from_observed(observed).unwrap().encode_body();
        assert_eq!(body[5], 3);
        assert_eq!(u16::from_le_bytes([body[6], body[7]]), actor);
        assert_eq!(Shape::decode_body(&body).unwrap().facts(), observed);
    }
    // Gold is separately sourced. Existing helper can express the explicitly
    // observed full repair post-commit gold, with no claim that this shape
    // always produces an N14 (already-full source does not).
    let gold = GoldWallet14::new(9918340).unwrap().encode();
    assert_eq!(&gold[9..13], &[0x84, 0x57, 0x97, 0]);
}

#[test]
fn invalid_gold_reserved_target_and_other_containers_are_rejected() {
    for target in [
        Target::Bag(0),
        Target::Bag(2),
        Target::Bag(65),
        Target::Bag(u16::MAX),
        Target::WornStarter(11),
        Target::WornStarter(13),
        Target::WornStarter(u16::MAX),
    ] {
        assert_eq!(
            Shape::from_observed(facts(0, target)),
            Err(E::InvalidBodyValue)
        );
    }
    assert_eq!(
        Shape::from_observed(facts(i32::MAX as u32 + 1, Target::All)),
        Err(E::InvalidBodyValue)
    );
    for offset in [0, 5, 8, 9] {
        let mut b = SINGLE;
        b[offset] = 0x80;
        assert_eq!(Shape::decode_body(&b), Err(E::InvalidBodyValue));
    }
    let mut b = ALL;
    b[5] = 3;
    assert_eq!(Shape::decode_body(&b), Err(E::InvalidBodyValue));
    let mut b = SINGLE;
    b[4] = 0xff;
    assert_eq!(Shape::decode_body(&b), Err(E::InvalidBodyValue));
    assert_eq!(Shape::decode_body(&ALL[..9]), Err(E::InvalidBodyLength));
    let mut trailing = ALL.to_vec();
    trailing.push(0);
    assert_eq!(Shape::decode_body(&trailing), Err(E::InvalidBodyLength));
}
