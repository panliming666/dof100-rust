//! Source F119, only a pure observation of an already legally held item and
//! a current ordinary entry. No acquisition, inventory mutation, quest fact,
//! APC effect, packet, authorization, session tracker or production route.
//! The caller must independently prove every owner, item and entry fact.

use crate::{AccountId, CharacterId};
use std::collections::BTreeMap;

pub const ALICE_PERFUME: u32 = 10_162_711;
/// The original shared PotionReadyAt map uses an individual negative key.
pub const ALICE_PERFUME_TIMER_KEY: i64 = -(ALICE_PERFUME as i64);
pub const ALICE_PERFUME_DELAY_MS: i64 = 1_500;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PerfumeRole<A = AccountId, C = CharacterId> {
    pub account: A,
    pub character: C,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedPerfumeHolding<A = AccountId, C = CharacterId> {
    pub role: PerfumeRole<A, C>,
    pub item: u32,
    pub count: i64,
    /// Original AllowedBagPosition result, not merely a numerical slot.
    pub allowed_bag_position: Option<bool>,
    pub locked_in_bag: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PerfumeObservation<A = AccountId, C = CharacterId> {
    pub selected: Option<PerfumeRole<A, C>>,
    pub current_owner: Option<bool>,
    pub dungeon_role: Option<PerfumeRole<A, C>>,
    /// A trusted current ordinary Dungeon observation, not a selection or
    /// an arbitrary activity/encounter claim.
    pub ordinary_dungeon: Option<bool>,
    pub alive: Option<bool>,
    pub settlement_started: Option<bool>,
    pub held: Option<ObservedPerfumeHolding<A, C>>,
    pub monotonic_tick: Option<i64>,
}

/// Pure hypothetical result of the original cooldown comparison. This does
/// not establish that the character may obtain the item or commit a use.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PerfumeWindow {
    pub timer_key: i64,
    pub ready_at: i64,
}

/// Evaluate the existing owner/holding/scene and the individual timer within
/// the caller's already existing shared potion cooldown map. Never modify it.
pub fn observe_alice_perfume<A: Copy + Eq, C: Copy + Eq>(
    observed: PerfumeObservation<A, C>,
    potion_ready_at: &BTreeMap<i64, i64>,
) -> Option<PerfumeWindow> {
    let selected = observed.selected?;
    let held = observed.held?;
    let now = observed.monotonic_tick.filter(|tick| *tick >= 0)?;
    if observed.current_owner != Some(true)
        || observed.dungeon_role != Some(selected)
        || observed.ordinary_dungeon != Some(true)
        || observed.alive != Some(true)
        || observed.settlement_started != Some(false)
        || held.role != selected
        || held.item != ALICE_PERFUME
        || held.count <= 0
        || held.allowed_bag_position != Some(true)
        || held.locked_in_bag != Some(false)
        || potion_ready_at
            .get(&ALICE_PERFUME_TIMER_KEY)
            .is_some_and(|ready| *ready > now)
    {
        return None;
    }
    Some(PerfumeWindow {
        timer_key: ALICE_PERFUME_TIMER_KEY,
        ready_at: now.checked_add(ALICE_PERFUME_DELAY_MS)?,
    })
}
