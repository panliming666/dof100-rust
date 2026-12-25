use dof100_domain::native_basic_mood_display::{
    BasicMoodDisplay, BasicMoodDisplayError, MAX_BASIC_MOOD, observe_basic_mood_display,
};

#[test]
fn all_original_basic_mood_display_values_are_unchanged() {
    assert_eq!(MAX_BASIC_MOOD, 9);
    for raw in 0u16..=9 {
        assert_eq!(
            observe_basic_mood_display(Some(i32::from(raw))),
            Ok(BasicMoodDisplay {
                observed_raw: raw,
                display_id: raw
            })
        );
    }
    assert_eq!(observe_basic_mood_display(Some(0)).unwrap().display_id, 0);
}

#[test]
fn missing_and_other_raw_values_are_not_substituted_or_inferred() {
    assert_eq!(
        observe_basic_mood_display(None),
        Err(BasicMoodDisplayError::UnknownRaw)
    );
    for raw in [i32::MIN, -1, 65_536, i32::MAX] {
        assert_eq!(
            observe_basic_mood_display(Some(raw)),
            Err(BasicMoodDisplayError::UnsupportedRaw)
        );
    }
    for raw in 10..=i32::from(u16::MAX) {
        assert_eq!(
            observe_basic_mood_display(Some(raw)),
            Err(BasicMoodDisplayError::UnsupportedRaw)
        );
    }
}
