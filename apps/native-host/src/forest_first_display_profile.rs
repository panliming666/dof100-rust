//! A127 detached exact fixed-source visibility/observed phase model.
//! This is not a runtime permission, not a selected owner witness, and
//! cannot publish, save, authorize Forest entry, or alter generic activity
//! visibility. Future real current-owner transport must establish each
//! observation independently and use a separate opaque document CAS.
use crate::{activity_control::ActivitySnapshot, live_activity_schedule::LiveActivityView};

const PORTAL: u16 = 10003;
const FOREST: u16 = 4188;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Closed,
    PortalOnly,
    ForestOnly,
    Pair,
}

impl Kind {
    pub(crate) fn from_exact_profile(
        raw: &ActivitySnapshot,
        live: &LiveActivityView,
    ) -> Option<Self> {
        let encoded = serde_json::to_string(raw).ok()?;
        if live.rejected
            || raw.revision != live.schedule.revision
            || crate::journey_schedule::JourneySchedule::from_shared_json(&encoded)
                .ok()
                .as_ref()
                != Some(&live.schedule)
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw
                .events
                .iter()
                .any(|e| e.enabled && !matches!(e.id, PORTAL | FOREST))
        {
            return None;
        }
        let portal = raw.events.iter().find(|e| e.id == PORTAL)?;
        let forest = raw.events.iter().find(|e| e.id == FOREST)?;
        if portal.start_utc.is_some()
            || portal.end_utc.is_some()
            || forest.start_utc.is_some()
            || forest.end_utc.is_some()
        {
            return None;
        }
        match (raw.master_enabled, portal.enabled, forest.enabled) {
            (false, false, false) => Some(Self::Closed),
            (true, true, false) => Some(Self::PortalOnly),
            (true, false, true) => Some(Self::ForestOnly),
            (true, true, true) => Some(Self::Pair),
            // Only the four operator profiles observed in actual #670.
            _ => None,
        }
    }

    // Decoded original ActivityControl.VisibilityPacket. Its transport
    // compression and current owner publication are separate proof steps.
    pub(crate) fn source_visibility(self) -> Vec<u8> {
        let mut ids = vec![414u16, 462, 482, 2449];
        if matches!(self, Self::ForestOnly | Self::Pair) {
            ids.push(FOREST);
        }
        if matches!(self, Self::PortalOnly | Self::Pair) {
            ids.push(PORTAL);
        }
        let count = u16::try_from(ids.len()).expect("fixed at most six source rows");
        let mut body = Vec::with_capacity(2 + 15 * ids.len() + 1);
        body.extend_from_slice(&count.to_le_bytes());
        for id in ids {
            body.extend_from_slice(&id.to_le_bytes());
            body.push(1);
            body.extend_from_slice(&[0; 12]);
        }
        body.push(0);
        body
    }
}

/// Pure observed source sequence (the caller must prove actual authenticated
/// current owner and successful wire publication). Revisions, endpoints,
/// dates, verified selection, and store CAS are deliberately not here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Observed {
    #[default]
    Unverified,
    ClosedReady,
    PortalOnly,
    ForestOnly,
    FirstPairPublished,
    BrokenAfterPair,
}

impl Observed {
    // No operation can infer a prior ready state from a client request.
    // This pure transition is a comparator only, not a token of authority.
    pub(crate) fn expected_next(self, actual_view: Kind) -> Option<Self> {
        match (self, actual_view) {
            (Self::Unverified, Kind::Closed) => Some(Self::ClosedReady),
            (Self::ClosedReady, Kind::Closed) => Some(Self::ClosedReady),
            (Self::ClosedReady, Kind::PortalOnly) => Some(Self::PortalOnly),
            (Self::PortalOnly, Kind::ForestOnly) => Some(Self::ForestOnly),
            (Self::ForestOnly, Kind::Pair) => Some(Self::FirstPairPublished),
            (Self::FirstPairPublished, Kind::Pair) => Some(Self::FirstPairPublished),
            (Self::FirstPairPublished, Kind::ForestOnly) => Some(Self::BrokenAfterPair),
            (Self::BrokenAfterPair, Kind::Pair) => Some(Self::FirstPairPublished),
            (Self::FirstPairPublished | Self::BrokenAfterPair, Kind::Closed) => {
                Some(Self::ClosedReady)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn profile(master: bool, portal: bool, forest: bool, extra: bool) -> Option<Kind> {
        let text = json!({
            "Revision":1,
            "MasterEnabled":master,
            "Events":[
                {"Id":PORTAL,"Name":"Portal","Enabled":portal},
                {"Id":FOREST,"Name":"Forest","Enabled":forest},
                {"Id":2403,"Name":"GoldenDust","Enabled":false},
                {"Id":601,"Name":"Pixel","Enabled":extra}
            ]
        })
        .to_string();
        let raw = ActivitySnapshot::parse(&text).unwrap();
        let schedule = crate::journey_schedule::JourneySchedule::from_shared_json(&text).unwrap();
        Kind::from_exact_profile(
            &raw,
            &LiveActivityView {
                schedule,
                generation: 1,
                rejected: false,
            },
        )
    }

    #[test]
    fn exact_four_original_visibility_only() {
        for (master, portal, forest, kind, ids) in [
            (
                false,
                false,
                false,
                Kind::Closed,
                vec![414u16, 462, 482, 2449],
            ),
            (
                true,
                true,
                false,
                Kind::PortalOnly,
                vec![414u16, 462, 482, 2449, PORTAL],
            ),
            (
                true,
                false,
                true,
                Kind::ForestOnly,
                vec![414u16, 462, 482, 2449, FOREST],
            ),
            (
                true,
                true,
                true,
                Kind::Pair,
                vec![414u16, 462, 482, 2449, FOREST, PORTAL],
            ),
        ] {
            assert_eq!(profile(master, portal, forest, false), Some(kind));
            let body = kind.source_visibility();
            assert_eq!(body.len(), 2 + 15 * ids.len() + 1);
            assert_eq!(&body[..2], &(ids.len() as u16).to_le_bytes());
            for (row, id) in body[2..body.len() - 1].chunks_exact(15).zip(ids) {
                assert_eq!(&row[..2], &id.to_le_bytes());
                assert_eq!(row[2], 1);
                assert_eq!(&row[3..], &[0; 12]);
            }
            assert_eq!(body.last(), Some(&0));
            assert_eq!(profile(master, portal, forest, true), None);
        }
        assert_eq!(profile(false, true, false, false), None);
        assert_eq!(profile(true, false, false, false), None);
    }

    #[test]
    fn original_observed_sequence_without_inferred_eligibility() {
        let mut phase = Observed::Unverified;
        assert_eq!(phase.expected_next(Kind::Pair), None);
        phase = phase.expected_next(Kind::Closed).unwrap();
        assert_eq!(phase.expected_next(Kind::Pair), None);
        phase = phase.expected_next(Kind::PortalOnly).unwrap();
        phase = phase.expected_next(Kind::ForestOnly).unwrap();
        phase = phase.expected_next(Kind::Pair).unwrap();
        assert_eq!(phase, Observed::FirstPairPublished);
        assert_eq!(phase.expected_next(Kind::Pair), Some(phase));
        phase = phase.expected_next(Kind::ForestOnly).unwrap();
        assert_eq!(phase, Observed::BrokenAfterPair);
        assert_eq!(
            phase.expected_next(Kind::Pair),
            Some(Observed::FirstPairPublished)
        );
    }
}
