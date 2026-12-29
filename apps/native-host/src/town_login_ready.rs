//! The c1 first-login readiness hook, separate from dungeon-return refresh.
//! The host supplies the real TownBurst marker; elapsed time is not a gate.
use crate::{
    avatar_inventory,
    craft::growth_expired,
    skill_switch_projection::SwitchLoadout,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

/// Clear before any getter or write, just as CompleteInitialTownAppearance.
/// C7/selection do not independently clear this marker in the pinned Source.
pub fn begin(
    marker: &mut Option<i64>,
    selected: bool,
    phase: &str,
    return_pending: bool,
    opcode: u16,
) -> bool {
    if marker.is_some()
        && matches!(opcode, 143 | 1715)
        && selected
        && phase == "Town"
        && !return_pending
    {
        *marker = None;
        true
    } else {
        false
    }
}

fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket { class: 0, opcode, body, compressed: false }
}

/// Current c1 full selector: all 38 targets clear stale client references.
/// The delta encoder is deliberately not used for this full snapshot.
pub fn full_switch_body(view: &SwitchLoadout, clear_skill: bool) -> Vec<u8> {
    let mut body = (if clear_skill { 0u16 } else { view.skill }).to_le_bytes().to_vec();
    body.push(38);
    for target in 0..38u8 {
        let part = view.parts.iter().find(|part| part.target == target);
        body.extend([u8::from(part.is_some()), target, part.map_or(49, |part| part.list)]);
        body.extend(part.map_or(u16::MAX, |part| part.slot).to_le_bytes());
    }
    body
}

/// GetEquipment's first real internal slot 11, distinct from appearance rows.
fn weapon(row: &CharacterRecord, now: i64) -> Option<(Value, u32)> {
    let state = row.state().ok()?;
    let rows = state.get("equipment")?.as_array()?;
    let mut first = None;
    for raw in rows {
        let Some(cells) = raw.as_array() else { continue };
        let numbers: Vec<_> = cells.iter().filter_map(Value::as_i64).collect();
        if numbers.len() != 2 { continue; }
        let (slot, item) = (numbers[0], numbers[1]);
        if (!(0..=25).contains(&slot) && slot != 32) || item <= 0 { continue; }
        if growth_expired(&state, 65536 + slot as i32, item, now) { continue; }
        if slot == 11 && first.is_none() { first = Some(item as u32); }
    }
    first.filter(|item| *item != 0).map(|item| (state, item))
}

/// Build immediately before each write. Actor(false)=summary and Actor(true)
/// =details; these callbacks run only after the avatar bag was published.
/// ActiveSwitch is read once, after the optional weapon write, matching Source.
pub fn publish<A, S, P>(
    row: &CharacterRecord,
    now: i64,
    mut actor: A,
    mut active_switch: S,
    mut send: P,
) -> Result<(), StoreError>
where
    A: FnMut(bool) -> Result<Vec<u8>, StoreError>,
    S: FnMut() -> Result<SwitchLoadout, StoreError>,
    P: FnMut(EntryPacket) -> Result<(), StoreError>,
{
    if row.state().ok().is_some_and(|state| !avatar_inventory::read_worn(&state).is_empty()) {
        send(packet(13, avatar_inventory::bag_body(row, now)?))?;
        send(packet(2, actor(false)?))?;
        send(packet(2, actor(true)?))?;
    }
    if let Some((state, item)) = weapon(row, now) {
        send(packet(14, crate::worn_inventory::worn_update(&state, 12, 11, item)?))?;
    }
    if row.state_json.contains("\"skill_switch_cn\"") {
        let view = active_switch()?;
        if view.skill != 0 { send(packet(1361, full_switch_body(&view, true)))?; }
        send(packet(1361, full_switch_body(&view, false)))?;
    }
    Ok(())
}
