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

/// Source warm-account preset editing. Unowned, ambiguous and duplicate
/// seats are rejected before the caller has any opportunity to persist them.
pub fn preset_edit(
    saved: &AradAccountState,
    opcode: u16,
    body: &[u8],
    catalog: &AradCatalog,
) -> Result<Option<AradAccountState>, StoreError> {
    use crate::arad_state::AradPreset;
    use dof100_domain::native_encoded_name::{
        VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    if body.len() < 8 {
        return Ok(None);
    }
    let index = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    if index > 10 {
        return Ok(None);
    }
    let existing = if index == 0 {
        saved.current.as_ref()
    } else {
        saved.roster.presets.iter().find(|p| p.index == index)
    };
    let mut name = existing.map_or_else(String::new, |p| p.name.clone());
    let mut seats = existing
        .map(|p| p.seats.clone())
        .unwrap_or_else(|| vec![AradSeat::default(); 4]);
    match opcode {
        1798 if body.len() == 73 => {
            seats = body[25..]
                .chunks_exact(12)
                .map(|seat| AradSeat {
                    mercenary: u32::from_le_bytes(seat[..4].try_into().expect("exact seat")),
                    region: u32::from_le_bytes(seat[4..8].try_into().expect("exact seat")),
                    character: u32::from_le_bytes(seat[8..12].try_into().expect("exact seat")),
                    ..AradSeat::default()
                })
                .collect();
        }
        1799 => {
            let length = i32::from_le_bytes(body[4..8].try_into().map_err(|_| invalid())?);
            if index == 0 || !(1..=20).contains(&length) || body.len() != 8 + length as usize {
                return Ok(None);
            }
            let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
                .map_err(|_| invalid())?;
            let Ok(decoded) = codec.decode_nonblank_text(&body[8..], 20) else {
                return Ok(None);
            };
            if codec.encode_text(&decoded).map_err(|_| invalid())? != body[8..] {
                return Ok(None);
            }
            name = decoded;
        }
        _ => return Ok(None),
    }
    if seats.len() != 4
        || index != 0 && (name.encode_utf16().count() > 9 || name.chars().any(char::is_control))
    {
        return Ok(None);
    }
    let mut occupied = BTreeSet::new();
    for seat in &seats {
        if !(active(seat.character) || active(seat.mercenary)) {
            continue;
        }
        if !valid_seat(&saved.roster, seat, catalog) {
            return Ok(None);
        }
        let own = active(seat.character);
        let key = (own, if own { seat.character } else { seat.mercenary });
        if !occupied.insert(key) {
            return Ok(None);
        }
    }
    let mut next = saved.clone();
    let preset = AradPreset {
        index,
        name,
        seats,
        ..AradPreset::default()
    };
    if index == 0 {
        next.current = Some(preset);
    } else if let Some(position) = next.roster.presets.iter().position(|p| p.index == index) {
        next.roster.presets[position] = preset;
    } else {
        if next.roster.presets.len() >= 10 {
            return Ok(None);
        }
        next.roster.presets.push(preset);
    }
    Ok(Some(next))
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

#[cfg(test)]
mod preset_edit_tests {
    use super::*;
    fn seats(index: u32, members: &[u32]) -> [u8; 73] {
        let mut body = [0; 73];
        body[..4].copy_from_slice(&index.to_le_bytes());
        for (i, id) in members.iter().enumerate() {
            let at = 25 + i * 12;
            body[at + 4..at + 8].copy_from_slice(&1u32.to_le_bytes());
            body[at + 8..at + 12].copy_from_slice(&id.to_le_bytes());
        }
        body
    }
    fn rename(index: u32, text: &[u8]) -> Vec<u8> {
        let mut body = index.to_le_bytes().to_vec();
        body.extend((text.len() as i32).to_le_bytes());
        body.extend(text);
        body
    }
    #[test]
    fn normal_preset_owner_and_name_validation() {
        let catalog = AradCatalog::pinned().unwrap();
        let template = &catalog.arad_roster.normal[0];
        let mut state = AradAccountState::default();
        state.roster.heroes.push(AradUnit {
            id: 22,
            job: template.job,
            grow: template.grow,
            grade: 5,
            ..AradUnit::default()
        });
        let named = preset_edit(&state, 1799, &rename(1, b"team"), catalog)
            .unwrap()
            .unwrap();
        assert_eq!(named.roster.presets[0].name, "team");
        let saved = preset_edit(&named, 1798, &seats(1, &[22]), catalog)
            .unwrap()
            .unwrap();
        assert_eq!(saved.roster.presets[0].name, "team");
        assert_eq!(saved.roster.presets[0].seats[0].character, 22);
        assert!(
            preset_edit(&saved, 1798, &seats(1, &[22, 22]), catalog)
                .unwrap()
                .is_none()
        );
        assert!(
            preset_edit(&saved, 1798, &seats(1, &[99]), catalog)
                .unwrap()
                .is_none()
        );
        assert!(
            preset_edit(&saved, 1798, &seats(11, &[]), catalog)
                .unwrap()
                .is_none()
        );
        for (index, name) in [
            (0, b"invalid".as_slice()),
            (1, b" ".as_slice()),
            (1, b"abcdefghij".as_slice()),
        ] {
            assert!(
                preset_edit(&saved, 1799, &rename(index, name), catalog)
                    .unwrap()
                    .is_none()
            );
        }
        let current = preset_edit(&saved, 1798, &seats(0, &[22]), catalog)
            .unwrap()
            .unwrap();
        assert_eq!(current.current.unwrap().seats[0].character, 22);
        assert_eq!(saved.roster.presets.len(), 1);
    }
}
