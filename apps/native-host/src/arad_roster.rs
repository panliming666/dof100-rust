//! Preserve earned unit progress while synchronizing actual owned characters.
use crate::{
    arad_catalog::AradCatalog,
    arad_state::{AradAccountState, AradRosterState, AradSeat, AradUnit},
    store::{CharacterRecord, StoreError},
};
use serde_json::Value;
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn active(id: u32) -> bool {
    !matches!(id, 0 | u32::MAX)
}
fn valid_seat(roster: &AradRosterState, seat: &AradSeat, catalog: &AradCatalog) -> bool {
    let own = active(seat.character);
    let merc = active(seat.mercenary);
    if own == merc {
        return false;
    }
    let (pool, id) = if own {
        (&roster.heroes, seat.character)
    } else {
        (&roster.mercenaries, seat.mercenary)
    };
    pool.iter()
        .find(|u| u.id as u32 == id)
        .is_some_and(|u| (u.grade == 5) == own && catalog.template(u).is_some())
}
fn character_power(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    now: i64,
) -> Result<i32, StoreError> {
    let state = row.state()?;
    let mut seen = BTreeSet::new();
    let mut power = 0i32;
    if let Some(rows) = state.get("equipment").and_then(Value::as_array) {
        for raw in rows {
            let Some(cells) = raw.as_array() else {
                continue;
            };
            let numbers = cells.iter().filter_map(Value::as_i64).collect::<Vec<_>>();
            if numbers.len() != 2 {
                continue;
            }
            let (slot, item) = (numbers[0], numbers[1]);
            if !(11..=23).contains(&slot) || item <= 0 {
                continue;
            }
            let expired = state
                .get("equipment_craft")
                .and_then(|v| v.get((65536 + slot).to_string()))
                .is_some_and(|craft| {
                    craft.get("Item").and_then(Value::as_i64) == Some(item)
                        && craft
                            .get("GrowthUntil")
                            .and_then(Value::as_i64)
                            .is_some_and(|end| end > 0 && end <= now)
                });
            if !expired && seen.insert(slot) {
                power = power
                    .checked_add(catalog.item_power(item as u32))
                    .ok_or_else(invalid)?;
            }
        }
    }
    let mut avatar_slots = BTreeSet::new();
    if let Some(rows) = state.get("worn_avatars").and_then(Value::as_array) {
        for raw in rows {
            let Some(cells) = raw.as_array().filter(|r| r.len() >= 5) else {
                continue;
            };
            let slot = cells[0].as_i64().unwrap_or(-1);
            let item = cells[1].as_i64().unwrap_or(0);
            let period = cells[2].as_i64().unwrap_or(0);
            let purchased = cells[3].as_i64().unwrap_or(0);
            if slot < 0 || item <= 0 || !(1..=3).contains(&period) {
                continue;
            }
            let expired = period != 3
                && purchased
                    .checked_add(if period == 1 { 7 * 86400 } else { 30 * 86400 })
                    .ok_or_else(invalid)?
                    <= now;
            if !expired && avatar_slots.insert(slot) {
                power = power
                    .checked_add(catalog.arad_roster.avatar_power)
                    .ok_or_else(invalid)?;
            }
        }
    }
    if state
        .get("jade_inventory")
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter().any(|item| {
                item.get("Slot").and_then(Value::as_i64) == Some(200)
                    && item
                        .get("ItemId")
                        .and_then(Value::as_i64)
                        .is_some_and(|id| id > 0)
            })
        })
    {
        power = power
            .checked_add(catalog.arad_roster.jade_power)
            .ok_or_else(invalid)?;
    }
    Ok(power)
}
pub fn synchronize_owned(
    saved: &AradAccountState,
    rows: &[CharacterRecord],
    catalog: &AradCatalog,
    now: i64,
) -> Result<AradAccountState, StoreError> {
    if now < 0 || rows.windows(2).any(|p| p[0].account_id != p[1].account_id) {
        return Err(invalid());
    }
    let mut state = saved.clone();
    let mut sorted = rows.iter().collect::<Vec<_>>();
    sorted.sort_by_key(|r| (r.slot, r.id));
    let mut seen = BTreeSet::new();
    let mut heroes = Vec::new();
    for row in sorted {
        if row.id == 0 || !seen.insert(row.id) {
            continue;
        }
        let raw = row.state()?;
        let grow = if matches!(row.job, 9 | 10) {
            1
        } else {
            raw.get("grow_type")
                .map_or(Some(0), Value::as_i64)
                .ok_or_else(invalid)? as i32
                & 15
        };
        if !catalog
            .arad_roster
            .normal
            .iter()
            .any(|a| a.job == i32::from(row.job) && a.grow == grow)
        {
            continue;
        }
        let mut unit = saved
            .roster
            .heroes
            .iter()
            .find(|u| u.id == i32::from(row.id))
            .cloned()
            .unwrap_or_else(|| AradUnit {
                id: i32::from(row.id),
                ..AradUnit::default()
            });
        unit.job = i32::from(row.job);
        unit.grow = grow;
        unit.grade = 5;
        unit.base_power = character_power(row, catalog, now)?;
        heroes.push(unit);
    }
    state.roster.heroes = heroes;
    // Use the newly synchronized roster for validation; preserve every valid
    // name, region, position, duplicate assignment and earned unit receipt.
    let valid_roster = state.roster.clone();
    for preset in &mut state.roster.presets {
        for seat in &mut preset.seats {
            if (active(seat.character) || active(seat.mercenary))
                && !valid_seat(&valid_roster, seat, catalog)
            {
                *seat = AradSeat::default();
            }
        }
    }
    if let Some(current) = &mut state.current {
        for seat in &mut current.seats {
            if !valid_seat(&valid_roster, seat, catalog) {
                *seat = AradSeat::default();
            }
        }
    }
    Ok(state)
}
