//! Wisdom pillar components. Admission, common C39 EXP and C46 storage remain
//! the caller's original stages; a successful component is not an entered run.
use crate::{room_loading::RoomRuntime, store::StoreError, town_entry::EntryPacket};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

pub mod battle;
pub mod combat;
pub mod dispatch;
pub mod entry;
pub mod exit;
pub mod life;
pub mod loading;
pub mod movement;
pub mod pet_progress;
pub mod pickup;
pub mod rewards;
pub mod session;
pub mod settlement;
pub mod settlement_session;

pub const DUNGEON: u32 = 100000151;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub fn metadata() -> Result<&'static Value, StoreError> {
    static DATA: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/wisdom-pillar-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data["Schema"] != 1
            || data["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || data["Dungeon"] != DUNGEON
            || data["Rooms"].as_array().is_none_or(|rows| rows.len() != 4)
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn room(map: u32) -> Result<Option<&'static Value>, StoreError> {
    Ok(metadata()?["Rooms"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|r| r["Map"].as_u64() == Some(u64::from(map))))
}
pub fn reward_actor(map: u32) -> Result<u32, StoreError> {
    room(map)?.map_or(Ok(0), |r| {
        r["RewardActor"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(invalid)
    })
}
pub fn enemy_count(map: u32) -> Result<usize, StoreError> {
    room(map)?.map_or(Ok(0), |r| {
        r["Room"]["Enemies"]
            .as_array()
            .map(Vec::len)
            .ok_or_else(invalid)
    })
}
pub fn cleared_enemy_count(map: u32, killed: &BTreeSet<u32>) -> Result<usize, StoreError> {
    let Some(room) = room(map)? else {
        return Err(invalid());
    };
    Ok(room["Room"]["Enemies"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|id| {
            id.as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .is_some_and(|id| killed.contains(&id))
        })
        .count())
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct RewardPlan {
    pub native_type: u8,
    pub pillar_type: u8,
    pub rewards: Vec<(i64, i64)>,
}
#[derive(Clone, Default, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Run {
    pub boss_map: u32,
    pub pillar_initialized: bool,
    pub loot_granted: bool,
    pub reward_plan: Option<RewardPlan>,
    pub loot_plan: Option<Vec<(i64, i64)>>,
}
pub struct InitializePlan {
    pub packet: EntryPacket,
    pub after_send: Run,
}
/// C45 already accepted its destination. Original N1774 precedes N29; apply
/// after_send only when the actual N1774 write returns successfully.
pub fn initialization(
    runtime: &RoomRuntime,
    run: &Run,
) -> Result<Option<InitializePlan>, StoreError> {
    if runtime.dungeon_id != DUNGEON || room(runtime.map_id)?.is_none() || run.pillar_initialized {
        return Ok(None);
    }
    let Some(plan) = run.reward_plan.as_ref() else {
        return Ok(None);
    };
    let mut after_send = run.clone();
    after_send.pillar_initialized = true;
    Ok(Some(InitializePlan {
        packet: packet(1774, vec![plan.native_type, plan.pillar_type]),
        after_send,
    }))
}
#[derive(Debug, PartialEq, Eq)]
pub enum Guard {
    OtherActor,
    Ignore,
    ConfirmedReplay,
    WaitingForEnemies,
    NeedsAdmissionPlan,
    Ready,
}
/// Only the inline pillar-specific C39 predicates and its reward helper.
/// OtherActor delegates to the caller; it is never a new ordinary-monster grant.
pub fn guard(
    runtime: &RoomRuntime,
    run: &Run,
    current_owner: bool,
    actor: u32,
) -> Result<Guard, StoreError> {
    if runtime.dungeon_id != DUNGEON || actor == 0 || actor != reward_actor(runtime.map_id)? {
        return Ok(Guard::OtherActor);
    }
    if runtime.map_id != run.boss_map
        || runtime.player_dead
        || !current_owner
        || runtime.phase != "Dungeon"
        || run.loot_granted
        || !run.pillar_initialized
    {
        return Ok(Guard::Ignore);
    }
    let Some(killed) = runtime.killed_by_map.get(&runtime.map_id) else {
        return Ok(Guard::WaitingForEnemies);
    };
    if killed.contains(&actor) {
        return Ok(Guard::ConfirmedReplay);
    }
    if cleared_enemy_count(runtime.map_id, killed)? < enemy_count(runtime.map_id)? {
        return Ok(Guard::WaitingForEnemies);
    }
    if run.loot_plan.is_none() && run.reward_plan.is_none() {
        return Ok(Guard::NeedsAdmissionPlan);
    }
    Ok(Guard::Ready)
}
pub struct GrantPlan {
    pub runtime_before_send: RoomRuntime,
    pub run_before_send: Run,
    pub packet: EntryPacket,
}
/// GroundDrops and Granted are adopted before the one carrying N38. Failure
/// retains that prefix. Common C39 sends N37 before its later room bookkeeping.
pub fn grant(
    runtime: &RoomRuntime,
    run: &Run,
    current_owner: bool,
    actor: u32,
) -> Result<Option<GrantPlan>, StoreError> {
    if guard(runtime, run, current_owner, actor)? != Guard::Ready {
        return Ok(None);
    }
    let mut next = runtime.clone();
    let mut run = run.clone();
    if run.loot_plan.is_none() {
        run.loot_plan = Some(
            run.reward_plan
                .as_ref()
                .ok_or_else(invalid)?
                .rewards
                .clone(),
        );
    }
    let rewards = run.loot_plan.as_ref().ok_or_else(invalid)?;
    let mut scene = 500u16;
    let mut drops = Vec::new();
    for &(item, count) in rewards {
        while next.ground_drops.contains_key(&(10000 + u32::from(scene))) {
            scene = scene.checked_add(1).ok_or_else(invalid)?;
        }
        let key = 10000 + u32::from(scene);
        let drop = crate::room_loading::RoomGroundDrop {
            key,
            scene,
            item,
            count,
            map: runtime.map_id,
            picked: false,
            slot: -1,
            raw: None,
            coin_source: None,
        };
        scene = scene.wrapping_add(1);
        next.ground_drops.insert(key, drop.clone());
        drops.push(drop);
    }
    run.loot_granted = true;
    Ok(Some(GrantPlan {
        runtime_before_send: next,
        run_before_send: run,
        packet: packet(38, ground_body(actor as u16, &drops)?),
    }))
}
/// Source records the scene actor after N38 and N37, but leaves Kills, EXP,
/// CombatWear and ordinary defeat hooks untouched for this removal.
pub fn after_c39_packets(runtime: &RoomRuntime, actor: u32) -> RoomRuntime {
    let mut next = runtime.clone();
    next.room_kills.insert(actor);
    next.killed_by_map
        .entry(next.map_id)
        .or_default()
        .insert(actor);
    next
}
/// Wisdom's part of the common boss-clear expression. No settlement screen
/// or persistent fragment credit is performed by this predicate.
pub fn clear_ready(runtime: &RoomRuntime, run: &Run) -> Result<bool, StoreError> {
    if runtime.dungeon_id != DUNGEON
        || runtime.settlement_started
        || !run.loot_granted
        || room(runtime.map_id)?.is_none()
    {
        return Ok(false);
    }
    let Some(killed) = runtime.killed_by_map.get(&runtime.map_id) else {
        return Ok(false);
    };
    let count = enemy_count(runtime.map_id)?;
    Ok(count > 0 && cleared_enemy_count(runtime.map_id, killed)? >= count)
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
fn ground_body(
    actor: u16,
    drops: &[crate::room_loading::RoomGroundDrop],
) -> Result<Vec<u8>, StoreError> {
    let mut body = actor.to_le_bytes().to_vec();
    body.extend((drops.len() as u16).to_le_bytes());
    for drop in drops {
        body.extend(drop.key.to_le_bytes());
        let mut row = [0u8; 153];
        row[..2].copy_from_slice(&drop.scene.to_le_bytes());
        row[2..6].copy_from_slice(&(drop.item as u32).to_le_bytes());
        row[6..10].copy_from_slice(&(drop.count as u32).to_le_bytes());
        let maximum = metadata()?["Durability"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .find(|entry| entry["Item"].as_i64() == Some(drop.item))
            .and_then(|entry| entry["Maximum"].as_u64())
            .and_then(|n| u16::try_from(n).ok())
            .ok_or_else(invalid)?;
        row[11..13].copy_from_slice(&maximum.to_le_bytes());
        body.extend(row);
        body.extend(u16::MAX.to_le_bytes());
        body.extend(0u16.to_le_bytes());
    }
    body.extend([0, 0, 255, 0, 0]);
    Ok(body)
}
