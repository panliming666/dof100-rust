//! Wisdom C39's resource identity, source replay order and EXP calculations.
//! Collection/activity drop dispatch remains a separate, ordered store stage.
use super::{DUNGEON, GrantPlan, Guard, grant, guard, invalid};
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::native_level_progression::{experience_for_level, level_for_experience};
use serde_json::Value;
use std::sync::OnceLock;

/// Actual original BaseRoomMonsters and both original objective matchers,
/// rather than N29's rainbow visual replacement of monster 109010632.
pub fn metadata() -> Result<&'static Value, StoreError> {
    static DATA: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Value = serde_json::from_slice(include_bytes!(
            "../../resources/native-entry/wisdom-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data["Schema"] != 1
            || data["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || data["Dungeon"] != DUNGEON
            || data["Actors"]
                .as_array()
                .is_none_or(|rows| rows.len() != 103)
            || data["CollectionMatches"]
                .as_array()
                .is_none_or(|rows| !rows.is_empty())
            || data["HuntMatches"]
                .as_array()
                .is_none_or(|rows| !rows.is_empty())
            || data["StoryDropRoom"] != false
            || !data["ModCoins"].is_null()
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}

#[derive(Clone, Copy, Debug)]
pub struct Monster {
    pub actor: u16,
    pub code: u32,
    pub level: u8,
    pub kind: u8,
    pub special: u8,
}
pub enum Removal {
    Ignore,
    Replay(EntryPacket),
    Pillar(Box<GrantPlan>),
    Enemy(Monster),
}
pub fn removal(
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
) -> Result<Removal, StoreError> {
    if runtime.dungeon_id != DUNGEON {
        return Err(invalid());
    }
    if runtime.phase != "Dungeon" || body.len() < 4 {
        return Ok(Removal::Ignore);
    }
    let actor = u32::from_le_bytes(body[..4].try_into().expect("four actor bytes"));
    let run = runtime.wisdom.as_ref().ok_or_else(invalid)?;
    // Pillar's own guard precedes the generic confirmed-death replay. A
    // granted pillar is silent; a confirmed ordinary actor repeats N38 only.
    match guard(runtime, run, current_owner, actor)? {
        Guard::Ready => {
            return Ok(grant(runtime, run, current_owner, actor)?
                .map_or(Removal::Ignore, |plan| Removal::Pillar(Box::new(plan))));
        }
        Guard::OtherActor => {}
        _ => return Ok(Removal::Ignore),
    }
    let Ok(actor) = u16::try_from(actor) else {
        return Ok(Removal::Ignore);
    };
    if runtime
        .killed_by_map
        .get(&runtime.map_id)
        .is_some_and(|k| k.contains(&u32::from(actor)))
    {
        return Ok(Removal::Replay(empty_death(actor)));
    }
    let actors = metadata()?["Actors"].as_array().ok_or_else(invalid)?;
    let Some(m) = actors.iter().find(|m| {
        m["Map"].as_u64() == Some(u64::from(runtime.map_id))
            && m["Actor"].as_u64() == Some(u64::from(actor))
    }) else {
        return Ok(Removal::Ignore);
    };
    let integer = |field: &str| m[field].as_u64().ok_or_else(invalid);
    Ok(Removal::Enemy(Monster {
        actor,
        code: u32::try_from(integer("Code")?).map_err(|_| invalid())?,
        level: u8::try_from(integer("Level")?).map_err(|_| invalid())?,
        kind: u8::try_from(integer("Kind")?).map_err(|_| invalid())?,
        special: u8::try_from(integer("Special")?).map_err(|_| invalid())?,
    }))
}
pub fn empty_death(actor: u16) -> EntryPacket {
    let mut body = actor.to_le_bytes().to_vec();
    body.extend([0, 0, 0, 0, 255, 0, 0]);
    EntryPacket {
        class: 0,
        opcode: 38,
        body,
        compressed: false,
    }
}
pub fn monster_experience(
    monster: Monster,
    row: &CharacterRecord,
    difficulty: u8,
    growth_contract: bool,
) -> Result<u32, StoreError> {
    if monster.special == 1 || monster.code == 56718 {
        return Ok(0);
    }
    let basis = crate::tutorial_combat::monster_experience(monster.level, row.level, difficulty)?
        .saturating_mul(2);
    Ok(if growth_contract && row.level < 100 {
        u64::from(basis)
            .saturating_add(u64::from(basis) * 20 / 100)
            .min(u64::from(u32::MAX)) as u32
    } else {
        basis
    })
}
/// AddExp reads the current physical StateJson, independently of Selected's
/// header used by the earlier formula. It is a direct save, without pruning.
pub fn add_experience(
    stored: &CharacterRecord,
    amount: u64,
) -> Result<CharacterRecord, StoreError> {
    let state = stored.state()?;
    let old_level = state
        .get("level")
        .map_or(Some(1), Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(invalid)?;
    let mut total = state
        .get("exp")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        .max(experience_for_level(old_level.clamp(1, 100) as u8).map_err(|_| invalid())?);
    if old_level < 100 {
        total = total.saturating_add(amount);
    }
    let mut result = crate::premium_reconcile::grant_growth_experience(
        stored,
        total,
        level_for_experience(total),
    )?;
    result.state_json = crate::source_state_json::state(&result.state()?)?;
    Ok(result)
}
/// These mutations belong after N38 and N37. A pillar never increments Kills
/// or invokes the ordinary first-kill wear/defeat hooks.
pub fn after_packets(runtime: &RoomRuntime, actor: u32) -> Result<RoomRuntime, StoreError> {
    if runtime.wisdom.is_none() {
        return Err(invalid());
    }
    Ok(super::after_c39_packets(runtime, actor))
}
pub fn clear_after_hooks(runtime: &mut RoomRuntime) -> Result<bool, StoreError> {
    if super::clear_ready(runtime, runtime.wisdom.as_ref().ok_or_else(invalid)?)? {
        runtime.settlement_started = true;
        return Ok(true);
    }
    Ok(false)
}
