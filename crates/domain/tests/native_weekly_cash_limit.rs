use dof100_domain::native_weekly_cash_limit::{
    MondayCashHistoryObservation as History, MondayCashObservationError as E, MondayServiceWeek,
    monday_cash_description, observe_monday_cash_opportunity,
};

const MONDAY: i64 = 1_798_408_800;
const PRODUCTS: [(u32, u32, u8); 5] = [
    (106051, 490710156, 2),
    (106052, 490710157, 2),
    (106053, 490710158, 1),
    (106054, 490710159, 1),
    (106055, 490710160, 1),
];

fn week(ordinal: i64) -> MondayServiceWeek {
    MondayServiceWeek::from_monday_ordinal(ordinal).unwrap()
}

#[test]
fn original_five_type101_products_and_exact_per_item_limits() {
    let known: Vec<_> = (106000..=106100)
        .filter(|&product| monday_cash_description(product).is_some())
        .collect();
    assert_eq!(known, PRODUCTS.map(|(product, _, _)| product));
    for (product, item, limit) in PRODUCTS {
        let description = monday_cash_description(product).unwrap();
        assert_eq!(description.product, product);
        assert_eq!(description.item, item);
        assert_eq!(description.items_per_offer, 1);
        assert_eq!(description.account_weekly_limit, limit);
        assert!(description.item_is_monday_reset_template);
        assert_eq!(monday_cash_description(item), None);
    }
    for unknown in [
        0,
        105773,
        106050,
        106056,
        106044,
        490710161,
        490710173,
        u32::MAX,
    ] {
        assert_eq!(monday_cash_description(unknown), None);
    }
}

#[test]
fn exact_monday_service_boundary_does_not_follow_thursday_or_saturday() {
    for (seconds, ordinal) in [
        (1_798_063_199, 20808), // Thursday minus one second
        (1_798_063_200, 20808), // Thursday
        (1_798_236_000, 20808), // Saturday
        (MONDAY - 1, 20808),
        (MONDAY, 20815),
        (1_798_668_000, 20815), // next Thursday
        (MONDAY + 604_800 - 1, 20815),
        (MONDAY + 604_800, 20822), // new year Monday
        (0, -3),
        (338_399, -3),
        (338_400, 4),
    ] {
        let observed = MondayServiceWeek::from_unix_seconds(seconds).unwrap();
        assert_eq!(observed, week(ordinal));
        assert_eq!(observed.monday_ordinal(), ordinal);
    }
}

#[test]
fn invalid_week_identity_and_unsupported_date_observation_fail_closed() {
    for invalid in [i64::MIN, -719_169, 0, 1, 2, 2_932_896, i64::MAX] {
        assert_eq!(
            MondayServiceWeek::from_monday_ordinal(invalid),
            Err(E::InvalidServiceDate)
        );
    }
    for invalid in [
        i64::MIN,
        -62_135_575_201,
        -62_135_510_400,
        253_402_272_000,
        i64::MAX,
    ] {
        assert_eq!(
            MondayServiceWeek::from_unix_seconds(invalid),
            Err(E::InvalidServiceDate)
        );
    }
    assert_eq!(
        MondayServiceWeek::from_unix_seconds(-62_135_575_200).unwrap(),
        week(-719_162)
    );
    assert_eq!(
        MondayServiceWeek::from_unix_seconds(253_402_271_999).unwrap(),
        week(2_932_892)
    );
}

#[test]
fn complete_week_stamp_and_optional_item_counter_are_distinct() {
    for (product, _, limit) in PRODUCTS {
        for (previous_week, item_used, remaining) in [
            (None, None, limit),
            (Some(week(20808)), Some(i32::from(limit)), limit),
            (Some(week(20815)), None, limit),
            (Some(week(20815)), Some(0), limit),
            (Some(week(20815)), Some(1), limit - 1),
            (Some(week(20815)), Some(i32::from(limit)), 0),
        ] {
            let history = History::Complete {
                previous_week,
                item_used,
            };
            let observed =
                observe_monday_cash_opportunity(product, MONDAY, MONDAY, history).unwrap();
            assert_eq!(observed.week, week(20815));
            assert_eq!(observed.remaining, remaining);
            assert_eq!(
                observe_monday_cash_opportunity(product, MONDAY, MONDAY, history).unwrap(),
                observed
            );
        }
        for (history, error) in [
            (History::Unknown, E::UnknownHistory),
            (
                History::Complete {
                    previous_week: None,
                    item_used: Some(1),
                },
                E::InvalidHistory,
            ),
            (
                History::Complete {
                    previous_week: Some(week(20815)),
                    item_used: Some(-1),
                },
                E::InvalidHistory,
            ),
            (
                History::Complete {
                    previous_week: Some(week(20815)),
                    item_used: Some(i32::from(limit) + 1),
                },
                E::InvalidHistory,
            ),
            (
                History::Complete {
                    previous_week: Some(week(20822)),
                    item_used: None,
                },
                E::ContradictoryFutureHistory,
            ),
        ] {
            assert_eq!(
                observe_monday_cash_opportunity(product, MONDAY, MONDAY, history),
                Err(error)
            );
        }
        assert_eq!(
            observe_monday_cash_opportunity(
                product,
                MONDAY - 1,
                MONDAY,
                History::Complete {
                    previous_week: None,
                    item_used: None,
                }
            ),
            Err(E::ChangedServiceWeek)
        );
    }
}

#[test]
fn unrelated_products_never_receive_a_weekly_count() {
    assert_eq!(
        observe_monday_cash_opportunity(106044, MONDAY, MONDAY, History::Unknown),
        Err(E::UnknownProduct)
    );
}
