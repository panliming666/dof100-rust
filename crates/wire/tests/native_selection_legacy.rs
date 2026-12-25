use dof100_wire::{
    LEGACY_PREMIUM1755_BYTES, LEGACY_PREMIUM1755_KEY, NATIVE_SELECTION4_LEGACY_BYTES,
    OrdinarySelection4Facts, PreparedLegacyPremium1755, PreparedOrdinaryLegacySelection4Body,
    PreparedOrdinarySelection4Body, WireError,
};

fn observed_fresh_role() -> OrdinarySelection4Facts {
    OrdinarySelection4Facts {
        ordinary_channel: true,
        channel_type: 22,
        town: 38,
        area: 1,
        x: 450,
        y: 234,
        direction: 5,
        pc_room: 2,
        black_diamond: false,
        pending_story_restoration: false,
        role_id: 1,
        created_utc_seconds: 1_798_169_115,
        fatigue_remaining: 156,
        fatigue_limit: 156,
        tutorial_finished: false,
    }
}

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|part| u8::from_str_radix(part, 16).unwrap())
        .collect()
}

#[test]
fn exact_actual_csharp_legacy_entry_oracle_both_native_jobs() {
    // Actual isolated MySQL NativeCharacterEntryOracle, C# run 51716557836,
    // job 159872911173, ENTRY-C4 job=9 and job=10. Literal observed bytes,
    // including actual creation timestamp and ordered role IDs.
    let job9 = hex("
        01 00 00 00 00 1b e2 2d 6b 01 00 00 00 9c 00 00 00 01 80 ff
        ff ff ff 00 00 00 00 00 00 00 00 ff ff 00 00 00 00 ff ff 00
        00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00
        00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff
        ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00
        00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00
        00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff
        ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00
        00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00
        00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff
        ff 00 00 00 00 ff ff 00 00 00 00 00 00 00 00 26 00 00 00 00
        00 00 00 00 00 00 00 00 00 00
    ");
    let job10 = hex("
        01 00 00 00 00 1b e2 2d 6b 02 00 00 00 9c 00 00 00 01 80 ff
        ff ff ff 00 00 00 00 00 00 00 00 ff ff 00 00 00 00 ff ff 00
        00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00
        00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff
        ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00
        00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00
        00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff
        ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00
        00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00
        00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff ff 00 00 00 00 ff
        ff 00 00 00 00 ff ff 00 00 00 00 00 00 00 00 26 00 00 00 00
        00 00 00 00 00 00 00 00 00 00
    ");
    assert_eq!(job9.len(), NATIVE_SELECTION4_LEGACY_BYTES);
    assert_eq!(job10.len(), NATIVE_SELECTION4_LEGACY_BYTES);
    let facts = observed_fresh_role();
    let prepared = PreparedOrdinaryLegacySelection4Body::new(Some(facts)).unwrap();
    assert_eq!(prepared.body().as_slice(), job9);
    assert_eq!(
        PreparedOrdinaryLegacySelection4Body::new(Some(OrdinarySelection4Facts {
            role_id: 2,
            ..facts
        }))
        .unwrap()
        .encode_body()
        .as_slice(),
        job10
    );
    assert_eq!(LEGACY_PREMIUM1755_KEY.class, 0);
    assert_eq!(LEGACY_PREMIUM1755_KEY.opcode, 1755);
    let premium = PreparedLegacyPremium1755::new(Some((2, false)), Some(&[])).unwrap();
    let exact = hex("01 80 ff ff ff ff 00 00 00 00");
    assert_eq!(premium.body().len(), LEGACY_PREMIUM1755_BYTES);
    assert_eq!(premium.body().as_slice(), exact);
    assert_eq!(&prepared.body()[17..27], &premium.encode_body());
}

#[test]
fn legacy_preserves_current_role_and_no_perk_shape_stays_independent() {
    let facts = OrdinarySelection4Facts {
        role_id: 65535,
        created_utc_seconds: i64::from(u32::MAX),
        fatigue_remaining: 131,
        fatigue_limit: 156,
        tutorial_finished: true,
        ..observed_fresh_role()
    };
    let legacy = PreparedOrdinaryLegacySelection4Body::new(Some(facts)).unwrap();
    let disabled = PreparedOrdinarySelection4Body::new(OrdinarySelection4Facts {
        pc_room: 0,
        ..facts
    })
    .unwrap();
    assert_eq!(&legacy.body()[..17], &disabled.body()[..17]);
    assert_eq!(&legacy.body()[27..], &disabled.body()[18..]);
    assert_eq!(&legacy.body()[5..11], &[255; 6]);
    assert_eq!(&legacy.body()[11..15], &[25, 0, 156, 0]);
    assert_eq!(&legacy.body()[215..219], &[38, 0, 0, 0]);
    assert_eq!(legacy.body()[225], 1);
    assert_eq!(disabled.body().len(), 221);
    assert_eq!(disabled.body()[17], 0);
    assert_eq!(
        PreparedOrdinarySelection4Body::new(facts),
        Err(WireError::InvalidBodyValue)
    );
}

#[test]
fn unknown_and_other_scope_are_not_legacy_defaults() {
    let f = observed_fresh_role();
    assert_eq!(
        PreparedOrdinaryLegacySelection4Body::new(None),
        Err(WireError::InvalidBodyValue)
    );
    for bad in [
        OrdinarySelection4Facts { pc_room: 0, ..f },
        OrdinarySelection4Facts { pc_room: 1, ..f },
        OrdinarySelection4Facts { pc_room: 3, ..f },
        OrdinarySelection4Facts {
            black_diamond: true,
            ..f
        },
        OrdinarySelection4Facts {
            ordinary_channel: false,
            ..f
        },
        OrdinarySelection4Facts { area: 0, ..f },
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
            fatigue_remaining: 157,
            ..f
        },
        OrdinarySelection4Facts {
            fatigue_limit: 65536,
            ..f
        },
    ] {
        assert_eq!(
            PreparedOrdinaryLegacySelection4Body::new(Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
    for perks in [
        None,
        Some((0, false)),
        Some((1, false)),
        Some((2, true)),
        Some((3, false)),
    ] {
        assert_eq!(
            PreparedLegacyPremium1755::new(perks, Some(&[])),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        PreparedLegacyPremium1755::new(Some((2, false)), None),
        Err(WireError::InvalidBodyValue)
    );
    // Both a real timed-contract row and a mistakenly forwarded launcher
    // identity in the timed rows are unsupported rather than silently lost.
    for active in [[(22, 3600)], [(128, u64::from(u32::MAX))]] {
        assert_eq!(
            PreparedLegacyPremium1755::new(Some((2, false)), Some(&active)),
            Err(WireError::InvalidBodyValue)
        );
    }
}
