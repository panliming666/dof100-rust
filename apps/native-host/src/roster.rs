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
        if crate::campaign86::s_profile() {
            // Mode2 lacks the town weapon-skin field. Apply the preview
            // here only, keeping equipment_for_client authoritative.
            let skin = crate::skins::weapon_choice(row, &state)?;
            if skin > 0
                && let Some((_, weapon)) = worn.iter_mut().find(|(slot, _)| *slot == 12)
            {
                *weapon = skin as u32;
                worn.retain(|(slot, _)| *slot != 10);
            } else if let Some((_, avatar)) = worn.iter_mut().find(|(slot, _)| *slot == 10) {
                let donor = crate::clone_visual::visual(row, 10, i64::from(*avatar))?;
                if donor != 0 {
                    *avatar = donor;
                }
            }
        }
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
            // The existing valid-slot guard above confines the cast to
            // original internal slots. The typed display helper covers
            // 11..=25; preserve the old 0..=10 and medal passthrough.
            let actor =
                dof100_domain::native_equipment_slot_display::observe_equipment_display_slot(Some(
                    slot as i32,
                ))
                .map_or(slot as u8, |observed| observed.display_index);
            result.push((actor, item as u32));
        }
    }
    if result.len() > u8::MAX as usize {
        return Err(StoreError::InvalidRecord);
    }
    Ok(result)
}

#[cfg(test)]
mod existing_equipment_display_slot_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_roster_reader_uses_shared_one_way_slots_and_retains_order() {
        // Detached source display vectors only. Repeated templates illustrate
        // row order and do not create equipment, ownership or wear eligibility.
        let item = 400080187u32;
        let mut observed_rows: Vec<_> = (0..=25).rev().map(|slot| json!([slot, item])).collect();
        observed_rows.extend([
            json!([32, 100380017]),
            json!([13, item]),
            json!([26, item]),
            json!([31, item]),
            json!([-1, item]),
            json!([33, item]),
            json!([12, 0]),
        ]);
        let state = json!({"equipment": observed_rows});
        let original = state.clone();
        let mut expected: Vec<_> = [
            24u8, 11, 21, 20, 19, 25, 23, 22, 13, 17, 16, 18, 14, 15, 12, 10, 9, 8, 7, 6, 5, 4, 3,
            2, 1, 0,
        ]
        .into_iter()
        .map(|actor| (actor, item))
        .collect();
        expected.extend([(32, 100380017), (14, item)]);
        assert_eq!(equipment_for_client(&state, 100).unwrap(), expected);
        assert_eq!(state, original);
    }

    #[test]
    fn existing_expiry_and_hidden_medal_filters_run_before_display_mapping() {
        let state = json!({
            "equipment": [[13, 400080187], [13, 400080184], [12, 400180181], [32, 100380017]],
            "equipment_craft": {
                "65549": {"Item": 400080187, "GrowthUntil": 100},
                "65548": {"Item": 400180181, "GrowthUntil": 101}
            }
        });
        let original = state.clone();
        assert_eq!(
            equipment_for_client(&state, 99).unwrap(),
            [
                (14, 400080187),
                (14, 400080184),
                (15, 400180181),
                (32, 100380017)
            ]
        );
        assert_eq!(
            equipment_for_client(&state, 100).unwrap(),
            [(14, 400080184), (15, 400180181), (32, 100380017)]
        );
        assert_eq!(
            equipment_for_client(&state, 101).unwrap(),
            [(14, 400080184), (32, 100380017)]
        );
        assert_eq!(state, original);
        // Fixed pinned hidden flag is already excluded by the old reader.
        let hidden = 260923001;
        let catalog = crate::medal_rune::MedalRuneCatalog::pinned().unwrap();
        assert!(catalog.hidden(hidden));
        let state = json!({"equipment": [[32, hidden]]});
        assert!(equipment_for_client(&state, 100).unwrap().is_empty());
    }
}
