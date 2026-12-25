use dof100_domain::native_weekly_palace_limit::{
    PalaceServiceWeek, PalaceWeeklyCounterObservation as Counter,
    PalaceWeeklyHistoryObservation as History, PalaceWeeklyObservationError as E,
    observe_palace_weekly_opportunity, palace_weekly_description,
};

const SHOP: u32 = 100000305;
const ITEM: u32 = 490015998;
const THURSDAY: i64 = 1_798_063_200;

fn week(ordinal: i64) -> PalaceServiceWeek {
    PalaceServiceWeek::from_thursday_ordinal(ordinal).unwrap()
}

fn read(
    time: i64,
    history: History,
) -> Result<dof100_domain::native_weekly_palace_limit::PalaceWeeklyOpportunityObservation, E> {
    observe_palace_weekly_opportunity(SHOP, ITEM, time, time, history)
}

#[test]
fn exact_ordinary_palace_weekly_offer_not_other_vendor_or_monthly_items() {
    let description = palace_weekly_description(SHOP, ITEM).unwrap();
    assert_eq!(description.shop, SHOP);
    assert_eq!(description.item, ITEM);
    assert_eq!(description.account_weekly_limit, 3);
    for (shop, item) in [
        (SHOP, 490015808),
        (SHOP, 490015809),
        (SHOP, 10315126),
        (100000348, ITEM),
        (0, ITEM),
        (SHOP, u32::MAX),
    ] {
        assert_eq!(palace_weekly_description(shop, item), None);
        assert_eq!(
            observe_palace_weekly_opportunity(shop, item, THURSDAY, THURSDAY, History::Unknown),
            Err(E::UnknownOffer)
        );
    }
}

#[test]
fn thursday_06_beijing_service_week_crosses_utc_wednesday_not_monday_or_saturday() {
    for (seconds, expected) in [
        (THURSDAY - 1, 20804),
        (THURSDAY, 20811),
        (THURSDAY + 172_800 - 1, 20811),
        (THURSDAY + 172_800, 20811),
        (1_798_408_799, 20811),
        (1_798_408_800, 20811),
        (1_798_667_999, 20811),
        (1_798_668_000, 20818),
        (-7_201, -7),
        (-7_200, 0),
        (0, 0),
    ] {
        let actual = PalaceServiceWeek::from_unix_seconds(seconds).unwrap();
        assert_eq!(actual, week(expected));
        assert_eq!(actual.thursday_ordinal(), expected);
    }
}

#[test]
fn invalid_week_identity_and_original_calendar_overflow_are_rejected() {
    for ordinal in [i64::MIN, -719_166, -719_162, 1, 2, 2_932_896, i64::MAX] {
        assert_eq!(
            PalaceServiceWeek::from_thursday_ordinal(ordinal),
            Err(E::InvalidServiceDate)
        );
    }
    for at in [i64::MIN, -62_135_596_800, 253_402_272_000, i64::MAX] {
        assert_eq!(
            PalaceServiceWeek::from_unix_seconds(at),
            Err(E::InvalidServiceDate)
        );
    }
    assert_eq!(
        PalaceServiceWeek::from_unix_seconds(253_402_271_999).unwrap(),
        week(2_932_895)
    );
}

#[test]
fn qualified_complete_history_is_an_observation_not_a_consumed_opportunity() {
    for (prior, remaining) in [
        (None, 3),
        (
            Some(Counter {
                week: week(20804),
                used: 3,
            }),
            3,
        ),
        (
            Some(Counter {
                week: week(20811),
                used: 0,
            }),
            3,
        ),
        (
            Some(Counter {
                week: week(20811),
                used: 1,
            }),
            2,
        ),
        (
            Some(Counter {
                week: week(20811),
                used: 2,
            }),
            1,
        ),
        (
            Some(Counter {
                week: week(20811),
                used: 3,
            }),
            0,
        ),
    ] {
        let history = History::Complete { prior };
        let observed = read(THURSDAY, history).unwrap();
        assert_eq!(observed.week, week(20811));
        assert_eq!(observed.remaining, remaining);
        assert_eq!(read(THURSDAY, history).unwrap(), observed);
    }
    assert_eq!(read(THURSDAY, History::Unknown), Err(E::UnknownHistory));
    for used in [i32::MIN, -1, 4, i32::MAX] {
        let invalid = Counter {
            week: week(20811),
            used,
        };
        assert_eq!(
            read(
                THURSDAY,
                History::Complete {
                    prior: Some(invalid)
                }
            ),
            Err(E::InvalidHistory)
        );
    }
    let future = Counter {
        week: week(20818),
        used: 0,
    };
    assert_eq!(
        read(
            THURSDAY,
            History::Complete {
                prior: Some(future)
            }
        ),
        Err(E::ContradictoryFutureHistory)
    );
    assert_eq!(
        observe_palace_weekly_opportunity(
            SHOP,
            ITEM,
            THURSDAY - 1,
            THURSDAY,
            History::Complete { prior: None }
        ),
        Err(E::ChangedServiceWeek)
    );
}
