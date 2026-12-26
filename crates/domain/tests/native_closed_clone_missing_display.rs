use dof100_domain::native_avatar_period_display::AvatarPeriodDisplayError;
use dof100_domain::native_closed_clone_missing_display::{
    ClosedCloneDisplayError as E, ClosedCloneSlotObservation as S,
    observe_closed_clone_missing_display,
};

const RARE: [u32; 8] = [42601, 42603, 42605, 42609, 42611, 42615, 42607, 42613];
const UNIQUE: [u32; 8] = [
    401550201, 401560132, 401570103, 401500167, 401510140, 401540137, 401520116, 401530110,
];
const DAY: i64 = 86_400;
const NOW: i64 = 1_700_000_000;

fn piece(template: u32, period: i32, purchased: i64) -> S {
    S::Piece {
        template,
        raw_period: Some(period),
        purchased_at_unix: Some(purchased),
    }
}

fn permanent(templates: [u32; 8]) -> [S; 8] {
    templates.map(|template| piece(template, 3, NOW))
}

#[test]
fn original_closed_families_and_live_mixed_periods() {
    for templates in [RARE, UNIQUE] {
        assert_eq!(
            observe_closed_clone_missing_display(Some(NOW), &permanent(templates)),
            Ok(0)
        );
        let mut slots = permanent(templates);
        slots[0] = piece(templates[0], 1, NOW - 6 * DAY);
        slots[1] = piece(templates[1], 2, NOW - 29 * DAY);
        assert_eq!(
            observe_closed_clone_missing_display(Some(NOW), &slots),
            Ok(0)
        );
        slots[0] = piece(templates[0], 1, NOW - 8 * DAY);
        assert_eq!(
            observe_closed_clone_missing_display(Some(NOW), &slots),
            Ok(1)
        );
        slots[0] = piece(templates[0], 1, NOW - 6 * DAY);
        slots[1] = piece(templates[1], 2, NOW - 31 * DAY);
        assert_eq!(
            observe_closed_clone_missing_display(Some(NOW), &slots),
            Ok(1)
        );
    }
}

#[test]
fn exact_expiry_second_and_missing_counts() {
    let mut slots = permanent(RARE);
    for (period, days) in [(1, 7), (2, 30)] {
        slots[0] = piece(RARE[0], period, NOW - days * DAY);
        for (now, expected) in [(NOW - 1, 0), (NOW, 1), (NOW + 1, 1)] {
            assert_eq!(
                observe_closed_clone_missing_display(Some(now), &slots),
                Ok(expected)
            );
        }
    }
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &[S::Empty; 8]),
        Ok(8)
    );
}

#[test]
fn known_ordinary_replacement_and_explicit_empty_slot() {
    let mut slots = permanent(RARE);
    slots[0] = piece(39032, 3, NOW);
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &slots),
        Ok(1)
    );
    slots[7] = S::Empty;
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &slots),
        Ok(2)
    );
    slots[0] = piece(RARE[0], 3, NOW);
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &slots),
        Ok(1)
    );
}

#[test]
fn refuses_unknown_or_out_of_fixture_observations() {
    let mut slots = permanent(RARE);
    slots[0] = S::Unknown;
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &slots),
        Err(E::UnknownObservation)
    );
    slots[0] = piece(RARE[1], 3, NOW);
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &slots),
        Err(E::UnsupportedTemplateOrSlot)
    );
    slots[0] = piece(0, 3, NOW);
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &slots),
        Err(E::UnsupportedTemplateOrSlot)
    );
    slots[0] = piece(39032, 1, NOW);
    assert_eq!(
        observe_closed_clone_missing_display(Some(NOW), &slots),
        Err(E::UnsupportedOrdinaryPeriod)
    );
}

#[test]
fn requires_complete_period_and_time_evidence() {
    let mut slots = permanent(UNIQUE);
    for (raw_period, purchased_at_unix, error) in [
        (None, Some(NOW), AvatarPeriodDisplayError::UnknownPeriod),
        (
            Some(4),
            Some(NOW),
            AvatarPeriodDisplayError::UnsupportedPeriod,
        ),
        (Some(3), None, AvatarPeriodDisplayError::UnknownPurchasedAt),
        (Some(3), Some(-1), AvatarPeriodDisplayError::InvalidTime),
        (
            Some(1),
            Some(i64::MAX),
            AvatarPeriodDisplayError::ExpiryOutOfRange,
        ),
    ] {
        slots[0] = S::Piece {
            template: UNIQUE[0],
            raw_period,
            purchased_at_unix,
        };
        assert_eq!(
            observe_closed_clone_missing_display(Some(NOW), &slots),
            Err(E::Period(error))
        );
    }
    assert_eq!(
        observe_closed_clone_missing_display(None, &[S::Empty; 8]),
        Err(E::UnknownTime)
    );
    assert_eq!(
        observe_closed_clone_missing_display(Some(-1), &[S::Empty; 8]),
        Err(E::InvalidTime)
    );
}
