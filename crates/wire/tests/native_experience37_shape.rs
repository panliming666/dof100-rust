use dof100_wire::{
    MessageKey, NATIVE_EXPERIENCE37_KEY, NativeExperience37Shape, ObservedNativeExperience37,
    WireError,
};

fn source_body(level: u8, visible_xp: u64, sp: u16) -> [u8; 91] {
    let mut bytes = [0; 91];
    bytes[0] = level;
    bytes[1..9].copy_from_slice(&visible_xp.to_le_bytes());
    bytes[13..15].copy_from_slice(&sp.to_le_bytes());
    bytes[15..17].copy_from_slice(&sp.to_le_bytes());
    bytes
}

#[test]
fn actual_early_story_level_and_experience_observations_match_source_layout() {
    // Real C# 158-PASS oracle checked N37 level and ClientExperience and logged
    // length91. SP was NOT captured: use a synthetic sentinel to check both fields.
    for (level, xp) in [(5, 7972), (6, 9640), (6, 10258)] {
        let synthetic_sp = 0x1234;
        let body = source_body(level, xp, synthetic_sp);
        let shape = NativeExperience37Shape::decode(
            Some(ObservedNativeExperience37 {
                level,
                stored_experience: xp,
                available_sp: synthetic_sp,
            }),
            NATIVE_EXPERIENCE37_KEY,
            &body,
        )
        .unwrap();
        assert_eq!(shape.raw(), &body);
        assert_eq!(shape.level(), level);
        assert_eq!(shape.projected_experience(), xp);
        assert_eq!(shape.available_sp(), synthetic_sp);
    }
}

#[test]
fn original_level_100_projection_does_not_change_earlier_role_levels_or_stored_xp() {
    let stored = 53_600_000_000;
    for level in [86, 90, 95, 99, 100] {
        let observed = ObservedNativeExperience37 {
            level,
            stored_experience: stored,
            available_sp: 0,
        };
        // Source CLIENT cap value, not a phase parameter or storage write.
        let expected = if level == 100 { 5_317_313_722 } else { stored };
        let bytes = source_body(level, expected, 0);
        let shape =
            NativeExperience37Shape::decode(Some(observed), NATIVE_EXPERIENCE37_KEY, &bytes)
                .unwrap();
        assert_eq!(shape.projected_experience(), expected);
        assert_eq!(observed.stored_experience, stored);
        if level == 100 {
            let wrong = source_body(level, stored, 0);
            assert_eq!(
                NativeExperience37Shape::decode(Some(observed), NATIVE_EXPERIENCE37_KEY, &wrong),
                Err(WireError::InvalidBodyValue)
            );
        }
    }
}

#[test]
fn unknown_observation_mismatched_fields_or_loading_ack_reject() {
    let observed = ObservedNativeExperience37 {
        level: 6,
        stored_experience: 9640,
        available_sp: 0x1234,
    };
    let body = source_body(6, 9640, 0x1234);
    for bad in [
        None,
        Some(ObservedNativeExperience37 {
            level: 0,
            ..observed
        }),
        Some(ObservedNativeExperience37 {
            level: 101,
            ..observed
        }),
        Some(ObservedNativeExperience37 {
            available_sp: 0,
            ..observed
        }),
    ] {
        assert_eq!(
            NativeExperience37Shape::decode(bad, NATIVE_EXPERIENCE37_KEY, &body),
            Err(WireError::InvalidBodyValue)
        );
    }
    for index in 0..body.len() {
        let mut wrong = body;
        wrong[index] ^= 1;
        assert_eq!(
            NativeExperience37Shape::decode(Some(observed), NATIVE_EXPERIENCE37_KEY, &wrong),
            Err(WireError::InvalidBodyValue)
        );
    }
    assert_eq!(
        NativeExperience37Shape::decode(
            Some(observed),
            MessageKey {
                class: 1,
                opcode: 37,
            },
            &[1],
        ),
        Err(WireError::UnsupportedMessage)
    );
    assert_eq!(
        NativeExperience37Shape::decode(Some(observed), NATIVE_EXPERIENCE37_KEY, &body[..90]),
        Err(WireError::InvalidBodyLength)
    );
}
