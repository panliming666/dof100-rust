//! A074 detached exact source negative-only paid jar quote observation.
//! No runtime registration, owner lookup, debit, item, RNG, award, or grant.
//! The future private live bridge must validate current actual selected
//! owner/peer, source private profile, indexed own row/coin/doc, and actual
//! successful emission before calling the state observation methods.
use crate::{
    activity_control::ActivitySnapshot,
    live_activity_schedule::LiveActivityView,
    online_delivery::OwnerBinding,
    store::{CharacterRecord, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use serde_json::{Value, json};

const SHOP: i32 = 615;
const COIN: i64 = 490026073;
// Source nonfree slot1/id2, exact cost2, never free wood.
const REQUEST: [u8; 12] = [0x67, 2, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];

pub(crate) fn requested(request: &[u8]) -> bool {
    request == REQUEST
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct QuoteProfile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    active: bool,
}
impl QuoteProfile {
    /// Passed only actual raw file and matching validated live generation.
    /// Existing A071 generic visibility and all positive action gates remain
    /// untouched: this profile can support only this refusal observer.
    pub(crate) fn checked(raw: ActivitySnapshot, live: LiveActivityView) -> Option<Self> {
        if live.rejected || raw.revision != live.schedule.revision {
            return None;
        }
        let event = raw.events.iter().find(|e| e.id == SHOP as u16)?;
        if event.start_utc.is_some()
            || event.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != SHOP as u16)
        {
            return None;
        }
        let active = match (
            raw.master_enabled,
            event.enabled,
            live.schedule.jar_shop_default_read_only,
            live.schedule.jar_shop_default_closed,
        ) {
            (true, true, true, false) => true,
            (false, false, false, true) => false,
            _ => return None,
        };
        Some(Self { raw, live, active })
    }

    pub(crate) fn matches_view(&self, live: &LiveActivityView) -> bool {
        &self.live == live
    }

    pub(crate) fn revision(&self) -> i64 {
        self.live.schedule.revision
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Identity<K> {
    binding: K,
    day: i32,
}

/// Actual ordinary zero-currency source-compatible default view; a private
/// future owner wrapper constructs this from current authenticated binding,
/// physical own current row, own shared currency projection and exact
/// durable own Jars display. It is never permission to pay/open anything.
pub(crate) struct CurrentDefault<K> {
    identity: Identity<K>,
    body: [u8; 28],
}

impl CurrentDefault<OwnerBinding> {
    pub(crate) fn checked(
        binding: OwnerBinding,
        row: &CharacterRecord,
        own_shared_danjin_coin: i32,
        document: Option<&Value>,
        now: i64,
    ) -> Result<Option<Self>, StoreError> {
        if row.account_id != binding.account
            || row.id != binding.character
            || row.id == 0
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || own_shared_danjin_coin != 0
        {
            return Ok(None);
        }
        let day = crate::journey::service_day(now)?;
        if day <= 0 {
            return Ok(None);
        }
        let state = row.state()?;
        if state.get("grow_type").and_then(Value::as_u64) != Some(1) {
            return Ok(None);
        }
        let bag = crate::tutorial_flags::inventory(&state, now);
        // Exact canonical physical bag only. Legacy/malformed/time-filtered
        // input is never normalized into a supported no-currency response.
        let raw = &state["inventory"];
        if (if raw.is_null() {
            !bag.is_empty()
        } else {
            raw != &json!(bag)
        }) || bag.iter().any(|item| item.1 == COIN)
        {
            return Ok(None);
        }
        let Some(body) = crate::jar_shop_display::default_body(document, &row.account_id, day)
        else {
            return Ok(None);
        };
        if body != [0; 28] {
            return Ok(None);
        }
        Ok(Some(Self {
            identity: Identity { binding, day },
            body,
        }))
    }
}

#[derive(Clone, PartialEq, Eq)]
struct PublishedQuote<K> {
    identity: Identity<K>,
    revision: i64,
}

pub(crate) struct QuoteState<K> {
    quote: Option<PublishedQuote<K>>,
}
impl<K> Default for QuoteState<K> {
    fn default() -> Self {
        Self { quote: None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reason {
    Closed,
    Stale,
    Insufficient,
}
impl Reason {
    fn text(self) -> &'static str {
        match self {
            Self::Closed => "商店未开启。",
            Self::Stale => "商店状态已更新，请重新选择袖珍罐。",
            Self::Insufficient => "需要土罐的特制金币 ×2，请检查可用数量和道具锁。",
        }
    }
}

/// Exact refusal response only. No positive or mutable business payload;
/// future live caller must revalidate owner/profile immediately before
/// sending and confirm observation only after all actual writes succeed.
pub(crate) struct Refusal<K> {
    prior: PublishedQuote<K>,
    profile: QuoteProfile,
    next: Option<PublishedQuote<K>>,
    packets: Vec<EntryPacket>,
}
impl<K> Refusal<K> {
    pub(crate) fn packets(&self) -> &[EntryPacket] {
        &self.packets
    }
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn packets(reason: Reason, body: &[u8; 28]) -> Result<Vec<EntryPacket>, StoreError> {
    let mut fail = vec![0, 19, 0];
    fail.extend(SHOP.to_le_bytes());
    let notice = format!("土罐商店 · 本次未扣特制金币。{}", reason.text());
    let mut out = vec![
        packet(1, 680, fail),
        packet(0, 488, activity_body(&notice, false)?),
        packet(0, 488, activity_body(&notice, true)?),
    ];
    if reason != Reason::Closed {
        out.push(packet(0, 2134, body.to_vec()));
    }
    Ok(out)
}

impl<K: Clone + Eq> QuoteState<K> {
    /// Unobserved requests retain the old dispatcher behavior without
    /// taking the source auction read boundary at all.
    pub(crate) fn has_quote(&self) -> bool {
        self.quote.is_some()
    }

    /// Valid operator-only close/reopen is not an actual source closed
    /// PublishJarsAsync. Retain old quote through that transition. Unknown/
    /// mixed/rejected profile or actual owner retirement has no observation.
    pub(crate) fn observe_profile(&mut self, profile: Option<&QuoteProfile>) {
        if profile.is_none() {
            self.retire();
        }
    }
    pub(crate) fn retire(&mut self) {
        self.quote = None;
    }

    /// Only actual current owner successful N2134 output. This is a
    /// refusal-only observation, never the native purchase JarView.
    pub(crate) fn observed_panel(&mut self, profile: &QuoteProfile, current: &CurrentDefault<K>) {
        if !profile.active || current.body != [0; 28] {
            self.retire();
            return;
        }
        self.quote = Some(PublishedQuote {
            identity: current.identity.clone(),
            revision: profile.revision(),
        });
    }

    /// Actual same current-ready source C1715 closed branch invokes
    /// PublishJarsAsync, which clears JarsShown even when N2134 is absent.
    pub(crate) fn observed_closed_ready(
        &mut self,
        profile: &QuoteProfile,
        current: &CurrentDefault<K>,
    ) {
        if self
            .quote
            .as_ref()
            .is_some_and(|q| !profile.active || q.identity != current.identity)
        {
            self.retire();
        }
    }

    /// Nonfree paid slot only. The source live closed/stale precedence
    /// occurs before FestivalExchange and WeightedFestival. The current
    /// fresh quote has truly zero coins and no held coin item, so the
    /// source insufficient branch is the sole remaining supported result.
    pub(crate) fn plan(
        &self,
        profile: &QuoteProfile,
        current: &CurrentDefault<K>,
        request: &[u8],
    ) -> Result<Option<Refusal<K>>, StoreError> {
        if !requested(request) || current.body != [0; 28] {
            return Ok(None);
        }
        let Some(prior) = self.quote.as_ref() else {
            return Ok(None);
        };
        if prior.identity != current.identity {
            return Ok(None);
        }
        let reason = if !profile.active {
            Reason::Closed
        } else if prior.revision != profile.revision() {
            Reason::Stale
        } else {
            Reason::Insufficient
        };
        let next = profile.active.then(|| PublishedQuote {
            identity: current.identity.clone(),
            revision: profile.revision(),
        });
        Ok(Some(Refusal {
            prior: prior.clone(),
            profile: profile.clone(),
            next,
            packets: packets(reason, &current.body)?,
        }))
    }

    /// Called only after actual emission and stable current profile/owner
    /// recheck. No source-domain operation, write, retry or grant.
    pub(crate) fn confirm_refusal(
        &mut self,
        response: Refusal<K>,
        profile: &QuoteProfile,
        current: &CurrentDefault<K>,
    ) -> bool {
        if self.quote.as_ref() != Some(&response.prior)
            || &response.profile != profile
            || response.prior.identity != current.identity
            || current.body != [0; 28]
        {
            self.retire();
            return false;
        }
        self.quote = response.next;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn profile(active: bool, revision: u64) -> QuoteProfile {
        let text = json!({"Revision":revision,"MasterEnabled":active,"Events":[
            {"Id":SHOP,"Name":"Jars","Enabled":active},{"Id":2403,"Name":"Dust","Enabled":false}
        ]})
        .to_string();
        let raw = ActivitySnapshot::parse(&text).unwrap();
        let schedule = crate::journey_schedule::JourneySchedule::from_shared_json(&text).unwrap();
        QuoteProfile::checked(
            raw,
            LiveActivityView {
                schedule,
                generation: revision,
                rejected: false,
            },
        )
        .unwrap()
    }

    // Synthetic pure observation algebra only; no actual role, endpoint,
    // document, permission, or real quote is created by this fixture.
    fn synthetic(binding: u8, day: i32) -> CurrentDefault<u8> {
        CurrentDefault {
            identity: Identity { binding, day },
            body: [0; 28],
        }
    }
    fn expected(reason: Reason) -> Vec<EntryPacket> {
        packets(reason, &[0; 28]).unwrap()
    }
    fn same(actual: &[EntryPacket], expected: &[EntryPacket]) -> bool {
        actual.len() == expected.len()
            && actual.iter().zip(expected).all(|(a, b)| {
                (a.class, a.opcode, a.compressed) == (b.class, b.opcode, b.compressed)
                    && a.body == b.body
            })
    }

    #[test]
    fn refusal_wire_never_contains_positive_or_draw() {
        let mut notices = Vec::new();
        for reason in [Reason::Closed, Reason::Stale, Reason::Insufficient] {
            let out = packets(reason, &[0; 28]).unwrap();
            assert_eq!(out.len(), if reason == Reason::Closed { 3 } else { 4 });
            assert_eq!(
                (out[0].class, out[0].opcode, out[0].compressed),
                (1, 680, false)
            );
            assert_eq!(out[0].body, [0, 19, 0, 0x67, 2, 0, 0]);
            for (index, kind) in [(1, 2), (2, 3)] {
                let p = &out[index];
                assert_eq!((p.class, p.opcode, p.compressed), (0, 488, false));
                assert!(p.body.len() > 5 && p.body[0] == kind);
                assert_eq!(
                    u32::from_le_bytes(p.body[1..5].try_into().unwrap()) as usize,
                    p.body.len() - 5
                );
            }
            assert_eq!(out[1].body[1..], out[2].body[1..]);
            notices.push(out[1].body.clone());
            if reason != Reason::Closed {
                assert_eq!(
                    (out[3].class, out[3].opcode, out[3].compressed),
                    (0, 2134, false)
                );
                assert_eq!(out[3].body, [0; 28]);
            }
        }
        assert!(notices[0] != notices[1] && notices[0] != notices[2] && notices[1] != notices[2]);
    }

    #[test]
    fn exact_closed_stale_and_insufficient_refusal_only() {
        let owner = synthetic(1, 1);
        let mut state = QuoteState::default();
        assert!(!state.has_quote());
        let one = profile(true, 1);
        state.observed_panel(&one, &owner);
        assert!(state.has_quote());
        let closed = profile(false, 2);
        state.observe_profile(Some(&closed));
        let result = state.plan(&closed, &owner, &REQUEST).unwrap().unwrap();
        assert!(same(result.packets(), &expected(Reason::Closed)));
        assert!(state.confirm_refusal(result, &closed, &owner));
        assert!(!state.has_quote());
        assert!(state.plan(&closed, &owner, &REQUEST).unwrap().is_none());

        let fresh = profile(true, 3);
        state.observed_panel(&fresh, &owner);
        state.observe_profile(Some(&profile(false, 4)));
        let reopen = profile(true, 5);
        state.observe_profile(Some(&reopen));
        let stale = state.plan(&reopen, &owner, &REQUEST).unwrap().unwrap();
        assert!(same(stale.packets(), &expected(Reason::Stale)));
        assert!(state.confirm_refusal(stale, &reopen, &owner));
        for _ in 0..2 {
            let insufficient = state.plan(&reopen, &owner, &REQUEST).unwrap().unwrap();
            assert!(same(
                insufficient.packets(),
                &expected(Reason::Insufficient)
            ));
            assert!(state.confirm_refusal(insufficient, &reopen, &owner));
        }
        state.observed_closed_ready(&profile(false, 6), &owner);
        assert!(state.plan(&reopen, &owner, &REQUEST).unwrap().is_none());
    }

    #[test]
    fn exact_generation_owner_and_paid_nonfree_request_only() {
        let owner = synthetic(1, 1);
        let mut state = QuoteState::default();
        let p = profile(true, 1);
        state.observed_panel(&p, &owner);
        let mut free = REQUEST;
        free[8] = 0;
        let mut wrong = REQUEST;
        wrong[8] = 2;
        for request in [&free[..], &wrong[..], &REQUEST[..11], &[][..]] {
            assert!(state.plan(&p, &owner, request).unwrap().is_none());
        }
        assert!(
            state
                .plan(&p, &synthetic(2, 1), &REQUEST)
                .unwrap()
                .is_none()
        );
        assert!(
            state
                .plan(&p, &synthetic(1, 2), &REQUEST)
                .unwrap()
                .is_none()
        );
        let prepared = state.plan(&p, &owner, &REQUEST).unwrap().unwrap();
        let changed = profile(true, 2);
        assert!(!state.confirm_refusal(prepared, &changed, &owner));
        assert!(state.plan(&changed, &owner, &REQUEST).unwrap().is_none());
        state.observed_panel(&changed, &owner);
        state.observe_profile(None);
        assert!(state.plan(&changed, &owner, &REQUEST).unwrap().is_none());
    }

    #[test]
    fn exact_profile_restricts_other_activity_and_timed_quotes() {
        for events in [
            vec![json!({"Id":SHOP,"Name":"Jars","Enabled":true})],
            vec![
                json!({"Id":SHOP,"Name":"Jars","Enabled":true}),
                json!({"Id":2403,"Name":"Dust","Enabled":true}),
            ],
            vec![
                json!({"Id":SHOP,"Name":"Jars","Enabled":true}),
                json!({"Id":2403,"Name":"Dust","Enabled":false}),
                json!({"Id":601,"Name":"Pixel","Enabled":true}),
            ],
            vec![
                json!({"Id":SHOP,"Name":"Jars","Enabled":true,"StartUtc":"2026-01-01T00:00:00Z"}),
                json!({"Id":2403,"Name":"Dust","Enabled":false}),
            ],
        ] {
            let text = json!({"Revision":1,"MasterEnabled":true,"Events":events}).to_string();
            let raw = ActivitySnapshot::parse(&text).unwrap();
            let schedule =
                crate::journey_schedule::JourneySchedule::from_shared_json(&text).unwrap();
            assert!(
                QuoteProfile::checked(
                    raw,
                    LiveActivityView {
                        schedule,
                        generation: 1,
                        rejected: false
                    }
                )
                .is_none()
            );
        }
    }
}
