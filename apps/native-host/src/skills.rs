//! Native N19 with stored skill order, fixed ranks, actual SP/TP and commands.
use crate::store::{CharacterRecord, StoreError};
use dof100_domain::{
    native_awakening_source_metadata::raw_awakening_profile,
    native_fixed_skill_display::first_awakening_skill,
    native_initial_skill_source_metadata::raw_initial_skill_source_group,
    native_level_progression::natural_points_for_level,
    native_skill_source_metadata::original_skill_source_metadata,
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
    pub(crate) fn knows(&self, job: u8, id: u32) -> bool {
        self.rows
            .get(&job)
            .is_some_and(|skills| skills.contains_key(&id))
    }

    pub(crate) fn costs(&self, job: u8, id: u32) -> Option<&[i32]> {
        self.rows.get(&job)?.get(&id).map(Vec::as_slice)
    }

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
pub(crate) fn normalized_grow(row: &CharacterRecord) -> Result<u8, StoreError> {
    let state = row.state()?;
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(invalid)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    Ok(grow)
}

/// Original SkillBranches.Initial fallback from the same source grants,
/// including branch cancellation and level/awakening floors. Retain original
/// insertion order so duplicate-slot display and shortcut moves match source.
pub(crate) fn starting_skills(row: &CharacterRecord) -> Result<Vec<(u32, u32, u32)>, StoreError> {
    let mut learned = if row.job == 0 {
        vec![
            (5, 1, 0),
            (46, 1, 1),
            (169, 1, 2),
            (190, 1, 6),
            (174, 1, 102),
            (179, 7, 103),
            (511, 1, 104),
        ]
    } else {
        Vec::new()
    };
    grant_starting_skills(row, &mut learned)?;
    Ok(learned)
}

/// Source SkillBranches.Grant applied to an existing detached skill ledger.
pub(crate) fn grant_starting_skills(
    row: &CharacterRecord,
    learned: &mut Vec<(u32, u32, u32)>,
) -> Result<(), StoreError> {
    let grow = normalized_grow(row)?;
    let branch = grow & 15;
    let stage = grow >> 4;
    let extra = if branch != 0 {
        raw_initial_skill_source_group(row.job, branch).map_or(&[][..], |g| g.triples)
    } else {
        &[]
    };
    let common = raw_initial_skill_source_group(row.job, 0).map_or(&[][..], |g| g.triples);
    let basic = common
        .iter()
        .filter(|r| {
            r[1] != 0
                && !extra
                    .iter()
                    .any(|e| e[0] == r[0] && e[1] == 0 && e[2] <= u16::from(row.level))
        })
        .chain(extra.iter().filter(|r| r[1] > 0));
    let awakening = (1..=stage.min(3))
        .filter_map(|stage| raw_awakening_profile(row.job, branch, stage).ok())
        .flat_map(|p| p.skills.iter());
    for &[id, rank, required] in basic.chain(awakening) {
        let rank = u32::from(rank);
        if required > u16::from(row.level) || branch > 5 {
            continue;
        }
        let Ok(def) = original_skill_source_metadata(row.job, id) else {
            continue;
        };
        let id = u32::from(id);
        if let Some(old) = learned.iter_mut().find(|r| r.0 == id) {
            old.1 = old.1.max(rank);
            continue;
        }
        let used = |slot| learned.iter().any(|r| r.2 == slot);
        let slot = (0..14)
            .find(|&slot| def.active && !used(slot))
            .or_else(|| (102..=254).find(|&slot| !used(slot)))
            .ok_or_else(invalid)?;
        learned.push((id, rank, slot));
    }
    Ok(())
}

pub(crate) fn learned_skills(row: &CharacterRecord) -> Result<Vec<(u32, u32, u32)>, StoreError> {
    let state = row.state()?;
    let raw = state.get("skills").and_then(Value::as_array);
    let mut learned: Vec<(u32, u32, u32)> = Vec::new(); // ID, rank, slot; original insertion order.
    let mut positions = BTreeMap::new();
    for raw in raw.into_iter().flatten() {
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
    if learned.is_empty() {
        return starting_skills(row);
    }
    Ok(learned)
}
pub fn skill19_body(
    row: &CharacterRecord,
    catalog: &NativeTpCatalog,
    contract_active: bool,
) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let mut learned = learned_skills(row)?;
    let level = row.level.clamp(1, 100);
    let natural = natural_points_for_level(level).map_err(|_| invalid())?;
    use dof100_domain::native_skill_point_display::{ObservedSpFacts, project_sp_display};
    let spent = state.get("sp_spent").and_then(Value::as_i64).unwrap_or(0);
    let sp = u32::from(
        project_sp_display(ObservedSpFacts {
            level,
            raw_bonus: Some(bonus(&state, "gm_sp")),
            raw_spent: Some(spent),
        })
        .map_err(|_| invalid())?
        .available_sp,
    );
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
    let grow = normalized_grow(row)?;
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
    for (id, rank, slot) in &mut learned {
        if *rank == 0 {
            continue;
        }
        if *id != 174 && Some(*id) != awakening {
            continue;
        }
        use dof100_domain::native_fixed_skill_display::{
            ObservedLearnedSkillRow, display_observed_skill,
        };
        let observed = u16::try_from(*id)
            .ok()
            .zip(u8::try_from(*rank).ok())
            .zip(u8::try_from(*slot).ok())
            .and_then(|((skill, learned_rank), slot)| {
                display_observed_skill(
                    row.job,
                    grow,
                    level,
                    Some(contract_active),
                    ObservedLearnedSkillRow {
                        skill,
                        learned_rank,
                        slot,
                    },
                )
                .ok()
            });
        if let Some(display) = observed {
            *rank = u32::from(display.display_rank);
            continue;
        }
        // The typed helper is narrower than the existing legacy display
        // domain. Keep prior rendering for wide rows or unrecognized grow.
        if *id == 174 {
            *rank = u32::from(level);
        } else if Some(*id) == awakening && level >= 50 {
            *rank = 1 + (u32::from(level) + if contract_active { 5 } else { 0 } - 50) / 5;
        }
    }
    learned.sort_by_key(|&(_, _, slot)| slot);
    let commands = crate::skill_edit::display_commands(row)?;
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
            for &key in sequence {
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

#[cfg(test)]
mod ordinary_skill_sp_display_tests {
    use super::*;
    use serde_json::json;

    // Read only the existing produced numeric display field.
    fn next_varint(bytes: &[u8], at: &mut usize) -> u32 {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            let byte = bytes[*at];
            *at += 1;
            value |= u32::from(byte & 127) << shift;
            if byte & 128 == 0 {
                return value;
            }
        }
        panic!("invalid display integer")
    }

    #[test]
    fn existing_ordinary_skill_reader_preserves_source_sp_and_legacy_input_fallback() {
        let catalog = NativeTpCatalog::pinned().unwrap();
        // Detached display fixtures only; no skill training, point change,
        // current actor, or authoritative role state is established.
        for (level, raw_bonus, raw_spent, bonus, spent) in [
            (1u8, json!(0), json!(0), 0i32, 0i64),
            (20, json!(30), json!(10), 30, 10),
            (20, json!(i32::MAX), json!(1), i32::MAX, 1),
            (20, json!(i32::MIN), json!(0), i32::MIN, 0),
            (20, json!(0), json!(i64::MAX), 0, i64::MAX),
            (20, json!(0), json!(i64::MIN), 0, 0),
            (20, json!("unknown"), json!("unknown"), 0, 0),
            (20, json!(i64::from(i32::MAX) + 1), json!(null), 0, 0),
            (0, json!(0), json!(0), 0, 0),
            (255, json!(0), json!(0), 0, 0),
        ] {
            let row = CharacterRecord {
                id: 1,
                account_id: "fixture".into(),
                slot: 0,
                name: "Fixture".into(),
                level,
                job: 2,
                state_json: json!({
                    "grow_type": 0,
                    "gm_sp": raw_bonus,
                    "sp_spent": raw_spent,
                    "skills": [[174,1,102]]
                })
                .to_string(),
                favorite_slot: 0,
                other: Default::default(),
            };
            let before = row.clone();
            let bytes = skill19_body(&row, catalog, false).unwrap();
            let body = &bytes[4..];
            assert_eq!(&body[..3], &[8, 19, 18]);
            let mut at = 3;
            let len = next_varint(body, &mut at) as usize;
            let first = &body[at..at + len];
            assert_eq!(first[0], 8);
            let mut within = 1;
            let actual_sp = next_varint(first, &mut within);
            // Exact prior/source SP calculation; preserve the existing host
            // level clamp, getter defaults and overflow-safe signed bounds.
            let natural = natural_points_for_level(level.clamp(1, 100)).unwrap();
            let panel = (i64::from(natural.sp) + i64::from(bonus)).clamp(0, 65535);
            assert_eq!(actual_sp, panel.saturating_sub(spent).max(0) as u32);
            at += len;
            assert_eq!(body[at], 18);
            at += 1;
            assert_eq!(next_varint(body, &mut at) as usize, len);
            assert_eq!(&body[at..], first);
            assert_eq!(row, before);
        }
    }

    #[test]
    fn existing_ordinary_skill_reader_reuses_fixed_rank_and_retains_legacy_rows() {
        let catalog = NativeTpCatalog::pinned().unwrap();
        // Detached existing numeric rows, not acquired skills or a
        // real actor. Job2 branch1 has first-awakening skill64.
        for (level, grow, contract, basic, first, basic_slot, first_slot, expected) in [
            (50u8, 0x11u8, false, 1u32, 3u32, 102u32, 7u32, (50u32, 1u32)),
            (50, 0x11, true, 1, 3, 102, 7, (50, 2)),
            (49, 0x11, false, 1, 3, 102, 7, (49, 3)),
            (100, 0x31, true, 0, 300, 102, 255, (0, 12)),
            (255, 0xff, false, 300, 5, 255, 500, (100, 5)),
            (0, 0x11, false, 1, 3, 102, 7, (1, 3)),
        ] {
            let row = CharacterRecord {
                id: 1,
                account_id: "fixture".into(),
                slot: 0,
                name: "Fixture".into(),
                level,
                job: 2,
                state_json: json!({
                    "grow_type": grow,
                    "skills": [[174,basic,basic_slot],[64,first,first_slot]]
                })
                .to_string(),
                favorite_slot: 0,
                other: Default::default(),
            };
            let before = row.clone();
            let bytes = skill19_body(&row, catalog, contract).unwrap();
            let body = &bytes[4..];
            assert_eq!(&body[..3], &[8, 19, 18]);
            let mut at = 3;
            let len = next_varint(body, &mut at) as usize;
            let style = &body[at..at + len];
            assert_eq!(style[0], 8);
            let mut within = 1;
            let _sp = next_varint(style, &mut within);
            assert_eq!(style[within], 16);
            within += 1;
            let _tp = next_varint(style, &mut within);
            let mut displayed = BTreeMap::new();
            while within < style.len() {
                assert_eq!(style[within], 26);
                within += 1;
                let size = next_varint(style, &mut within) as usize;
                let skill = &style[within..within + size];
                assert_eq!(skill[0], 8);
                let mut i = 1;
                let slot = next_varint(skill, &mut i);
                assert_eq!(skill[i], 16);
                i += 1;
                let id = next_varint(skill, &mut i);
                assert_eq!(skill[i], 24);
                i += 1;
                let rank = next_varint(skill, &mut i);
                assert_eq!(i, skill.len());
                assert!(displayed.insert(id, (rank, slot)).is_none());
                within += size;
            }
            assert_eq!(
                displayed,
                BTreeMap::from([
                    (174, (expected.0, basic_slot)),
                    (64, (expected.1, first_slot)),
                ])
            );
            at += len;
            assert_eq!(body[at], 18);
            at += 1;
            assert_eq!(next_varint(body, &mut at) as usize, len);
            assert_eq!(&body[at..], style);
            assert_eq!(row, before);
        }
    }
}
