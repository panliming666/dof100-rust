use crate::store::{CharacterRecord, StoreError};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::Value;

/// Current C# dev N2, including favorite position and rename entitlement flags.
/// Input is the complete authenticated account roster already ordered by SQL slot.
pub fn roster_body(rows: &[CharacterRecord], slots: u16, now: i64) -> Result<Vec<u8>, StoreError> {
    roster_for_channel(rows, slots, now, false)
}

pub(crate) fn roster_for_channel(
    rows: &[CharacterRecord],
    slots: u16,
    now: i64,
    anton: bool,
) -> Result<Vec<u8>, StoreError> {
    if rows.len() > 50
        || slots > 50
        || rows
            .windows(2)
            .any(|p| p[0].slot >= p[1].slot || p[0].account_id != p[1].account_id)
    {
        return Err(StoreError::InvalidRecord);
    }
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)?;
    let count = rows.len() as u16;
    let capacity = slots.max(count);
    let mut body = vec![2, count as u8, 5];
    body.extend(capacity.to_le_bytes());
    body.extend(capacity.to_le_bytes());
    body.extend(count.to_le_bytes());
    body.extend(0u32.to_le_bytes());
    body.extend(count.to_le_bytes());
    for (index, row) in rows.iter().enumerate() {
        // Source PutStr32Gbk serializes stored names without the C5/new-name
        // byte limit. Creation and rename keep their own verified admission.
        let name = codec
            .encode_text(&row.name)
            .map_err(|_| StoreError::InvalidRecord)?;
        let state = row.state()?;
        let mut grow = state
            .get("grow_type")
            .map_or(Some(0), Value::as_u64)
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        if matches!(row.job, 9 | 10) && grow & 15 == 1 {
            grow &= 0xf0;
        }
        let rename = state
            .get("character_rename")
            .and_then(|v| v.get("Source"))
            .map_or(Some(0), Value::as_u64)
            .ok_or(StoreError::InvalidRecord)?;
        let mut worn = equipment_for_client(&state, now)?;
        worn.sort_by_key(|&(slot, _)| slot);
        body.extend((index as u16).to_le_bytes());
        body.extend((name.len() as u32).to_le_bytes());
        body.extend(name);
        body.extend([
            u8::from(rename != 0),
            u8::from(rename == 2682290),
            row.job,
            grow,
            row.level,
            0,
            0,
            worn.len() as u8,
        ]);
        for (slot, item) in worn {
            body.push(slot);
            body.extend(item.to_le_bytes());
            body.extend([0; 20]);
        }
        let mut tail = [0; 68];
        tail[36] = 4;
        tail[63] = 1;
        tail[65] = row.favorite_slot;
        // CN100 checks this prerequisite before it sends C4 on channel 23.
        // Only advertise the staged quest to its eligible role, never to siblings.
        if anton
            && matches!(row.level, 86 | 90)
            && state
                .get("completed_quests")
                .and_then(Value::as_array)
                .is_some_and(|q| q.iter().any(|id| id.as_u64() == Some(12829)))
        {
            tail[46] = 1;
        }
        body.extend(tail);
    }
    body.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    Ok(body)
}

pub(crate) fn equipment_for_client(state: &Value, now: i64) -> Result<Vec<(u8, u32)>, StoreError> {
    let mut result = Vec::new();
    if let Some(rows) = state.get("equipment").and_then(Value::as_array) {
        for row in rows {
            let Some(cells) = row.as_array() else {
                continue;
            };
            let numbers: Vec<_> = cells.iter().filter_map(Value::as_i64).collect();
            if numbers.len() != 2 {
                continue;
            }
            let (slot, item) = (numbers[0], numbers[1]);
            if !(0..=25).contains(&slot) && slot != 32 || item <= 0 {
                continue;
            }
            let expired = state
                .get("equipment_craft")
                .and_then(|v| v.get((65536 + slot).to_string()))
                .is_some_and(|v| {
                    v.get("Item").and_then(Value::as_i64) == Some(item)
                        && v.get("GrowthUntil")
                            .and_then(Value::as_i64)
                            .is_some_and(|end| end > 0 && end <= now)
                });
            if expired {
                continue;
            }
            if slot == 32 && crate::medal_rune::MedalRuneCatalog::pinned()?.hidden(item) {
                continue;
            }
            let actor = match slot {
                11 => 12,
                12 => 15,
                13 => 14,
                14 => 18,
                15 => 16,
                16 => 17,
                17 => 13,
                18 => 22,
                19 => 23,
                20 => 25,
                21 => 19,
                22 => 20,
                23 => 21,
                24 => 11,
                25 => 24,
                _ => slot,
            };
            result.push((actor as u8, item as u32));
        }
    }
    if result.len() > u8::MAX as usize {
        return Err(StoreError::InvalidRecord);
    }
    Ok(result)
}
