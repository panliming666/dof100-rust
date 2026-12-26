use dof100_domain::{
    FatigueDay,
    native_devil_stamina_day_display::{
        ObservedStaminaDay, StaminaDayDisplay, StaminaDayDisplayError, observe_stamina_day_display,
    },
};

#[test]
fn observed_nine_count_resets_only_for_an_older_service_day() {
    let before = FatigueDay::from_unix_seconds(79_199);
    let after = FatigueDay::from_unix_seconds(79_200);
    assert_eq!(after.ordinal(), before.ordinal() + 1);
    for (stored_day, current_service_day, display, older_day) in [
        (before, after, 0, true),
        (before, before, 9, false),
        (after, before, 9, false),
        (after, after, 9, false),
    ] {
        let observed = ObservedStaminaDay {
            stored_day: Some(stored_day),
            current_service_day: Some(current_service_day),
            raw_stamina_used: Some(9),
        };
        let untouched = observed;
        assert_eq!(
            observe_stamina_day_display(observed),
            Ok(StaminaDayDisplay {
                stored_day,
                current_service_day,
                raw_stamina_used: 9,
                displayed_stamina_used: display,
                older_day,
            })
        );
        assert_eq!(observed, untouched);
    }
}

#[test]
fn complete_zero_and_large_counts_remain_distinct_from_unknown_or_invalid() {
    use StaminaDayDisplayError as E;
    let today = FatigueDay::from_ordinal(27);
    let yesterday = FatigueDay::from_ordinal(26);
    let known = ObservedStaminaDay {
        stored_day: Some(today),
        current_service_day: Some(today),
        raw_stamina_used: Some(0),
    };
    for value in [0, 1, i32::MAX] {
        for (day, displayed) in [(today, value), (yesterday, 0)] {
            let observed = ObservedStaminaDay {
                stored_day: Some(day),
                raw_stamina_used: Some(value),
                ..known
            };
            let display = observe_stamina_day_display(observed).unwrap();
            assert_eq!(display.raw_stamina_used, value);
            assert_eq!(display.displayed_stamina_used, displayed);
        }
    }
    for (observed, error) in [
        (
            ObservedStaminaDay {
                stored_day: None,
                ..known
            },
            E::UnknownStoredDay,
        ),
        (
            ObservedStaminaDay {
                current_service_day: None,
                ..known
            },
            E::UnknownCurrentServiceDay,
        ),
        (
            ObservedStaminaDay {
                raw_stamina_used: None,
                ..known
            },
            E::UnknownUsedCount,
        ),
        (
            ObservedStaminaDay {
                raw_stamina_used: Some(-1),
                ..known
            },
            E::NegativeUsedCount,
        ),
        (
            ObservedStaminaDay {
                stored_day: Some(yesterday),
                raw_stamina_used: Some(i32::MIN),
                ..known
            },
            E::NegativeUsedCount,
        ),
    ] {
        assert_eq!(observe_stamina_day_display(observed), Err(error));
    }
}
