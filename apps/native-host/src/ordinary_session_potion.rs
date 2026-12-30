//! Exact ordinary held 2600021 only, fixed #496 original source.
//! Uses one session-monotonic key13, never a durable timer, item source,
//! attribute effect or title reward.
use crate::{
    ordinary_kept_potion::{canonical_position_metadata, unchanged_commit_projection},
    personal_cargo_sort::{exact_triple, slot_evidence, unmapped},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::native_regular_potion_metadata::{
    PotionSourceDeclaration, potion_source_declaration,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const ITEM: u32 = 2600021;
const TITLE: u32 = 6579;
const DELAY: i64 = 600_000;
const KEY: i64 = 13;
const MAX_COUNT: i64 = 500;

#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    // The actual #496 compact ordinary main-bag request.
    if body.len() != 10 || u32::from_le_bytes(body[6..10].try_into().ok()?) != ITEM {
        return None;
    }
    Some(Request {
        slot: u16::from_le_bytes(body[..2].try_into().ok()?),
        instance: u32::from_le_bytes(body[2..6].try_into().ok()?),
    })
}
fn rule() -> bool {
    matches!(potion_source_declaration(ITEM), Some(PotionSourceDeclaration::Regular(row))
      if row.minimum_level == 1 && row.delay_ms == DELAY as u32 && row.timer_key == KEY as i32
      && !row.keep && row.title == TITLE && row.second_title == 0)
}
/// The #496 source fixture contains no durable potion timer, either
/// before or after both genuine uses. Do not open unproven mixed archives.
fn no_durable_timer(state: &Value) -> bool {
    state.get("potion_cooldowns").is_none_or(Value::is_null)
}
/// The original unsigned request does not supply clock or timer state.
/// Trusted session monotonic clock only, no wall time, no wrap or reset.
fn next_deadline(tick: i64, ready: &BTreeMap<i64, i64>) -> Option<i64> {
    if tick < 0 || ready.get(&KEY).is_some_and(|until| *until > tick) {
        return None;
    }
    tick.checked_add(DELAY)
}
fn other_state(mut state: Value) -> Value {
    if let Some(root) = state.as_object_mut() {
        for key in ["inventory", "title_actions"] {
            root.remove(key);
        }
    }
    state
}
fn unrelated_rows(state: &Value, slot: i32) -> Option<Vec<Value>> {
    let mut rows = state["inventory"]
        .as_array()?
        .iter()
        .filter(|v| v.get(0).and_then(Value::as_i64) != Some(i64::from(slot)))
        .cloned()
        .collect::<Vec<_>>();
    rows.sort_by_key(|v| v.get(0).and_then(Value::as_i64));
    Some(rows)
}
fn plan(
    row: &CharacterRecord,
    request: Request,
    now_ms: u64,
) -> Result<Option<(CharacterRecord, i64)>, StoreError> {
    let Some(now) = i64::try_from(now_ms).ok().filter(|n| *n > 0) else {
        return Ok(None);
    };
    if !rule() || row.level < 1 {
        return Ok(None);
    }
    let seconds = now / 1000;
    let before = row.state()?;
    if !no_durable_timer(&before) || !canonical_position_metadata(&before) {
        return Ok(None);
    }
    // Source fixture proved the unaccepted title branch; no unverified N561
    // publication or title hand-in path is admitted by this isolated use.
    if crate::quests::accepted_ids(&before)?.contains(&TITLE) {
        return Ok(None);
    }
    let slot = i32::from(request.slot);
    if !((3..=8).contains(&slot)
        || (65..=96 + crate::tutorial_flags::expansion(&before)).contains(&slot))
        || crate::tutorial_flags::locked(&before, slot)
        || crate::period_inventory::classify(i64::from(ITEM)) != 0
        || unmapped(&before, false)
        || slot_evidence(&before, slot)
    {
        return Ok(None);
    }
    // Read existing canonical source-effective inventory, reject malformed/
    // ambiguous siblings (source cannot debit a hidden or unreadable stack).
    let mut bag = crate::tutorial_flags::inventory(&before, seconds);
    let mut seen = BTreeSet::new();
    if bag.iter().any(|r| !seen.insert(r.0))
        || bag.iter().any(|r| !exact_triple(&before, false, *r))
        || before["inventory"]
            .as_array()
            .is_none_or(|rows| rows.len() != bag.len())
    {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|r| r.0 == slot && r.1 == i64::from(ITEM))
    else {
        return Ok(None);
    };
    if !(1..=i64::from(i32::MAX)).contains(&bag[at].2) {
        return Ok(None);
    }
    let mut state = before.clone();
    let remaining = bag[at].2 - 1;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, seconds) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining;
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, seconds)?;
    if other_state(before.clone()) != other_state(next.clone())
        || before["potion_cooldowns"] != next["potion_cooldowns"]
        || before["title_actions"] != next["title_actions"]
        || unrelated_rows(&before, slot) != unrelated_rows(&next, slot)
    {
        return Ok(None);
    }
    let mut visible = crate::tutorial_flags::inventory(&next, seconds);
    visible.sort_unstable();
    bag.sort_unstable();
    if visible != bag {
        return Ok(None);
    }
    // Original TitleBook.Advance requires minimum Lv10, incomplete title,
    // and clamps to 500. No quest completion or reward item is granted.
    if row.level >= 10 && !crate::quests::ids(&before, "completed_quests")?.contains(&TITLE) {
        let mut actions = match before.get("title_actions") {
            None | Some(Value::Null) => json!({}),
            Some(value) if value.is_object() => value.clone(),
            _ => return Ok(None),
        };
        let title = TITLE.to_string();
        let prior = match actions.get(&title) {
            None | Some(Value::Null) => 0,
            Some(v) => match v.as_i64().and_then(|n| i32::try_from(n).ok()) {
                Some(n) => i64::from(n.max(0)),
                None => return Ok(None),
            },
        };
        if prior < MAX_COUNT {
            actions[title] = json!(prior + 1);
            next["title_actions"] = actions;
        }
    }
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    Ok(Some((candidate, remaining)))
}

pub(crate) struct Context {
    pub current: bool,
    pub legal: bool,
    pub now_ms: u64,
    pub tick: i64,
    pub fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn denied(request: Request) -> Outcome {
    let mut fail = vec![0, 20, 0, 0];
    fail.extend(request.instance.to_le_bytes());
    fail.extend(ITEM.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 44, fail)],
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    context: Context,
    ready: &mut BTreeMap<i64, i64>,
) -> Result<Outcome, StoreError> {
    let Some(row) = selected.filter(|_| context.current && context.legal) else {
        return Ok(denied(request));
    };
    let Some(deadline) = next_deadline(context.tick, ready) else {
        return Ok(denied(request));
    };
    let seconds = match i64::try_from(context.now_ms) {
        Ok(v) if v > 0 => v / 1000,
        _ => return Ok(denied(request)),
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
    else {
        return Ok(denied(request));
    };
    if crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id) {
        return Ok(denied(request));
    }
    let runtime = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != context.fixed_revision
    {
        return Ok(denied(request));
    }
    let (planned, remaining) = match plan(&runtime, request, context.now_ms) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(denied(request)),
        Err(e) => return Err(e),
    };
    let Some(next) = unchanged_commit_projection(&snapshot, physical, &planned, seconds)? else {
        return Ok(denied(request));
    };
    let item = if remaining == 0 { u32::MAX } else { ITEM };
    let update = crate::ordinary3_pickup::item_update(
        &next.state()?,
        i32::from(request.slot),
        i64::from(item),
        remaining,
        crate::repair_catalog::max_durability(item)?,
    )?;
    let mut ack = vec![1];
    ack.extend(request.slot.to_le_bytes());
    ack.push(0);
    ack.extend(request.instance.to_le_bytes());
    ack.extend(ITEM.to_le_bytes());
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(denied(request));
        }
        Err(e) => return Err(e),
    };
    // Source writes the session timer only after the actual debit/title save;
    // failed saves, stale owner/role and malformed bags never start it.
    ready.insert(KEY, deadline);
    Ok(Outcome {
        prepared: Some(saved),
        packets: vec![packet(1, 44, ack), packet(0, 14, update)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_session_key_only_and_deadline_boundaries() {
        assert!(rule());
        let mut ready = BTreeMap::from([(2, 900_000), (10, 900_000)]);
        assert_eq!(next_deadline(1000, &ready), Some(601_000));
        ready.insert(KEY, 601_000);
        assert_eq!(next_deadline(600_999, &ready), None);
        assert_eq!(next_deadline(601_000, &ready), Some(1_201_000));
        assert_eq!(next_deadline(-1, &ready), None);
        assert_eq!(next_deadline(i64::MAX, &ready), None);
        assert_eq!(ready[&2], 900_000);
        assert_eq!(ready[&10], 900_000);
        assert_eq!(ready[&KEY], 601_000);
        // No global/role timer or unsupported kept archive is admitted.
        assert!(no_durable_timer(&json!({})));
        assert!(!no_durable_timer(&json!({"potion_cooldowns":{"354":1}})));
        assert!(!no_durable_timer(&json!({"potion_cooldowns":{"13":1}})));
    }
}
