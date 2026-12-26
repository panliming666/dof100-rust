//! Live-record actor projections. Literal templates are the same input data
//! used by current C# dev; identities, skills, stats and wear come from SQL.
use crate::store::{CharacterRecord, StoreError};
use dof100_domain::{
    native_encoded_name::{VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile},
    native_fixed_skill_display::{ObservedLearnedSkillRow, display_observed_skill},
    native_starter_equipment::starter_equipment_metadata,
};
use dof100_wire::NativeOriginalBaseStats;
use serde_json::Value;
use std::collections::BTreeMap;

const SCENE: &[u8] = include_bytes!("../resources/native-entry/TownUserInfo637.bin");
const TOWN: &[u8] = include_bytes!("../resources/native-entry/TownUserInfo549.bin");
const SELECTED: &[u8] = include_bytes!("../resources/native-entry/DungeonOp2_549.bin");

pub struct ActorContext<'a> {
    pub region: u8,
    pub channel: u8,
    pub adventure_name: &'a str,
    pub adventure_level: u8,
    pub has_room: bool,
    pub black_diamond: bool,
    pub skill_contract: bool,
    pub speech_standing: i32,
    pub guild_id: u32,
    pub guild_group: u32,
}
fn number(state: &Value, key: &str, default: i64) -> Result<i64, StoreError> {
    state
        .get(key)
        .map_or(Some(default), Value::as_i64)
        .ok_or(StoreError::InvalidRecord)
}
fn grow(row: &CharacterRecord, state: &Value) -> Result<u8, StoreError> {
    let mut value =
        u8::try_from(number(state, "grow_type", 0)?).map_err(|_| StoreError::InvalidRecord)?;
    if matches!(row.job, 9 | 10) && value & 15 == 1 {
        value &= 0xf0;
    }
    Ok(value)
}
fn plain_state(row: &CharacterRecord) -> Result<Value, StoreError> {
    let state = row.state()?;
    // The fresh and ordinary uncrafted path has no variable wear records.
    // Remaining codecs must handle actual saved records before this producer
    // accepts them; they are never silently removed from an actor response.
    for key in [
        "unsealed",
        "equipment_craft",
        "change_ability",
        "pet_inventory",
        "avatar_inventory",
        "skin_choices_cn",
        "talismans",
        "worn_talismans",
        "avatar_tints",
    ] {
        if let Some(value) = state.get(key) {
            if !value.is_null()
                && !value.as_object().is_some_and(|v| v.is_empty())
                && !value.as_array().is_some_and(|v| v.is_empty())
            {
                return Err(StoreError::InvalidRecord);
            }
        }
    }
    Ok(state)
}
fn equipment(state: &Value) -> Result<Vec<(u8, u32)>, StoreError> {
    let mut rows = Vec::new();
    for raw in state
        .get("equipment")
        .and_then(Value::as_array)
        .ok_or(StoreError::InvalidRecord)?
    {
        let raw = raw
            .as_array()
            .filter(|r| r.len() == 2)
            .ok_or(StoreError::InvalidRecord)?;
        let slot = raw[0]
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let item = raw[1]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .filter(|&v| v > 0)
            .ok_or(StoreError::InvalidRecord)?;
        if rows.iter().any(|&(old, _)| old == slot) {
            return Err(StoreError::InvalidRecord);
        }
        rows.push((slot, item));
    }
    rows.sort_by_key(|&(slot, _)| slot);
    Ok(rows)
}
fn actor_slot(slot: u8) -> u8 {
    match slot {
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
    }
}
fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)
}

pub fn scene_actor(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
) -> Result<Vec<u8>, StoreError> {
    let state = plain_state(row)?;
    let mut body = SCENE.to_vec();
    body[3] = context.region;
    body[4] = context.channel;
    body[15] = 0;
    body[145..147].copy_from_slice(&row.id.to_le_bytes());
    body[155] = row.job;
    body[156] = grow(row, &state)?;
    body[157] = row.level;
    body[55..72].fill(0);
    let mut team = codec()?
        .encode_text(context.adventure_name)
        .map_err(|_| StoreError::InvalidRecord)?;
    if team.len() > 16 {
        return Err(StoreError::InvalidRecord);
    }
    body[55..55 + team.len()].copy_from_slice(&team);
    team.clear();
    body[95..99].fill(0);
    body[103] = 0;
    body[125..129].fill(0);
    body[136] = 0;
    body[137] = 255;
    body[536..540].copy_from_slice(&context.guild_id.to_le_bytes());
    body[540..544].copy_from_slice(&context.guild_group.to_le_bytes());
    body[554] = u8::from(context.has_room);
    body[555] = u8::from(context.black_diamond);
    body[556..560].copy_from_slice(&context.speech_standing.to_le_bytes());
    if let Some(expert) = state.get("expert_job") {
        body[577] =
            u8::try_from(number(expert, "id", 0)?).map_err(|_| StoreError::InvalidRecord)?;
        body[578..582].copy_from_slice(
            &i32::try_from(number(expert, "exp", 0)?)
                .map_err(|_| StoreError::InvalidRecord)?
                .to_le_bytes(),
        );
    } else {
        body[577..582].fill(0);
    }
    let mood = state
        .get("mood_id")
        .and_then(Value::as_u64)
        .filter(|&v| v <= 9)
        .unwrap_or(0) as u16;
    body[617..619].copy_from_slice(&mood.to_le_bytes());
    let worn = equipment(&state)?;
    if let Some((_, item)) = worn.iter().find(|&&(slot, _)| slot == 17) {
        body[487..491].copy_from_slice(&item.to_le_bytes());
    }
    for slot in 0..14u8 {
        let item = worn
            .iter()
            .find(|&&(internal, _)| {
                ((internal <= 11) || matches!(internal, 17 | 24)) && actor_slot(internal) == slot
            })
            .map_or(u32::MAX, |&(_, item)| item);
        let offset = 162 + usize::from(slot) * 25;
        body[offset..offset + 4].copy_from_slice(&item.to_le_bytes());
    }
    // Rename the variable field last, as in FillActorName. No fixed-width
    // truncation or sample identity can survive this expansion.
    let name = codec()?
        .encode_text(&row.name)
        .map_err(|_| StoreError::InvalidRecord)?;
    if name.is_empty() || name.len() > 128 {
        return Err(StoreError::InvalidRecord);
    }
    let old = u32::from_le_bytes(
        body[147..151]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    ) as usize;
    let mut renamed = body[..147].to_vec();
    renamed.extend((name.len() as u32).to_le_bytes());
    renamed.extend(name);
    renamed.extend(&body[151 + old..]);
    Ok(renamed)
}

pub fn detailed_actor(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    town: bool,
) -> Result<Vec<u8>, StoreError> {
    let state = plain_state(row)?;
    let grow = grow(row, &state)?;
    let template = if town { TOWN } else { SELECTED };
    let worn = if town { equipment(&state)? } else { Vec::new() };
    if worn.len() > 255 {
        return Err(StoreError::InvalidRecord);
    }
    let mut body = template[..133].to_vec();
    body.push(worn.len() as u8);
    for (slot, item) in worn {
        let meta = starter_equipment_metadata(item)
            .filter(|m| m.slot.internal_slot() == slot)
            .ok_or(StoreError::InvalidRecord)?;
        let at = if slot == 15 {
            364
        } else if matches!(slot, 11 | 25) {
            134
        } else {
            249
        };
        let mut record = template[at..at + 115].to_vec();
        record[0] = actor_slot(slot);
        record[1..5].copy_from_slice(&item.to_le_bytes());
        record[10..12].fill(0);
        let current = state
            .get("durability")
            .and_then(|v| v.get((65536 + u32::from(slot)).to_string()))
            .map_or(Some(i64::from(meta.max_durability)), Value::as_i64)
            .ok_or(StoreError::InvalidRecord)?;
        record[10..12].copy_from_slice(
            &(current.clamp(0, i64::from(meta.max_durability)) as u16).to_le_bytes(),
        );
        body.extend(record);
    }
    body.extend(&template[479..505]);
    let mut skills = BTreeMap::new();
    for raw in state
        .get("skills")
        .and_then(Value::as_array)
        .ok_or(StoreError::InvalidRecord)?
    {
        let cells = raw
            .as_array()
            .filter(|v| v.len() == 3)
            .ok_or(StoreError::InvalidRecord)?;
        let skill = cells[0]
            .as_u64()
            .and_then(|v| u16::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let rank = cells[1]
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let slot = cells[2]
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let row = display_observed_skill(
            row.job,
            grow,
            row.level,
            Some(context.skill_contract),
            ObservedLearnedSkillRow {
                skill,
                learned_rank: rank,
                slot,
            },
        )
        .map_err(|_| StoreError::InvalidRecord)?;
        skills.insert(skill, row.display_rank);
    }
    if skills.len() > 255 {
        return Err(StoreError::InvalidRecord);
    }
    body.push(skills.len() as u8);
    for (skill, rank) in skills {
        body.extend(skill.to_le_bytes());
        body.push(rank);
    }
    let mut tail = [0; 22];
    if (1..=50).contains(&context.adventure_level) {
        tail[11..15].copy_from_slice(&u32::from(context.adventure_level).to_le_bytes());
    }
    body.extend(tail);
    body[3] = context.region;
    body[4] = context.channel;
    body[26..28].copy_from_slice(&row.id.to_le_bytes());
    let exp = state
        .get("exp")
        .and_then(Value::as_u64)
        .ok_or(StoreError::InvalidRecord)?;
    body[28..36].copy_from_slice(
        &(if row.level >= 100 {
            5_317_313_722u64
        } else {
            exp
        })
        .to_le_bytes(),
    );
    body[40..132].copy_from_slice(
        // CharacterStats resolves the low career nibble. Awakening is retained
        // in the scene's growth byte, but does not change the numeric base row.
        NativeOriginalBaseStats::new(row.job, row.level, grow & 15)
            .map_err(|_| StoreError::InvalidRecord)?
            .body(),
    );
    body[132] = number(&state, "ex_equip_slot_stat", 0)? as u8;
    Ok(body)
}
