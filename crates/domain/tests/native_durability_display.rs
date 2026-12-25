use dof100_domain::native_durability_display::{
    DurabilityDisplay, DurabilityDisplayError, DurabilityDisplaySource, ObservedCurrentDurability,
    ObservedDurabilityDisplay, observe_durability_display,
};

fn input(
    template_display: u16,
    maximum: i32,
    current: ObservedCurrentDurability,
) -> ObservedDurabilityDisplay {
    ObservedDurabilityDisplay {
        item_template: Some(101010912),
        template_display: Some(template_display),
        maximum: Some(maximum),
        current: Some(current),
    }
}

#[test]
fn original_maximum_no_record_and_signed_clamp_display() {
    use DurabilityDisplaySource as S;
    use ObservedCurrentDurability as C;
    for (maximum, record, display_value, source) in [
        (0, C::KnownAbsent, 7, S::TemplateUnchanged),
        (0, C::Recorded(11), 7, S::TemplateUnchanged),
        (48, C::KnownAbsent, 48, S::ObservedMaximum),
        (48, C::Recorded(i32::MIN), 0, S::ClampedRecord),
        (48, C::Recorded(0), 0, S::ClampedRecord),
        (48, C::Recorded(47), 47, S::ClampedRecord),
        (48, C::Recorded(48), 48, S::ClampedRecord),
        (48, C::Recorded(i32::MAX), 48, S::ClampedRecord),
        (65_535, C::KnownAbsent, 65_535, S::ObservedMaximum),
        (65_535, C::Recorded(i32::MAX), 65_535, S::ClampedRecord),
    ] {
        let observed = input(7, maximum, record);
        assert_eq!(
            observe_durability_display(observed),
            Ok(DurabilityDisplay {
                item_template: 101010912,
                template_display: 7,
                observed_maximum: maximum as u16,
                display_value,
                source,
            })
        );
        assert_eq!(observed.template_display, Some(7));
        assert_eq!(observed.current, Some(record));
    }
}

#[test]
fn unknown_and_illegal_source_values_do_not_fabricate_a_display() {
    let known = input(0, 0, ObservedCurrentDurability::KnownAbsent);
    assert_eq!(observe_durability_display(known).unwrap().display_value, 0);
    assert_eq!(
        observe_durability_display(ObservedDurabilityDisplay {
            item_template: None,
            ..known
        }),
        Err(DurabilityDisplayError::UnknownTemplate)
    );
    assert_eq!(
        observe_durability_display(ObservedDurabilityDisplay {
            template_display: None,
            ..known
        }),
        Err(DurabilityDisplayError::UnknownTemplateDisplay)
    );
    assert_eq!(
        observe_durability_display(ObservedDurabilityDisplay {
            maximum: None,
            ..known
        }),
        Err(DurabilityDisplayError::UnknownMaximum)
    );
    assert_eq!(
        observe_durability_display(ObservedDurabilityDisplay {
            current: None,
            ..known
        }),
        Err(DurabilityDisplayError::UnknownCurrent)
    );
    for invalid in [i64::MIN, -1, 0, i64::from(i32::MAX) + 1, i64::MAX] {
        assert_eq!(
            observe_durability_display(ObservedDurabilityDisplay {
                item_template: Some(invalid),
                ..known
            }),
            Err(DurabilityDisplayError::InvalidTemplate)
        );
    }
    for invalid in [i32::MIN, -1, 65_536, i32::MAX] {
        assert_eq!(
            observe_durability_display(ObservedDurabilityDisplay {
                maximum: Some(invalid),
                ..known
            }),
            Err(DurabilityDisplayError::InvalidMaximum)
        );
    }
}
