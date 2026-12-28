//! Read-only validation of the original ordinary dungeon receipt key format.
//!
//! The native source records successful pickup/card commits in one map. A
//! canonical key is not a proof of ownership or a grant. Live observations
//! must be supplied only with confirmed same-visit ground keys by the host;
//! archived observations intentionally cannot become a live observation.
pub mod fifth_visit;
pub mod fourth_visit;
pub mod third_visit;

use std::{
    collections::BTreeSet,
    num::{NonZeroU32, NonZeroU64},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReceiptVisit(NonZeroU64);

impl ReceiptVisit {
    pub fn from_ticks(ticks: i64) -> Option<Self> {
        Some(Self(NonZeroU64::new(u64::try_from(ticks).ok()?)?))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct GroundReceiptKey(NonZeroU32);

impl GroundReceiptKey {
    pub fn from_key(key: u32) -> Option<Self> {
        Some(Self(NonZeroU32::new(key)?))
    }

    /// Canonical historical representation; does not grant a pickup.
    pub fn value(self) -> u32 {
        self.0.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ReceiptKey {
    Card(ReceiptVisit),
    Pickup(ReceiptVisit, GroundReceiptKey),
}

fn visit(text: &str) -> Option<ReceiptVisit> {
    let value: i64 = text.parse().ok()?;
    if value.to_string() != text {
        return None;
    }
    ReceiptVisit::from_ticks(value)
}

fn ground(text: &str) -> Option<GroundReceiptKey> {
    let value: u32 = text.parse().ok()?;
    if value.to_string() != text {
        return None;
    }
    GroundReceiptKey::from_key(value)
}

fn parse_key(text: &str) -> Option<ReceiptKey> {
    let mut parts = text.split(':');
    let kind = parts.next()?;
    let visit = visit(parts.next()?)?;
    let key = match kind {
        "card" => ReceiptKey::Card(visit),
        "pickup" => ReceiptKey::Pickup(visit, ground(parts.next()?)?),
        _ => return None,
    };
    parts.next().is_none().then_some(key)
}

/// The current visit's card receipt is absent before the original claim,
/// and present only after the actual original claim has committed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardReceiptPhase {
    BeforeCurrentClaim,
    AfterCurrentClaim,
}

fn validate_map<'a>(
    prior: ReceiptVisit,
    current: ReceiptVisit,
    phase: CardReceiptPhase,
    entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<BTreeSet<GroundReceiptKey>> {
    if prior >= current {
        return None;
    }
    let mut cards = BTreeSet::new();
    let mut pickups = BTreeSet::new();
    for (name, value) in entries {
        if value != Some(true) {
            return None;
        }
        match parse_key(name)? {
            ReceiptKey::Card(visit) => {
                if (visit != prior && visit != current) || !cards.insert(visit) {
                    return None;
                }
            }
            ReceiptKey::Pickup(visit, ground) => {
                if visit != current || !pickups.insert(ground) {
                    return None;
                }
            }
        }
    }
    let expected = match phase {
        CardReceiptPhase::BeforeCurrentClaim => BTreeSet::from([prior]),
        CardReceiptPhase::AfterCurrentClaim => BTreeSet::from([prior, current]),
    };
    (cards == expected).then_some(pickups)
}

/// Compare the complete physical receipt map against the exact set of keys
/// already confirmed by live, current-owner, same-entry physical pickup
/// commits. This predicate neither grants items nor authorizes an action.
pub fn live_receipts_match<'a>(
    prior: ReceiptVisit,
    current: ReceiptVisit,
    phase: CardReceiptPhase,
    entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
    confirmed_same_visit_pickups: &BTreeSet<GroundReceiptKey>,
) -> bool {
    validate_map(prior, current, phase, entries)
        .is_some_and(|picked| picked == *confirmed_same_visit_pickups)
}

/// A distinct read-only archive observation for the current known historical
/// visit after its card claim. It is not accepted by the live validator as
/// confirmed ground evidence. A stored map alone cannot prove old actions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchivedReceiptObservation {
    pickup_count: usize,
}

impl ArchivedReceiptObservation {
    pub fn pickup_count(&self) -> usize {
        self.pickup_count
    }
}

/// Observe a physically saved archive with independently known prior and
/// current visits. The caller must independently establish current owner,
/// role and archive/task shape, with no pending reservation; this helper
/// checks no such authority, produces no grant and makes no claims.
pub fn observe_closed_archive<'a>(
    prior: ReceiptVisit,
    current: ReceiptVisit,
    entries: impl IntoIterator<Item = (&'a str, Option<bool>)>,
) -> Option<ArchivedReceiptObservation> {
    Some(ArchivedReceiptObservation {
        pickup_count: validate_map(prior, current, CardReceiptPhase::AfterCurrentClaim, entries)?
            .len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn visits() -> (ReceiptVisit, ReceiptVisit) {
        (
            ReceiptVisit::from_ticks(1).unwrap(),
            ReceiptVisit::from_ticks(2).unwrap(),
        )
    }

    #[test]
    fn canonical_format_and_positive_widths_only() {
        for malformed in [
            "pickup:02:1",
            "pickup:+2:1",
            "pickup:2:01",
            "pickup:2:+1",
            "pickup:2:0",
            "pickup:0:1",
            "pickup:-2:1",
            "pickup:2:4294967296",
            "pickup:9223372036854775808:1",
            "pickup:2:1:0",
            "pickup::1",
            "card:2:1",
            "card:02",
            "card:0",
            " card:1",
            "pickup:2:1 ",
            "raid-card:1",
            "unknown:2:1",
        ] {
            assert_eq!(parse_key(malformed), None);
        }
        assert!(parse_key("pickup:9223372036854775807:4294967295").is_some());
    }

    #[test]
    fn live_exact_set_rejects_unconfirmed_missing_or_wrong_visit() {
        let (prior, current) = visits();
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(7).unwrap()]);
        let good = [("card:1", Some(true)), ("pickup:2:7", Some(true))];
        assert!(live_receipts_match(
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            good,
            &confirmed
        ));
        for bad in [
            [("card:1", Some(true)), ("pickup:1:7", Some(true))],
            [("card:1", Some(true)), ("pickup:2:8", Some(true))],
            [("card:1", Some(true)), ("pickup:2:7", Some(false))],
            [("card:1", Some(true)), ("pickup:2:7", None)],
            [("card:2", Some(true)), ("pickup:2:7", Some(true))],
        ] {
            assert!(!live_receipts_match(
                prior,
                current,
                CardReceiptPhase::BeforeCurrentClaim,
                bad,
                &confirmed
            ));
        }
        assert!(!live_receipts_match(
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            [("card:1", Some(true))],
            &confirmed
        ));
        assert!(!live_receipts_match(
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            [good[0], good[1], good[1]],
            &confirmed
        ));
        assert!(!live_receipts_match(
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            good,
            &BTreeSet::new()
        ));
    }

    #[test]
    fn after_claim_observes_only_both_distinct_cards_and_exact_same_visit_pickups() {
        let (prior, current) = visits();
        let picks = BTreeSet::from([GroundReceiptKey::from_key(7).unwrap()]);
        let archived = [
            ("card:1", Some(true)),
            ("pickup:2:7", Some(true)),
            ("card:2", Some(true)),
        ];
        assert!(live_receipts_match(
            prior,
            current,
            CardReceiptPhase::AfterCurrentClaim,
            archived,
            &picks
        ));
        assert!(!live_receipts_match(
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            archived,
            &picks
        ));
        assert!(!live_receipts_match(
            prior,
            current,
            CardReceiptPhase::AfterCurrentClaim,
            archived,
            &BTreeSet::new()
        ));
        assert_eq!(
            observe_closed_archive(prior, current, archived)
                .unwrap()
                .pickup_count(),
            1
        );
        assert!(observe_closed_archive(prior, current, [archived[0], archived[1]]).is_none());
        assert!(
            observe_closed_archive(
                prior,
                current,
                [
                    archived[0],
                    archived[1],
                    archived[2],
                    ("card:3", Some(true))
                ]
            )
            .is_none()
        );
        assert!(observe_closed_archive(current, prior, archived).is_none());
        assert!(observe_closed_archive(current, current, archived).is_none());
    }
}
