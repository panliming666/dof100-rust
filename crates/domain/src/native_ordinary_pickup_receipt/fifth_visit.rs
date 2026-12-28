//! Exact historical baseline for the fifth ordinary story visit. All
//! prior closed visits (and any explicitly recorded abandoned attempts)
//! are immutable data. The actual new host entry owns live authority.
use super::{
    CardReceiptPhase, GroundReceiptKey, ReceiptKey, ReceiptVisit,
    fourth_visit::observe_closed_fourth_archive, parse_key, third_visit::AbandonedVisitObservation,
};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedFourVisitBaseline {
    current: ReceiptVisit,
    entries: BTreeSet<ReceiptKey>,
}

pub fn observe_baseline<'a>(
    closed: [ReceiptVisit; 4],
    current: ReceiptVisit,
    physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ClosedFourVisitBaseline> {
    if current <= closed[3] {
        return None;
    }
    let entries = physical.into_iter().collect::<Vec<_>>();
    if !observe_closed_fourth_archive(
        closed[0],
        closed[1],
        closed[2],
        closed[3],
        entries.iter().copied(),
    ) {
        return None;
    }
    Some(ClosedFourVisitBaseline {
        current,
        entries: entries
            .into_iter()
            .map(|(name, _)| parse_key(name))
            .collect::<Option<_>>()?,
    })
}

pub fn observe_after_abandoned<'a>(
    history: &AbandonedVisitObservation,
    completed: [ReceiptVisit; 2],
    current: ReceiptVisit,
    physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ClosedFourVisitBaseline> {
    if current <= completed[1] {
        return None;
    }
    Some(ClosedFourVisitBaseline {
        current,
        entries: history.closed_after_many(&completed, physical)?,
    })
}

pub fn receipts_match<'a>(
    baseline: &ClosedFourVisitBaseline,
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

/// Historical fifth visit observation for re-selection after an actual
/// completed card/hand-in. This cannot reconstruct a live pickup set.
pub fn observe_closed_fifth_archive<'a>(
    visits: [ReceiptVisit; 5],
    physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> bool {
    let [first, second, third, fourth, fifth] = visits;
    if fifth <= fourth {
        return false;
    }
    let mut prior = Vec::new();
    let mut actual = BTreeSet::new();
    let mut card = false;
    for (name, value) in physical {
        let Some(key) = parse_key(name) else {
            return false;
        };
        if value != Some(true) || !actual.insert(key) {
            return false;
        }
        match key {
            ReceiptKey::Card(visit) if visit == fifth => card = true,
            ReceiptKey::Pickup(visit, _) if visit == fifth => {}
            _ => prior.push((name, value)),
        }
    }
    card && observe_closed_fourth_archive(first, second, third, fourth, prior)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(n: i64) -> ReceiptVisit {
        ReceiptVisit::from_ticks(n).unwrap()
    }

    #[test]
    fn detached_fifth_requires_every_closed_prior_card_and_exact_live_map() {
        let prior = [
            ("card:10", Some(true)),
            ("card:20", Some(true)),
            ("pickup:20:1", Some(true)),
            ("card:30", Some(true)),
            ("pickup:30:2", Some(true)),
            ("card:40", Some(true)),
            ("pickup:40:3", Some(true)),
        ];
        let closed = [v(10), v(20), v(30), v(40)];
        let fifth = observe_baseline(closed, v(50), prior).unwrap();
        assert!(observe_baseline(closed, v(40), prior).is_none());
        assert!(observe_baseline(closed, v(50), prior[..5].iter().copied()).is_none());
        assert!(receipts_match(
            &fifth,
            v(50),
            CardReceiptPhase::BeforeCurrentClaim,
            prior,
            &BTreeSet::new()
        ));
        let mut after = prior.to_vec();
        after.push(("pickup:50:3", Some(true)));
        assert!(!receipts_match(
            &fifth,
            v(50),
            CardReceiptPhase::BeforeCurrentClaim,
            after.iter().copied(),
            &BTreeSet::new()
        ));
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(3).unwrap()]);
        assert!(receipts_match(
            &fifth,
            v(50),
            CardReceiptPhase::BeforeCurrentClaim,
            after.iter().copied(),
            &confirmed
        ));
        after.push(("card:50", Some(true)));
        assert!(receipts_match(
            &fifth,
            v(50),
            CardReceiptPhase::AfterCurrentClaim,
            after.iter().copied(),
            &confirmed
        ));
        after[2] = ("pickup:20:1", Some(false));
        assert!(!receipts_match(
            &fifth,
            v(50),
            CardReceiptPhase::AfterCurrentClaim,
            after,
            &confirmed
        ));
    }

    #[test]
    fn detached_fifth_historical_abandoned_attempt_is_not_an_extra_completed_visit() {
        use super::super::third_visit::{observe_abandoned_visit, observe_baseline as two};
        let old = [("card:10", Some(true)), ("card:20", Some(true))];
        let base = two(v(10), v(20), v(30), old).unwrap();
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(7).unwrap()]);
        let mut prior = old.to_vec();
        prior.push(("pickup:30:7", Some(true)));
        let history =
            observe_abandoned_visit(&base, v(30), prior.iter().copied(), &confirmed).unwrap();
        prior.extend([
            ("card:40", Some(true)),
            ("pickup:40:1", Some(true)),
            ("card:50", Some(true)),
            ("pickup:50:2", Some(true)),
        ]);
        let fifth = observe_after_abandoned(&history, [v(40), v(50)], v(60), prior.iter().copied())
            .unwrap();
        assert!(receipts_match(
            &fifth,
            v(60),
            CardReceiptPhase::BeforeCurrentClaim,
            prior.iter().copied(),
            &BTreeSet::new()
        ));
        let mut extra = prior.clone();
        extra.push(("card:30", Some(true)));
        assert!(observe_after_abandoned(&history, [v(40), v(50)], v(60), extra).is_none());
        let mut changed = prior;
        changed[2] = ("pickup:30:8", Some(true));
        assert!(observe_after_abandoned(&history, [v(40), v(50)], v(60), changed).is_none());
    }
}
