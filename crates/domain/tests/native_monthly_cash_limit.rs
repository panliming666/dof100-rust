use dof100_domain::native_monthly_cash_limit::{
    MonthlyObservationError as E, MonthlyPurchaseHistoryObservation as History, ServiceMonth,
    monthly_product_description, observe_monthly_opportunity,
};

fn month(year: u16, number: u8) -> ServiceMonth {
    ServiceMonth::new(year, number).unwrap()
}

#[test]
fn original_106044_is_one_per_account_month_but_permanent_item() {
    let description = monthly_product_description(106044).unwrap();
    assert_eq!(description.product, 106044);
    assert_eq!(description.item, 490706390);
    assert_eq!(description.items_per_offer, 1);
    assert_eq!(description.account_monthly_limit, 1);
    assert!(!description.item_expires_at_service_month);
    for other in [
        0,
        106042,
        106046,
        106049,
        106051,
        490710135,
        490706390,
        u32::MAX,
    ] {
        assert!(monthly_product_description(other).is_none());
    }
}

#[test]
fn original_month_changes_at_beijing_first_day_06_not_midnight_utc() {
    for (seconds, expected) in [
        (1_769_896_799, month(2026, 1)),
        (1_769_896_800, month(2026, 2)),
        (1_709_157_600, month(2024, 2)),
        (1_709_243_999, month(2024, 2)),
        (1_709_244_000, month(2024, 3)),
        (1_767_218_399, month(2025, 12)),
        (1_767_218_400, month(2026, 1)),
        (-7_201, month(1969, 12)),
        (-7_200, month(1970, 1)),
    ] {
        let actual = ServiceMonth::from_unix_seconds(seconds).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(
            (actual.year(), actual.month()),
            (expected.year(), expected.month())
        );
    }
}

#[test]
fn month_keys_reject_unsupported_dates_without_overflow() {
    assert_eq!(
        ServiceMonth::from_unix_seconds(-62_135_575_200).unwrap(),
        month(1, 1)
    );
    assert_eq!(
        ServiceMonth::from_unix_seconds(253_402_271_999).unwrap(),
        month(9999, 12)
    );
    for invalid in [
        i64::MIN,
        -62_135_596_801,
        -62_135_596_800,
        -62_135_575_201,
        253_402_272_000,
        i64::MAX,
    ] {
        assert_eq!(
            ServiceMonth::from_unix_seconds(invalid),
            Err(E::InvalidDate)
        );
    }
    for invalid in [(0, 1), (10_000, 1), (2025, 0), (2025, 13)] {
        assert_eq!(ServiceMonth::new(invalid.0, invalid.1), Err(E::InvalidDate));
    }
}

#[test]
fn complete_observation_distinguishes_missing_old_current_and_future_month() {
    let current = 1_769_896_800;
    for (previous_month, remaining) in [
        (None, 1),
        (Some(month(2026, 1)), 1),
        (Some(month(2026, 2)), 0),
        (Some(month(2026, 3)), 0),
    ] {
        let history = History::Complete { previous_month };
        let result = observe_monthly_opportunity(106044, current, current + 20, history).unwrap();
        assert_eq!(result.month, month(2026, 2));
        assert_eq!(result.remaining, remaining);
        // Re-reading the same evidence is only an observation, never a
        // consumed opportunity, a purchase candidate or a stored stamp.
        assert_eq!(
            observe_monthly_opportunity(106044, current, current + 20, history).unwrap(),
            result
        );
    }
    assert_eq!(
        observe_monthly_opportunity(106044, current, current, History::Unknown),
        Err(E::UnknownHistory)
    );
    assert_eq!(
        observe_monthly_opportunity(
            106044,
            current - 1,
            current,
            History::Complete {
                previous_month: None
            }
        ),
        Err(E::ChangedServiceMonth)
    );
    assert_eq!(
        observe_monthly_opportunity(
            106046,
            current,
            current,
            History::Complete {
                previous_month: None
            }
        ),
        Err(E::UnknownProduct)
    );
}

#[test]
fn exact_original_type102_monthly_products_and_expiry_descriptors() {
    let expected = [
        (106043, 490710134, true),
        (106044, 490706390, false),
        (106045, 490710136, true),
        (106047, 490710138, true),
        (106048, 490710139, true),
    ];
    let known: Vec<_> = (106000..=106100)
        .filter(|&product| monthly_product_description(product).is_some())
        .collect();
    assert_eq!(known, expected.map(|(product, _, _)| product));
    for (product, item, expires) in expected {
        let description = monthly_product_description(product).unwrap();
        assert_eq!(description.product, product);
        assert_eq!(description.item, item);
        assert_eq!(description.items_per_offer, 1);
        assert_eq!(description.account_monthly_limit, 1);
        assert_eq!(description.item_expires_at_service_month, expires);
        assert!(monthly_product_description(item).is_none());
    }
}

#[test]
fn every_type102_product_uses_the_same_month_boundary_and_history_semantics() {
    let before = 1_769_896_799;
    let after = 1_769_896_800;
    for product in [106043, 106044, 106045, 106047, 106048] {
        for (time, previous_month, remaining) in [
            (before, None, 1),
            (before, Some(month(2026, 1)), 0),
            (after, Some(month(2026, 1)), 1),
            (after, Some(month(2026, 2)), 0),
            (after, Some(month(2026, 3)), 0),
        ] {
            let history = History::Complete { previous_month };
            let result = observe_monthly_opportunity(product, time, time, history).unwrap();
            assert_eq!(result.month, ServiceMonth::from_unix_seconds(time).unwrap());
            assert_eq!(result.remaining, remaining);
        }
        assert_eq!(
            observe_monthly_opportunity(product, before, after, History::Unknown),
            Err(E::ChangedServiceMonth)
        );
        assert_eq!(
            observe_monthly_opportunity(product, after, after, History::Unknown),
            Err(E::UnknownHistory)
        );
    }
}
