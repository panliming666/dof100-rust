use dof100_wire::{
    NATIVE_EXPERIENCE37_KEY, NativeExperience37Shape, ObservedNativeExperience37,
    PreparedNativeExperience37, WireError,
};

fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn actual_ordinary_story_5_n37_bodies_match_and_roundtrip() {
    // Actual C# oracle run51776314820/job160065171839, 158 PASS.
    for (level, stored_experience, available_sp, capture) in [
        // first C39
        (
            2,
            1456,
            30,
            "02b005000000000000000000001e001e000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
        // terminal C39
        (
            5,
            6604,
            120,
            "05cc1900000000000000000000780078000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
        // C46
        (
            5,
            7972,
            120,
            "05241f00000000000000000000780078000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
        // C34 3145
        (
            6,
            9640,
            150,
            "06a82500000000000000000000960096000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
        // C34 4873
        (
            6,
            10258,
            150,
            "06122800000000000000000000960096000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
    ] {
        let observed = ObservedNativeExperience37 {
            level,
            stored_experience,
            available_sp,
        };
        let prepared = PreparedNativeExperience37::new(Some(observed)).unwrap();
        assert_eq!(prepared.body().as_slice(), hex(capture));
        assert_eq!(prepared.observed(), observed);
        let decoded = NativeExperience37Shape::decode(
            Some(observed),
            NATIVE_EXPERIENCE37_KEY,
            prepared.body(),
        )
        .unwrap();
        assert_eq!(decoded.raw(), prepared.body());
        assert_eq!(decoded.level(), level);
        assert_eq!(decoded.projected_experience(), stored_experience);
        assert_eq!(decoded.available_sp(), available_sp);
    }
}

#[test]
fn synthetic_sp_variation_is_explicit_and_no_lower_cap_is_invented() {
    for level in [1, 86, 90, 95, 99] {
        let observed = ObservedNativeExperience37 {
            level,
            stored_experience: 0x0102_0304_0506_0708,
            available_sp: 0x1122,
        };
        let a = PreparedNativeExperience37::new(Some(observed)).unwrap();
        let b = PreparedNativeExperience37::new(Some(ObservedNativeExperience37 {
            available_sp: 0x3344,
            ..observed
        }))
        .unwrap();
        assert_eq!(&a.body()[1..9], &[8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(&a.body()[..13], &b.body()[..13]);
        assert_eq!(&a.body()[13..17], &[0x22, 0x11, 0x22, 0x11]);
        assert_eq!(&b.body()[13..17], &[0x44, 0x33, 0x44, 0x33]);
        assert_eq!(&a.body()[17..], &[0; 74]);
        assert_eq!(&b.body()[17..], &[0; 74]);
    }
}

#[test]
fn original_level100_wire_cap_preserves_stored_and_unknown_is_rejected() {
    let observed = ObservedNativeExperience37 {
        level: 100,
        stored_experience: 53_600_000_000,
        available_sp: 0,
    };
    let prepared = PreparedNativeExperience37::new(Some(observed)).unwrap();
    assert_eq!(prepared.observed(), observed);
    let decoded = NativeExperience37Shape::decode(
        Some(observed),
        NATIVE_EXPERIENCE37_KEY,
        prepared.body(),
    )
    .unwrap();
    assert_eq!(decoded.projected_experience(), 5_317_313_722);
    assert_eq!(prepared.observed().stored_experience, 53_600_000_000);
    assert_eq!(
        PreparedNativeExperience37::new(None),
        Err(WireError::InvalidBodyValue)
    );
    for level in [0, 101, 255] {
        assert_eq!(
            PreparedNativeExperience37::new(Some(ObservedNativeExperience37 {
                level,
                ..observed
            })),
            Err(WireError::InvalidBodyValue)
        );
    }
}
