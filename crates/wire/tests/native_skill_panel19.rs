use dof100_wire::{
    NATIVE_SKILL_PANEL19_KEY, NativeSkillPanel19Row, OrdinarySkillPanel19Facts,
    PreparedOrdinarySkillPanel19, WireError,
};

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|part| u8::from_str_radix(part, 16).unwrap())
        .collect()
}

fn facts(rows: &[NativeSkillPanel19Row]) -> OrdinarySkillPanel19Facts<'_> {
    OrdinarySkillPanel19Facts {
        available_sp: 0,
        available_tp: 0,
        display_rows: rows,
        observed_custom_commands: Some(&[]),
    }
}

#[test]
fn two_actual_csharp_n19_oracles_preserve_both_style_messages() {
    // Real isolated synthetic MySQL entry oracle run51716557836,
    // job159872911173, gzip CRC/ISIZE checked, index101 N19.
    // Source-derived field extraction (not a Rust model's fresh role list).
    let job9 = [
        NativeSkillPanel19Row {
            slot: 0,
            skill: 118,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 1,
            skill: 119,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 2,
            skill: 120,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 3,
            skill: 121,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 4,
            skill: 122,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 5,
            skill: 123,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 6,
            skill: 169,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 7,
            skill: 46,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 8,
            skill: 5,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 9,
            skill: 8,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 10,
            skill: 108,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 11,
            skill: 190,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 102,
            skill: 172,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 103,
            skill: 173,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 104,
            skill: 187,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 105,
            skill: 196,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 106,
            skill: 170,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 107,
            skill: 33,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 108,
            skill: 174,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 109,
            skill: 197,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 110,
            skill: 511,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 111,
            skill: 501,
            rank: 1,
        },
    ];
    let job10 = [
        NativeSkillPanel19Row {
            slot: 0,
            skill: 169,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 1,
            skill: 250,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 2,
            skill: 190,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 102,
            skill: 174,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 103,
            skill: 501,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 104,
            skill: 196,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 105,
            skill: 511,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 106,
            skill: 131,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 107,
            skill: 133,
            rank: 1,
        },
        NativeSkillPanel19Row {
            slot: 108,
            skill: 91,
            rank: 1,
        },
    ];
    let raw9 = hex("
        86 01 00 00 08 13 12 bf 01 08 00 10 00 1a 06 08 00 10 76 18
        01 1a 06 08 01 10 77 18 01 1a 06 08 02 10 78 18 01 1a 06 08
        03 10 79 18 01 1a 06 08 04 10 7a 18 01 1a 06 08 05 10 7b 18
        01 1a 07 08 06 10 a9 01 18 01 1a 06 08 07 10 2e 18 01 1a 06
        08 08 10 05 18 01 1a 06 08 09 10 08 18 01 1a 06 08 0a 10 6c
        18 01 1a 07 08 0b 10 be 01 18 01 1a 07 08 66 10 ac 01 18 01
        1a 07 08 67 10 ad 01 18 01 1a 07 08 68 10 bb 01 18 01 1a 07
        08 69 10 c4 01 18 01 1a 07 08 6a 10 aa 01 18 01 1a 06 08 6b
        10 21 18 01 1a 07 08 6c 10 ae 01 18 01 1a 07 08 6d 10 c5 01
        18 01 1a 07 08 6e 10 ff 03 18 01 1a 07 08 6f 10 f5 03 18 01
        12 bf 01 08 00 10 00 1a 06 08 00 10 76 18 01 1a 06 08 01 10
        77 18 01 1a 06 08 02 10 78 18 01 1a 06 08 03 10 79 18 01 1a
        06 08 04 10 7a 18 01 1a 06 08 05 10 7b 18 01 1a 07 08 06 10
        a9 01 18 01 1a 06 08 07 10 2e 18 01 1a 06 08 08 10 05 18 01
        1a 06 08 09 10 08 18 01 1a 06 08 0a 10 6c 18 01 1a 07 08 0b
        10 be 01 18 01 1a 07 08 66 10 ac 01 18 01 1a 07 08 67 10 ad
        01 18 01 1a 07 08 68 10 bb 01 18 01 1a 07 08 69 10 c4 01 18
        01 1a 07 08 6a 10 aa 01 18 01 1a 06 08 6b 10 21 18 01 1a 07
        08 6c 10 ae 01 18 01 1a 07 08 6d 10 c5 01 18 01 1a 07 08 6e
        10 ff 03 18 01 1a 07 08 6f 10 f5 03 18 01
    ");
    let raw10 = hex("
        c0 00 00 00 08 13 12 5d 08 00 10 00 1a 07 08 00 10 a9 01 18
        01 1a 07 08 01 10 fa 01 18 01 1a 07 08 02 10 be 01 18 01 1a
        07 08 66 10 ae 01 18 01 1a 07 08 67 10 f5 03 18 01 1a 07 08
        68 10 c4 01 18 01 1a 07 08 69 10 ff 03 18 01 1a 07 08 6a 10
        83 01 18 01 1a 07 08 6b 10 85 01 18 01 1a 06 08 6c 10 5b 18
        01 12 5d 08 00 10 00 1a 07 08 00 10 a9 01 18 01 1a 07 08 01
        10 fa 01 18 01 1a 07 08 02 10 be 01 18 01 1a 07 08 66 10 ae
        01 18 01 1a 07 08 67 10 f5 03 18 01 1a 07 08 68 10 c4 01 18
        01 1a 07 08 69 10 ff 03 18 01 1a 07 08 6a 10 83 01 18 01 1a
        07 08 6b 10 85 01 18 01 1a 06 08 6c 10 5b 18 01
    ");
    for (rows, raw) in [(&job9[..], &raw9), (&job10[..], &raw10)] {
        let body = PreparedOrdinarySkillPanel19::new(Some(facts(rows))).unwrap();
        assert_eq!(body.body(), raw.as_slice());
        assert_eq!(body.encode_body().as_slice(), raw.as_slice());
    }
    assert_eq!(raw9.len(), 394);
    assert_eq!(raw10.len(), 196);
    assert_eq!(NATIVE_SKILL_PANEL19_KEY.class, 0);
    assert_eq!(NATIVE_SKILL_PANEL19_KEY.opcode, 19);
}

#[test]
fn synthetic_varint_boundaries_do_not_truncate_or_omit_secondary_style() {
    // Pure numeric framing boundary, not a claim of an actual high-rank role
    // or unlocked TP. All nonzero typed fields must survive canonical varint.
    let rows = [NativeSkillPanel19Row {
        slot: 254,
        skill: 65535,
        rank: 255,
    }];
    let body = PreparedOrdinarySkillPanel19::new(Some(OrdinarySkillPanel19Facts {
        available_sp: 128,
        available_tp: 127,
        ..facts(&rows)
    }))
    .unwrap();
    // One style: 08 8001 10 7f, 1a length10, fields slot FE01, skill FFFF03,
    // rank FF01. Outer: 08 13, 12 length17, duplicated twice (40B).
    let exact = hex("
        28 00 00 00 08 13
        12 11 08 80 01 10 7f 1a 0a 08 fe 01 10 ff ff 03 18 ff 01
        12 11 08 80 01 10 7f 1a 0a 08 fe 01 10 ff ff 03 18 ff 01
    ");
    assert_eq!(body.encode_body(), exact);
}

#[test]
fn unknown_incomplete_or_invalid_closed_skill_view_fails() {
    let row = NativeSkillPanel19Row {
        slot: 0,
        skill: 118,
        rank: 1,
    };
    let rows = [row];
    let f = facts(&rows);
    assert_eq!(
        PreparedOrdinarySkillPanel19::new(None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        OrdinarySkillPanel19Facts {
            observed_custom_commands: None,
            ..f
        },
        OrdinarySkillPanel19Facts {
            observed_custom_commands: Some(&[(118, &[4])]),
            ..f
        },
        OrdinarySkillPanel19Facts {
            display_rows: &[],
            ..f
        },
        OrdinarySkillPanel19Facts {
            available_sp: u32::MAX,
            ..f
        },
        OrdinarySkillPanel19Facts {
            available_tp: u32::MAX,
            ..f
        },
    ] {
        assert_eq!(
            PreparedOrdinarySkillPanel19::new(Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
    let next = NativeSkillPanel19Row {
        slot: 1,
        skill: 119,
        rank: 1,
    };
    for bad in [
        [row, row],
        [next, row],
        [
            row,
            NativeSkillPanel19Row {
                skill: row.skill,
                ..next
            },
        ],
        [row, NativeSkillPanel19Row { slot: 255, ..next }],
        [row, NativeSkillPanel19Row { skill: 0, ..next }],
        [row, NativeSkillPanel19Row { rank: 0, ..next }],
    ] {
        assert_eq!(
            PreparedOrdinarySkillPanel19::new(Some(facts(&bad))),
            Err(WireError::InvalidBodyValue)
        );
    }
}
