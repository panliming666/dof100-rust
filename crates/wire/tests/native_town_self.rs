use dof100_wire::{
    NATIVE_AREA_USERS_SELF24_BYTES, NATIVE_AREA_USERS_SELF24_KEY, NATIVE_USER_AREA23_BYTES,
    NATIVE_USER_AREA23_KEY, OrdinaryTownSelfFacts, PreparedOrdinaryTownSelf, WireError,
};

fn observed_self() -> OrdinaryTownSelfFacts {
    OrdinaryTownSelfFacts {
        ordinary_channel: true,
        channel_type: 22,
        role_id: 1,
        town: 38,
        area: 1,
        x: 450,
        y: 234,
        direction: 5,
    }
}

#[test]
fn both_actual_csharp_job9_and_job10_self_bodies() {
    // Actual independent MySQL NativeCharacterEntryOracle run 51716557836,
    // job 159872911173, both synthetic selections, decoded CRC/ISIZE-checked
    // gzip frame index31 N23 and index32 N24. Literal observed bytes.
    let job9 = PreparedOrdinaryTownSelf::new(Some(observed_self())).unwrap();
    assert_eq!(
        job9.user_area23(),
        &[1, 0, 38, 0, 0, 0, 1, 194, 1, 234, 0, 5, 0]
    );
    assert_eq!(
        job9.area_users_self24(),
        &[38, 0, 0, 0, 1, 1, 0, 1, 0, 194, 1, 234, 0, 5, 0, 1]
    );
    let job10 = PreparedOrdinaryTownSelf::new(Some(OrdinaryTownSelfFacts {
        role_id: 2,
        ..observed_self()
    }))
    .unwrap();
    assert_eq!(
        job10.user_area23(),
        &[2, 0, 38, 0, 0, 0, 1, 194, 1, 234, 0, 5, 0]
    );
    assert_eq!(
        job10.area_users_self24(),
        &[38, 0, 0, 0, 1, 1, 0, 2, 0, 194, 1, 234, 0, 5, 0, 1]
    );
    assert_eq!(NATIVE_USER_AREA23_BYTES, 13);
    assert_eq!(NATIVE_AREA_USERS_SELF24_BYTES, 16);
    assert_eq!(NATIVE_USER_AREA23_KEY.class, 0);
    assert_eq!(NATIVE_USER_AREA23_KEY.opcode, 23);
    assert_eq!(NATIVE_AREA_USERS_SELF24_KEY.class, 0);
    assert_eq!(NATIVE_AREA_USERS_SELF24_KEY.opcode, 24);
}

#[test]
fn same_role_location_projection_including_last_actor_id() {
    let prepared = PreparedOrdinaryTownSelf::new(Some(OrdinaryTownSelfFacts {
        role_id: u64::from(u16::MAX),
        ..observed_self()
    }))
    .unwrap();
    let n23 = prepared.user_area23();
    let n24 = prepared.area_users_self24();
    assert_eq!(&n23[..2], &[255, 255]);
    assert_eq!(&n24[7..9], &[255, 255]);
    assert_eq!(&n23[2..7], &n24[..5]);
    assert_eq!(&n23[7..13], &n24[9..15]);
    assert_eq!(&n24[5..7], &[1, 0]);
    assert_eq!(n24[15], 1);
}

#[test]
fn unknown_nonordinary_wrong_location_and_invalid_role_refused() {
    assert_eq!(
        PreparedOrdinaryTownSelf::new(None),
        Err(WireError::InvalidBodyValue)
    );
    let f = observed_self();
    for bad in [
        OrdinaryTownSelfFacts {
            ordinary_channel: false,
            ..f
        },
        OrdinaryTownSelfFacts {
            channel_type: 21,
            ..f
        },
        OrdinaryTownSelfFacts { role_id: 0, ..f },
        OrdinaryTownSelfFacts {
            role_id: 65536,
            ..f
        },
        OrdinaryTownSelfFacts { town: 39, ..f },
        OrdinaryTownSelfFacts { area: 0, ..f },
        OrdinaryTownSelfFacts { area: 257, ..f },
        OrdinaryTownSelfFacts { x: 1677, ..f },
        OrdinaryTownSelfFacts { y: 222, ..f },
        OrdinaryTownSelfFacts { direction: 4, ..f },
    ] {
        assert_eq!(
            PreparedOrdinaryTownSelf::new(Some(bad)),
            Err(WireError::InvalidBodyValue)
        );
    }
}
