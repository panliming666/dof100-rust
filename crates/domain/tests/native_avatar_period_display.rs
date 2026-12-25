use dof100_domain::native_avatar_period_display::{
    AvatarPeriodDisplay, AvatarPeriodDisplayError, EXPIRED_DISPLAY_VALUE, MAX_REMAINING_DISPLAY,
    ObservedAvatarPeriod, observe_avatar_period_display,
};

fn observation(period: i32, purchased_at_unix: i64, now_unix: i64) -> ObservedAvatarPeriod {
    ObservedAvatarPeriod {
        raw_period: Some(period),
        purchased_at_unix: Some(purchased_at_unix),
        now_unix: Some(now_unix),
    }
}

#[test]
fn original_seven_thirty_day_permanent_and_expired_display_pairs() {
    assert_eq!(EXPIRED_DISPLAY_VALUE, u32::MAX);
    assert_eq!(MAX_REMAINING_DISPLAY, i32::MAX as u32);
    let purchase = 1_700_000_000_i64;
    for (period, seconds) in [(1, 604_800_i64), (2, 2_592_000)] {
        let expiry = purchase + seconds;
        for (now, value) in [
            (purchase, seconds as u32),
            (expiry - 1, 1),
            (expiry, u32::MAX),
            (expiry + 1, u32::MAX),
        ] {
            let input = observation(period, purchase, now);
            assert_eq!(
                observe_avatar_period_display(input),
                Ok(AvatarPeriodDisplay {
                    remaining_value: value,
                    expires_at: expiry as u32
                })
            );
            assert_eq!(input.purchased_at_unix, Some(purchase));
            assert_eq!(input.now_unix, Some(now));
        }
    }
    assert_eq!(
        observe_avatar_period_display(observation(3, purchase, purchase + 10_000_000)),
        Ok(AvatarPeriodDisplay {
            remaining_value: 0,
            expires_at: 0
        })
    );
}

#[test]
fn original_remaining_saturation_and_explicit_input_boundaries() {
    let purchase = i64::from(u32::MAX) - 7 * 86_400;
    assert_eq!(
        observe_avatar_period_display(observation(1, purchase, 0)),
        Ok(AvatarPeriodDisplay {
            remaining_value: MAX_REMAINING_DISPLAY,
            expires_at: u32::MAX,
        })
    );
    assert_eq!(
        observe_avatar_period_display(observation(1, purchase, i64::MAX)),
        Ok(AvatarPeriodDisplay {
            remaining_value: EXPIRED_DISPLAY_VALUE,
            expires_at: u32::MAX,
        })
    );
    assert_eq!(
        observe_avatar_period_display(observation(1, purchase + 1, 0)),
        Err(AvatarPeriodDisplayError::ExpiryOutOfRange)
    );
    assert_eq!(
        observe_avatar_period_display(observation(2, i64::MAX, 0)),
        Err(AvatarPeriodDisplayError::ExpiryOutOfRange)
    );
    for (period, purchase, now) in [(1, -1, 0), (2, 0, -1), (3, -1, 0)] {
        assert_eq!(
            observe_avatar_period_display(observation(period, purchase, now)),
            Err(AvatarPeriodDisplayError::InvalidTime)
        );
    }
    for period in [i32::MIN, 0, 4, 255, i32::MAX] {
        assert_eq!(
            observe_avatar_period_display(observation(period, 0, 0)),
            Err(AvatarPeriodDisplayError::UnsupportedPeriod)
        );
    }
    let known = observation(1, 0, 0);
    assert_eq!(
        observe_avatar_period_display(ObservedAvatarPeriod {
            raw_period: None,
            ..known
        }),
        Err(AvatarPeriodDisplayError::UnknownPeriod)
    );
    assert_eq!(
        observe_avatar_period_display(ObservedAvatarPeriod {
            purchased_at_unix: None,
            ..known
        }),
        Err(AvatarPeriodDisplayError::UnknownPurchasedAt)
    );
    assert_eq!(
        observe_avatar_period_display(ObservedAvatarPeriod {
            now_unix: None,
            ..known
        }),
        Err(AvatarPeriodDisplayError::UnknownNow)
    );
}
