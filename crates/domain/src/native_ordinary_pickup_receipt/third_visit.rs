//! Pure continuation for the third ordinary visit after precisely the
//! already-closed 3145 and 3146 visits. This does not establish identity,
//! admit a visit, issue a pickup, produce a receipt, or award any asset.
//!
//! At the actual successful native entry the host must separately verify
//! its current owner, physical snapshot and new server-issued visit, then
//! retain this observation of that snapshot without replacing it from
//! later raw receipt maps. Only its actual successful same-visit pickup
//! commits may supply the confirmed set used below.

use super::{
    CardReceiptPhase, GroundReceiptKey, ReceiptKey, ReceiptVisit, observe_closed_archive, parse_key,
};
use std::collections::BTreeSet;

/// Immutable observation of a valid closed two-visit receipt map. The
/// private canonical set is only historical data, never a live proof,
/// account credential or way to build a pickup ledger.
// Clone only the historical immutable canonical data when a live session
// copies its private entry witness; this does not construct an authority.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClosedTwoVisitBaseline {
    current: ReceiptVisit,
    entries: BTreeSet<ReceiptKey>,
}

/// Observe the exact existing two-visit archive. This reuses the original
/// closed-archive validator, so the second visit may preserve its real
/// pickups, but the unsupported first-visit pickups, other card visits,
/// false/malformed receipts and duplicate entries are still rejected.
/// The current visit must already be the host's actual newly recorded
/// entry; binding it here prevents this observation from being reused for
/// a different visit, but does not certify that the entry occurred.
pub fn observe_baseline<'a>(
    first: ReceiptVisit,
    second: ReceiptVisit,
    current: ReceiptVisit,
    entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ClosedTwoVisitBaseline> {
    if current <= second {
        return None;
    }
    let entries = entries.into_iter().collect::<Vec<_>>();
    observe_closed_archive(first, second, entries.iter().copied())?;
    let entries = entries
        .into_iter()
        .map(|(name, _)| parse_key(name))
        .collect::<Option<BTreeSet<_>>>()?;
    Some(ClosedTwoVisitBaseline { current, entries })
}

/// Compare the actual complete current physical map with the retained
/// baseline plus only the actual third visit's confirmed pickups, and
/// its card receipt only in the post-claim phase. The host must already
/// establish the current same-owner visit and actual successful commit
/// authority; this pure comparison is not a substitute for those checks.
/// Canonical parsed keys with true values are bijective with the supported
/// raw map entries, so removal, replacement or extension of old entries
/// cannot pass the comparison.
pub fn third_visit_receipts_match<'a>(
    baseline: &ClosedTwoVisitBaseline,
    current: ReceiptVisit,
    phase: CardReceiptPhase,
    physical_entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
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
    for (name, value) in physical_entries {
        let Some(key) = parse_key(name) else {
            return false;
        };
        if value != Some(true) || !actual.insert(key) {
            return false;
        }
    }
    actual == expected
}

/// Immutable historical observation of an abandoned attempt. Constructing
/// this does not authorize a retreat, a new entry, or a pickup. The host
/// must retain it only after its genuine current-owner exit transition,
/// using the live confirmed set from successful same-entry commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AbandonedVisitObservation {
    last: ReceiptVisit,
    entries: BTreeSet<ReceiptKey>,
}

impl AbandonedVisitObservation {
    /// Observe a later legitimately closed visit against the complete
    /// retained historical map. This returns only canonical historical
    /// data inside the domain module, never its live pickup ledger.
    pub(super) fn closed_after<'a>(
        &self,
        completed: ReceiptVisit,
        physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
    ) -> Option<BTreeSet<ReceiptKey>> {
        self.closed_after_many(&[completed], physical)
    }

    /// Observe consecutive known completed visits after retained abandoned
    /// history. The caller has their actual persisted task/marker shape;
    /// we only compare canonical true historical receipts.
    pub(super) fn closed_after_many<'a>(
        &self,
        completed: &[ReceiptVisit],
        physical: impl IntoIterator<Item = (&'a str, Option<bool>)>,
    ) -> Option<BTreeSet<ReceiptKey>> {
        if completed.is_empty()
            || completed[0] <= self.last
            || completed.windows(2).any(|w| w[0] >= w[1])
        {
            return None;
        }
        let expected_cards = completed.iter().copied().collect::<BTreeSet<_>>();
        let mut actual = BTreeSet::new();
        let mut cards = BTreeSet::new();
        for (name, value) in physical {
            let key = parse_key(name)?;
            if value != Some(true) || !actual.insert(key) {
                return None;
            }
            if !self.entries.contains(&key) {
                match key {
                    ReceiptKey::Card(visit) if expected_cards.contains(&visit) => {
                        cards.insert(visit);
                    }
                    ReceiptKey::Pickup(visit, _) if expected_cards.contains(&visit) => {}
                    _ => return None,
                }
            }
        }
        (cards == expected_cards && self.entries.is_subset(&actual)).then_some(actual)
    }
}

pub fn observe_abandoned_visit<'a>(
    baseline: &ClosedTwoVisitBaseline,
    current: ReceiptVisit,
    physical_entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
    confirmed_current_pickups: &BTreeSet<GroundReceiptKey>,
) -> Option<AbandonedVisitObservation> {
    if !third_visit_receipts_match(
        baseline,
        current,
        CardReceiptPhase::BeforeCurrentClaim,
        physical_entries,
        confirmed_current_pickups,
    ) {
        return None;
    }
    let mut entries = baseline.entries.clone();
    for &ground in confirmed_current_pickups {
        entries.insert(ReceiptKey::Pickup(current, ground));
    }
    Some(AbandonedVisitObservation {
        last: current,
        entries,
    })
}

/// Bind retained immutable historical data to a later actual visit.
/// Never reconstruct an abandoned history from raw receipt prefixes.
/// The host must independently establish the actual successful new entry
/// and that the retained observation is from the same current owner.
pub fn observe_after_abandoned_visit<'a>(
    history: &AbandonedVisitObservation,
    next: ReceiptVisit,
    physical_entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ClosedTwoVisitBaseline> {
    if next <= history.last {
        return None;
    }
    let mut actual = BTreeSet::new();
    for (name, value) in physical_entries {
        let key = parse_key(name)?;
        if value != Some(true) || !actual.insert(key) {
            return None;
        }
    }
    if actual != history.entries {
        return None;
    }
    Some(ClosedTwoVisitBaseline {
        current: next,
        entries: history.entries.clone(),
    })
}

/// A completed third-visit archive observation, intentionally distinct
/// from a retained live baseline or a confirmed ground set.
#[derive(Debug, PartialEq, Eq)]
pub struct ClosedThirdVisitObservation {
    current_pickup_count: usize,
}

impl ClosedThirdVisitObservation {
    pub fn current_pickup_count(&self) -> usize {
        self.current_pickup_count
    }
}

/// Read a historical three-visit archive. This checks canonical truth and
/// exact card-visit membership, preserving the second visit's old pickups.
/// It never returns raw pickup keys, a baseline or live entry authority.
pub fn observe_closed_third_archive<'a>(
    first: ReceiptVisit,
    second: ReceiptVisit,
    current: ReceiptVisit,
    entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ClosedThirdVisitObservation> {
    if current <= second {
        return None;
    }
    let mut previous_entries = Vec::new();
    let mut seen = BTreeSet::new();
    let mut current_card = false;
    let mut current_pickup_count = 0usize;
    for (name, value) in entries {
        let key = parse_key(name)?;
        if value != Some(true) || !seen.insert(key) {
            return None;
        }
        match key {
            ReceiptKey::Card(visit) if visit == current => current_card = true,
            ReceiptKey::Pickup(visit, _) if visit == current => current_pickup_count += 1,
            ReceiptKey::Card(visit) if visit == first || visit == second => {
                previous_entries.push((name, value));
            }
            ReceiptKey::Pickup(visit, _) if visit == second => {
                previous_entries.push((name, value));
            }
            _ => return None,
        }
    }
    observe_closed_archive(first, second, previous_entries)?;
    current_card.then_some(ClosedThirdVisitObservation {
        current_pickup_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(n: i64) -> ReceiptVisit {
        ReceiptVisit::from_ticks(n).unwrap()
    }

    #[test]
    fn abandoned_history_is_retained_only_from_exact_detached_observation() {
        let closed = [
            ("card:10", Some(true)),
            ("card:20", Some(true)),
            ("pickup:20:7", Some(true)),
        ];
        let baseline = observe_baseline(visit(10), visit(20), visit(30), closed).unwrap();
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(7).unwrap()]);
        let mut first = closed.to_vec();
        first.push(("pickup:30:7", Some(true)));
        let history =
            observe_abandoned_visit(&baseline, visit(30), first.iter().copied(), &confirmed)
                .unwrap();
        assert!(
            observe_abandoned_visit(
                &baseline,
                visit(30),
                first.iter().copied(),
                &BTreeSet::new(),
            )
            .is_none()
        );
        let mut wrong = first.clone();
        wrong.push(("card:30", Some(true)));
        assert!(observe_abandoned_visit(&baseline, visit(30), wrong, &confirmed).is_none());
        assert!(
            observe_after_abandoned_visit(&history, visit(30), first.iter().copied()).is_none()
        );
        assert!(observe_after_abandoned_visit(&history, visit(40), closed).is_none());
        let next =
            observe_after_abandoned_visit(&history, visit(40), first.iter().copied()).unwrap();
        assert!(third_visit_receipts_match(
            &next,
            visit(40),
            CardReceiptPhase::BeforeCurrentClaim,
            first.iter().copied(),
            &BTreeSet::new(),
        ));
        let second =
            observe_abandoned_visit(&next, visit(40), first.iter().copied(), &BTreeSet::new())
                .unwrap();
        assert!(observe_after_abandoned_visit(&second, visit(35), first.iter().copied()).is_none());
        let final_visit =
            observe_after_abandoned_visit(&second, visit(50), first.iter().copied()).unwrap();
        let mut settled = first;
        settled.push(("card:50", Some(true)));
        assert!(third_visit_receipts_match(
            &final_visit,
            visit(50),
            CardReceiptPhase::AfterCurrentClaim,
            settled,
            &BTreeSet::new(),
        ));
    }

    #[test]
    fn detached_third_visit_comparison_preserves_closed_history() {
        // Structural receipt observations only: no role, live entry,
        // ownership, pickup, commit or card is created by the test.
        let closed = [
            ("card:10", Some(true)),
            ("card:20", Some(true)),
            ("pickup:20:7", Some(true)),
        ];
        let baseline = observe_baseline(visit(10), visit(20), visit(30), closed).unwrap();
        let current = visit(30);
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(7).unwrap()]);
        let mut before = closed.to_vec();
        before.push(("pickup:30:7", Some(true)));
        assert!(third_visit_receipts_match(
            &baseline,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            before.iter().copied(),
            &confirmed,
        ));
        assert!(!third_visit_receipts_match(
            &baseline,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            before.iter().copied(),
            &BTreeSet::new(),
        ));
        let mut after = before.clone();
        after.push(("card:30", Some(true)));
        assert!(third_visit_receipts_match(
            &baseline,
            current,
            CardReceiptPhase::AfterCurrentClaim,
            after.iter().copied(),
            &confirmed,
        ));
        assert!(!third_visit_receipts_match(
            &baseline,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            after.iter().copied(),
            &confirmed,
        ));
        assert!(!third_visit_receipts_match(
            &baseline,
            current,
            CardReceiptPhase::AfterCurrentClaim,
            before.iter().copied(),
            &confirmed,
        ));
        // A third visit with no pickups preserves the complete baseline.
        assert!(third_visit_receipts_match(
            &baseline,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            closed,
            &BTreeSet::new(),
        ));
    }

    #[test]
    fn detached_third_visit_rejects_changed_history_and_other_visits() {
        let closed = [
            ("card:10", Some(true)),
            ("card:20", Some(true)),
            ("pickup:20:7", Some(true)),
        ];
        let baseline = observe_baseline(visit(10), visit(20), visit(30), closed).unwrap();
        let empty = BTreeSet::new();
        for old in [visit(10), visit(20), visit(40)] {
            assert!(!third_visit_receipts_match(
                &baseline,
                old,
                CardReceiptPhase::BeforeCurrentClaim,
                closed,
                &empty,
            ));
        }
        for invalid in [
            vec![closed[0], closed[1]],
            vec![closed[0], closed[1], ("pickup:20:8", Some(true))],
            vec![closed[0], closed[1], ("pickup:20:7", Some(false))],
            vec![("card:10", None), closed[1], closed[2]],
            vec![closed[0], closed[1], closed[2], closed[2]],
            vec![closed[0], closed[1], closed[2], ("pickup:20:8", Some(true))],
            vec![closed[0], closed[1], closed[2], ("pickup:10:8", Some(true))],
            vec![closed[0], closed[1], closed[2], ("pickup:30:7", Some(true))],
            vec![closed[0], closed[1], closed[2], ("pickup:40:7", Some(true))],
            vec![closed[0], closed[1], closed[2], ("card:40", Some(true))],
            vec![
                closed[0],
                closed[1],
                closed[2],
                ("pickup:030:7", Some(true)),
            ],
        ] {
            assert!(!third_visit_receipts_match(
                &baseline,
                visit(30),
                CardReceiptPhase::BeforeCurrentClaim,
                invalid,
                &empty,
            ));
        }
    }

    #[test]
    fn historical_third_observer_returns_only_the_closed_pickup_count() {
        let closed = [
            ("card:10", Some(true)),
            ("card:20", Some(true)),
            ("pickup:20:7", Some(true)),
            ("pickup:30:7", Some(true)),
            ("card:30", Some(true)),
        ];
        assert_eq!(
            observe_closed_third_archive(visit(10), visit(20), visit(30), closed)
                .unwrap()
                .current_pickup_count(),
            1,
        );
        assert!(
            observe_closed_third_archive(
                visit(10),
                visit(20),
                visit(30),
                closed[..4].iter().copied(),
            )
            .is_none()
        );
        for invalid in [
            ("pickup:10:7", Some(true)),
            ("pickup:40:7", Some(true)),
            ("pickup:30:07", Some(true)),
            ("card:40", Some(true)),
            ("card:30", Some(true)),
        ] {
            let mut wrong = closed.to_vec();
            wrong.push(invalid);
            assert!(observe_closed_third_archive(visit(10), visit(20), visit(30), wrong).is_none());
        }
    }

    #[test]
    fn baseline_observation_is_only_the_existing_closed_two_visit_shape() {
        let closed = [("card:10", Some(true)), ("card:20", Some(true))];
        assert!(observe_baseline(visit(10), visit(20), visit(30), closed).is_some());
        assert!(observe_baseline(visit(10), visit(20), visit(20), closed).is_none());
        assert!(observe_baseline(visit(10), visit(20), visit(10), closed).is_none());
        assert!(observe_baseline(visit(20), visit(10), visit(30), closed).is_none());
        assert!(observe_baseline(visit(10), visit(20), visit(30), [closed[0]]).is_none());
        for invalid in [
            ("pickup:10:7", Some(true)),
            ("pickup:20:07", Some(true)),
            ("pickup:20:7", Some(false)),
            ("card:30", Some(true)),
            ("pickup:30:7", Some(true)),
            ("card:20", Some(true)),
        ] {
            assert!(
                observe_baseline(
                    visit(10),
                    visit(20),
                    visit(30),
                    [closed[0], closed[1], invalid]
                )
                .is_none()
            );
        }
    }
}
