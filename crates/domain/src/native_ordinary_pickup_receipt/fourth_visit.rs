//! Historical observation for the next ordinary story visit after an
//! actual completed third visit. This is not an ownership or entry token.

use super::{
    CardReceiptPhase, GroundReceiptKey, ReceiptKey, ReceiptVisit, parse_key,
    third_visit::{AbandonedVisitObservation, observe_closed_third_archive},
};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedThreeVisitBaseline {
    current: ReceiptVisit,
    entries: BTreeSet<ReceiptKey>,
}

pub fn observe_baseline<'a>(
    first: ReceiptVisit,
    second: ReceiptVisit,
    third: ReceiptVisit,
    current: ReceiptVisit,
    physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ClosedThreeVisitBaseline> {
    if current <= third {
        return None;
    }
    let entries = physical.into_iter().collect::<Vec<_>>();
    observe_closed_third_archive(first, second, third, entries.iter().copied())?;
    Some(ClosedThreeVisitBaseline {
        current,
        entries: entries
            .into_iter()
            .map(|(name, _)| parse_key(name))
            .collect::<Option<_>>()?,
    })
}

/// The old third visit may follow one or more real abandoned attempts.
/// The retained immutable observation came from explicitly recorded host
/// history, not from a raw pickup prefix. The actual later closed visit
/// must preserve it exactly; only then may a new actual visit bind it.
pub fn observe_after_abandoned<'a>(
    history: &AbandonedVisitObservation,
    completed: ReceiptVisit,
    current: ReceiptVisit,
    physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ClosedThreeVisitBaseline> {
    if current <= completed {
        return None;
    }
    Some(ClosedThreeVisitBaseline {
        current,
        entries: history.closed_after(completed, physical)?,
    })
}

pub fn receipts_match<'a>(
    baseline: &ClosedThreeVisitBaseline,
    current: ReceiptVisit,
    phase: CardReceiptPhase,
    physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
    confirmed_current_pickups: &BTreeSet<GroundReceiptKey>,
) -> bool {
    if current != baseline.current {
        return false;
    }
    let mut expected = baseline.entries.clone();
    for &ground in confirmed_current_pickups {
        if !expected.insert(ReceiptKey::Pickup(current, ground)) {
            return false;
        }
    }
    if phase == CardReceiptPhase::AfterCurrentClaim && !expected.insert(ReceiptKey::Card(current)) {
        return false;
    }
    let mut actual = BTreeSet::new();
    for (name, value) in physical {
        let Some(key) = parse_key(name) else {
            return false;
        };
        if value != Some(true) || !actual.insert(key) {
            return false;
        }
    }
    actual == expected
}

/// Historical fourth observation only. The original closed three must
/// remain valid and only the actual final marker's card/pickups are allowed.
/// This cannot produce a live current pickup set or new entry witness.
pub fn observe_closed_fourth_archive<'a>(
    first: ReceiptVisit,
    second: ReceiptVisit,
    third: ReceiptVisit,
    fourth: ReceiptVisit,
    physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> bool {
    if fourth <= third {
        return false;
    }
    let mut prior = Vec::new();
    let mut seen = BTreeSet::new();
    let mut card = false;
    for (name, value) in physical {
        let Some(key) = parse_key(name) else {
            return false;
        };
        if value != Some(true) || !seen.insert(key) {
            return false;
        }
        match key {
            ReceiptKey::Card(visit) if visit == fourth => card = true,
            ReceiptKey::Pickup(visit, _) if visit == fourth => {}
            _ => prior.push((name, value)),
        }
    }
    card && observe_closed_third_archive(first, second, third, prior).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(n: i64) -> ReceiptVisit {
        ReceiptVisit::from_ticks(n).unwrap()
    }

    #[test]
    fn detached_fourth_observation_requires_complete_closed_prior() {
        let prior = [
            ("card:10", Some(true)),
            ("card:20", Some(true)),
            ("pickup:20:7", Some(true)),
            ("card:30", Some(true)),
            ("pickup:30:8", Some(true)),
        ];
        let baseline = observe_baseline(v(10), v(20), v(30), v(40), prior).unwrap();
        assert!(observe_baseline(v(10), v(20), v(30), v(30), prior).is_none());
        assert!(observe_baseline(v(10), v(20), v(30), v(40), prior[..3].iter().copied()).is_none());
        assert!(receipts_match(
            &baseline,
            v(40),
            CardReceiptPhase::BeforeCurrentClaim,
            prior,
            &BTreeSet::new()
        ));
        let mut next = prior.to_vec();
        next.push(("pickup:40:8", Some(true)));
        assert!(!receipts_match(
            &baseline,
            v(40),
            CardReceiptPhase::BeforeCurrentClaim,
            next.iter().copied(),
            &BTreeSet::new()
        ));
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(8).unwrap()]);
        assert!(receipts_match(
            &baseline,
            v(40),
            CardReceiptPhase::BeforeCurrentClaim,
            next.iter().copied(),
            &confirmed
        ));
        next.push(("card:40", Some(true)));
        assert!(receipts_match(
            &baseline,
            v(40),
            CardReceiptPhase::AfterCurrentClaim,
            next.iter().copied(),
            &confirmed
        ));
        assert!(!receipts_match(
            &baseline,
            v(40),
            CardReceiptPhase::BeforeCurrentClaim,
            next.iter().copied(),
            &confirmed
        ));
        next[2] = ("pickup:20:7", Some(false));
        assert!(!receipts_match(
            &baseline,
            v(40),
            CardReceiptPhase::AfterCurrentClaim,
            next,
            &confirmed
        ));
    }
    #[test]
    fn detached_fourth_observation_after_abandonment_keeps_all_old_keys() {
        use super::super::third_visit::{observe_abandoned_visit, observe_baseline as two};
        let prior = [
            ("card:10", Some(true)),
            ("card:20", Some(true)),
            ("pickup:20:7", Some(true)),
        ];
        let baseline = two(v(10), v(20), v(30), prior).unwrap();
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(8).unwrap()]);
        let mut attempted = prior.to_vec();
        attempted.push(("pickup:30:8", Some(true)));
        let history =
            observe_abandoned_visit(&baseline, v(30), attempted.iter().copied(), &confirmed)
                .unwrap();
        let mut closed = attempted.clone();
        closed.push(("card:40", Some(true)));
        closed.push(("pickup:40:9", Some(true)));
        let fourth =
            observe_after_abandoned(&history, v(40), v(50), closed.iter().copied()).unwrap();
        assert!(receipts_match(
            &fourth,
            v(50),
            CardReceiptPhase::BeforeCurrentClaim,
            closed.iter().copied(),
            &BTreeSet::new()
        ));
        assert!(observe_after_abandoned(&history, v(40), v(40), closed.iter().copied()).is_none());
        let mut unknown = closed.clone();
        unknown.push(("pickup:35:8", Some(true)));
        assert!(observe_after_abandoned(&history, v(40), v(50), unknown).is_none());
        let mut removed = closed;
        removed.remove(3);
        assert!(observe_after_abandoned(&history, v(40), v(50), removed).is_none());
        assert!(observe_after_abandoned(&history, v(30), v(50), attempted).is_none());
    }
}
