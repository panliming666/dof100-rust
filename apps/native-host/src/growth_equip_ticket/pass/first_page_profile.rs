//! A012 exact operator profile and decoded N108 comparison only.
//! No session proof, activity admission, packet publication or persistence.
use crate::{activity_control::ActivitySnapshot, live_activity_schedule::LiveActivityView};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Closed,
    FirstPage,
}

impl Kind {
    pub(crate) fn from_exact_profile(
        raw: &ActivitySnapshot,
        before: &LiveActivityView,
        after: &LiveActivityView,
    ) -> Option<Self> {
        let encoded = serde_json::to_string(raw).ok()?;
        if before != after
            || before.rejected
            || raw.revision != before.schedule.revision
            || ActivitySnapshot::parse(&encoded).ok().as_ref() != Some(raw)
            || crate::journey_schedule::JourneySchedule::from_shared_json(&encoded)
                .ok()
                .as_ref()
                != Some(&before.schedule)
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != 2520)
        {
            return None;
        }
        let pass = raw.events.iter().find(|e| e.id == 2520)?;
        if pass.start_utc.is_some() || pass.end_utc.is_some() {
            return None;
        }
        match (raw.master_enabled, pass.enabled) {
            (false, false) => Some(Self::Closed),
            (true, true) => Some(Self::FirstPage),
            _ => None,
        }
    }

    /// Compare only the bounded original decoded visibility body, not
    /// compressed bytes or any claim about a successful owner publication.
    pub(crate) fn matches_decoded_visibility(self, observed: &[u8]) -> bool {
        let active = self == Self::FirstPage;
        let ids: &[u16] = if active {
            &[414, 462, 482, 2449, 2520]
        } else {
            &[414, 462, 482, 2449]
        };
        let end = 2 + ids.len() * 15;
        let mut expected = vec![0u8; end + 1 + if active { 50 } else { 0 }];
        expected[..2].copy_from_slice(&(ids.len() as u16).to_le_bytes());
        for (i, id) in ids.iter().enumerate() {
            expected[2 + 15 * i..4 + 15 * i].copy_from_slice(&id.to_le_bytes());
            expected[4 + 15 * i] = 1;
        }
        if active {
            expected[end] = 1;
            expected[end + 1..end + 3].copy_from_slice(&2520u16.to_le_bytes());
            expected[end + 3..end + 7].copy_from_slice(&i32::MAX.to_le_bytes());
        }
        observed == expected
    }
}
