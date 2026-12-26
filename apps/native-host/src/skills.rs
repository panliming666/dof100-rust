//! Native N19 with stored skill order, fixed ranks, actual SP/TP and commands.
use crate::store::{CharacterRecord, StoreError};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::{
    native_fixed_skill_display::first_awakening_skill,
    native_level_progression::natural_points_for_level,
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};

static PINNED: OnceLock<Result<NativeTpCatalog, StoreError>> = OnceLock::new();
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeTpCatalog {
    schema: u32,
    source: String,
    branch: String,
    commit: String,
    rows: BTreeMap<u8, BTreeMap<u32, Vec<i32>>>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
impl NativeTpCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        PINNED
            .get_or_init(|| {
                Self::from_source_json(include_bytes!("../resources/native-entry/tp-costs.json"))
            })
            .as_ref()
            .map_err(|e| *e)
    }
    pub fn from_source_json(bytes: &[u8]) -> Result<Self, StoreError> {
        if bytes.len() > 1_048_576 {
            return Err(invalid());
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        if value.schema != 1
            || value.source != "panliming666/dof100"
            || value.branch != "dev"
            || value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || value.rows.len() != 16
            || value.rows.keys().any(|&job| job > 15)
            || value
                .rows
                .values()
                .flat_map(|v| v.values())
                .any(|v| v.is_empty() || v.iter().any(|&cost| cost < 0))
        {
            return Err(invalid());
        }
        Ok(value)
    }
}
fn varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 128 {
        out.push((value as u8 & 127) | 128);
        value >>= 7;
    }
    out.push(value as u8);
}
fn message(out: &mut Vec<u8>, tag: u8, body: &[u8]) -> Result<(), StoreError> {
    out.push(tag);
    varint(out, u32::try_from(body.len()).map_err(|_| invalid())?);
    out.extend(body);
    Ok(())
}
fn bonus(state: &Value, name: &str) -> i32 {
    state
        .get(name)
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
}
pub fn skill19_body(
    row: &CharacterRecord,
    catalog: &NativeTpCatalog,
    contract_active: bool,
) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let raw = state
        .get("skills")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    if raw.len() > 65535 {
        return Err(invalid());
    }
    let mut learned: Vec<(u32, u32, u32)> = Vec::new(); // ID, rank, slot; original insertion order.
    let mut positions = BTreeMap::new();
    for raw in raw {
        let Some(cells) = raw.as_array().filter(|v| v.len() == 3) else {
            continue;
        };
        let cells = cells
            .iter()
            .map(|v| v.as_i64().and_then(|n| i32::try_from(n).ok()))
            .collect::<Option<Vec<_>>>();
        let Some(cells) = cells.filter(|v| v[0] > 0 && v[1] >= 0 && v[2] >= 0) else {
            continue;
        };
        let (id, rank, slot) = (cells[0] as u32, cells[1] as u32, cells[2] as u32);
        if let Some(&index) = positions.get(&id) {
            learned[index] = (id, rank, slot);
        } else {
            positions.insert(id, learned.len());
            learned.push((id, rank, slot));
        }
    }
    // Original StartingSkills fallback needs its complete level-dependent grant
    // producer. Never substitute an empty panel for an old missing skill list.
    if learned.is_empty() {
        return Err(invalid());
    }
    let level = row.level.clamp(1, 100);
    let natural = natural_points_for_level(level).map_err(|_| invalid())?;
    let panel = (i64::from(natural.sp) + i64::from(bonus(&state, "gm_sp"))).clamp(0, 65535);
    let spent = state
        .get("sp_spent")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    let sp = panel.saturating_sub(spent).max(0) as u32;
    let mut tp = if row.level < 50 {
        0
    } else {
        i32::from(natural.tp)
            .checked_add(bonus(&state, "gm_tp"))
            .ok_or_else(invalid)?
    };
    if row.level >= 50
        && state
            .get("completed_quests")
            .and_then(Value::as_array)
            .is_some_and(|v| v.iter().any(|id| id.as_u64() == Some(2674)))
        && state.get("solo_duel_tp").and_then(Value::as_i64) == Some(2)
    {
        tp = tp.checked_add(2).ok_or_else(invalid)?;
    }
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(invalid)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    let costs = catalog.rows.get(&row.job).ok_or_else(invalid)?;
    if row.level >= 50 && grow & 15 <= 5 {
        for &(id, rank, _) in &learned {
            if let Some(costs) = costs.get(&id) {
                // Pay the original per-rank tail without a loop proportional
                // to an imported rank beyond the finite cost vector.
                let prefix = (rank as usize).min(costs.len());
                let sum = costs[..prefix].iter().map(|&n| i64::from(n)).sum::<i64>()
                    + i64::from(rank.saturating_sub(prefix as u32))
                        * i64::from(*costs.last().ok_or_else(invalid)?);
                tp = i32::try_from((i64::from(tp) - sum).max(0)).map_err(|_| invalid())?;
                if tp == 0 {
                    break;
                }
            }
        }
    }
    let awakening = first_awakening_skill(row.job, grow)
        .unwrap_or(None)
        .map(u32::from);
    for (id, rank, _) in &mut learned {
        if *rank == 0 {
            continue;
        }
        if *id == 174 {
            *rank = u32::from(level);
        } else if Some(*id) == awakening && level >= 50 {
            *rank = 1 + (u32::from(level) + if contract_active { 5 } else { 0 } - 50) / 5;
        }
    }
    learned.sort_by_key(|&(_, _, slot)| slot);
    let commands = state
        .get("skill_commands")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value::<BTreeMap<u32, String>>(v.clone()).map_err(|_| invalid()))
        .transpose()?
        .unwrap_or_default();
    let mut style = vec![8];
    varint(&mut style, sp);
    style.push(16);
    varint(&mut style, tp.max(0) as u32);
    for (id, rank, slot) in learned {
        let mut skill = vec![8];
        varint(&mut skill, slot);
        skill.push(16);
        varint(&mut skill, id);
        skill.push(24);
        varint(&mut skill, rank);
        if let Some(sequence) = commands.get(&id) {
            for key in STANDARD.decode(sequence).map_err(|_| invalid())? {
                skill.push(32);
                varint(&mut skill, u32::from(key));
            }
        }
        message(&mut style, 26, &skill)?;
    }
    let mut panel = vec![8, 19];
    message(&mut panel, 18, &style)?;
    message(&mut panel, 18, &style)?;
    if panel.len() > 1_048_556 {
        return Err(invalid());
    }
    let mut result = (panel.len() as u32).to_le_bytes().to_vec();
    result.extend(panel);
    Ok(result)
}
