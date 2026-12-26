//! Read-only town notifications from the original character dungeon records.
use crate::store::{CharacterRecord, StoreError, fatigue_day};
use dof100_domain::FatigueDay;
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn count_body(dungeon: u32, left: u8) -> Vec<u8> {
    let mut body = dungeon.to_le_bytes().to_vec();
    body.extend([left, 255]);
    body
}
/// Original N2071, including its empty view for invalid saved drafts.
pub fn ozma_draft_body(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    const POOL: [u32; 25] = [
        400170163, 400220163, 400270167, 400300504, 400350506, 400150172, 400200172, 400250178,
        400300505, 400350507, 400180178, 400230176, 400280183, 400300506, 400350508, 400190156,
        400240156, 400290162, 400300507, 400350509, 400160185, 400210186, 400260192, 400300508,
        400350510,
    ];
    let mut body = vec![0; 630];
    for i in 0..5 {
        body[i * 126] = 255;
    }
    let state = row.state()?;
    let Some(draft) = state.get("ozma_compound_v1").and_then(Value::as_object) else {
        return Ok(body);
    };
    let Some(result) = draft
        .get("Result")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| POOL.contains(v))
    else {
        return Ok(body);
    };
    let Some(raw) = draft
        .get("Excluded")
        .and_then(Value::as_array)
        .filter(|v| matches!(v.len(), 6 | 12 | 18 | 24))
    else {
        return Ok(body);
    };
    let Some(excluded) = raw
        .iter()
        .map(|v| v.as_u64().and_then(|v| u32::try_from(v).ok()))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(body);
    };
    let unique = excluded
        .iter()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    if unique.len() != excluded.len()
        || excluded.contains(&result)
        || excluded.iter().any(|v| !POOL.contains(v))
    {
        return Ok(body);
    }
    body[0] = 0;
    body[1] = (excluded.len() / 6) as u8;
    body[2..6].copy_from_slice(&result.to_le_bytes());
    for (i, id) in excluded.iter().enumerate() {
        body[6 + i * 4..10 + i * 4].copy_from_slice(&id.to_le_bytes());
    }
    Ok(body)
}
pub fn altar_counts(row: &CharacterRecord, now: i64) -> Result<Vec<Vec<u8>>, StoreError> {
    let state = row.state()?;
    let today = fatigue_day(FatigueDay::from_unix_seconds(now).ordinal());
    let same_day = state.get("altar_entry_day").and_then(Value::as_str) == Some(&today);
    let mut out = Vec::new();
    for (minimum, dungeon, key) in [
        (60, 11006, "infinite_altar_entries"),
        (65, 11007, "ultimate_altar_entries"),
    ] {
        if row.level >= minimum {
            let used = if same_day {
                state
                    .get(key)
                    .and_then(Value::as_i64)
                    .and_then(|v| i32::try_from(v).ok())
                    .unwrap_or(0)
                    .max(0)
            } else {
                0
            };
            out.push(count_body(dungeon, (3 - used).max(0) as u8));
        }
    }
    Ok(out)
}
pub fn land_count(row: &CharacterRecord, now: i64) -> Result<Option<Vec<u8>>, StoreError> {
    if row.level < 25 {
        return Ok(None);
    }
    let state = row.state()?;
    let today = FatigueDay::from_unix_seconds(now).ordinal() + 719_162;
    let left = if let Some(data) = state.get("lost_land_day").and_then(Value::as_object) {
        let date = data
            .get("day")
            .map_or(Some(-1), Value::as_i64)
            .ok_or_else(invalid)?;
        match date.cmp(&today) {
            std::cmp::Ordering::Greater => 0,
            std::cmp::Ordering::Less => 1,
            std::cmp::Ordering::Equal => {
                u8::from(
                    !data
                        .get("used")
                        .map_or(Some(false), Value::as_bool)
                        .ok_or_else(invalid)?,
                ) + u8::from(
                    data.get("ticket")
                        .map_or(Some(false), Value::as_bool)
                        .ok_or_else(invalid)?,
                )
            }
        }
    } else {
        1
    };
    Ok(Some(count_body(4000, left)))
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct TowerSlot {
    item: i32,
    count: i32,
    claimed_slot: i32,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct TowerBox {
    depth: i32,
    fixed: i32,
    items: Vec<TowerSlot>,
}
fn keys(depth: i32) -> i32 {
    match depth {
        7.. => 3,
        5.. => 2,
        3.. => 1,
        _ => 0,
    }
}
impl TowerBox {
    fn pending(&self) -> bool {
        self.fixed > 0
            || keys(self.depth) > self.items.iter().filter(|s| s.claimed_slot > 0).count() as i32
    }
}
#[derive(Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct TowerRecord {
    boxes: BTreeMap<i32, TowerBox>,
    last: i32,
}
impl Default for TowerRecord {
    fn default() -> Self {
        Self {
            boxes: BTreeMap::new(),
            last: -1,
        }
    }
}
pub fn dazzlement_window(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let log: TowerRecord = match state.get("tower_dazzlement").filter(|v| !v.is_null()) {
        Some(value) => serde_json::from_value(value.clone()).map_err(|_| invalid())?,
        None => TowerRecord::default(),
    };
    let day = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .map_err(|_| invalid())?;
    let current_week = (day - 3) / 7;
    let week = log
        .boxes
        .iter()
        .find(|(week, b)| **week < current_week && b.pending())
        .map_or(current_week, |(week, _)| *week);
    let empty = TowerBox::default();
    let selected = log.boxes.get(&week).unwrap_or(&empty);
    let mut body = vec![3];
    body.extend(
        log.boxes
            .get(&current_week)
            .map_or(0, |b| b.depth)
            .to_le_bytes(),
    );
    body.push(u8::from(
        selected.pending() && (week < current_week || selected.depth == 7),
    ));
    body.extend(u32::from(log.last >= day).to_le_bytes());
    body.extend([u8::from(week < current_week), 4]);
    body.extend([u8::from(selected.depth > 0 && selected.fixed == 0), 1]);
    body.extend(10307465u32.to_le_bytes());
    body.extend(selected.fixed.to_le_bytes());
    for index in 1..=3 {
        let chosen = selected.items.iter().find(|s| s.claimed_slot == index);
        body.extend([
            u8::from(chosen.is_some()),
            u8::from(index <= keys(selected.depth)),
        ]);
        body.extend(chosen.map_or(0, |s| s.item).to_le_bytes());
        body.extend(chosen.map_or(0, |s| s.count).to_le_bytes());
    }
    body.extend(
        u16::try_from(selected.items.len())
            .map_err(|_| invalid())?
            .to_le_bytes(),
    );
    for item in &selected.items {
        body.extend(
            if item.claimed_slot > 0 {
                -1i32
            } else {
                item.item
            }
            .to_le_bytes(),
        );
        body.extend(
            if item.claimed_slot > 0 {
                0i32
            } else {
                item.count
            }
            .to_le_bytes(),
        );
    }
    Ok(body)
}
