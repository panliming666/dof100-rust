//! Native tutorial C42, and the socket's subsequent town appearance refresh.
use crate::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    pet_inventory::{pet_bag_body, pet_details_body, read_pets},
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError, fatigue_day},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::FatigueDay;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct TownExitRuntime {
    pub phase: String,
    pub dungeon_id: u32,
    pub town: u32,
    pub area: u32,
    pub x: i32,
    pub y: i32,
    pub dir: u8,
    pub pre_dungeon_town: u32,
    pub pre_dungeon_area: u32,
    pub pre_dungeon_x: i32,
    pub pre_dungeon_y: i32,
    pub pre_dungeon_dir: u8,
    pub player_dead: bool,
    pub need_town_avatar_resend: bool,
    pub town_avatar_refresh_pending: bool,
    pub privilege_buff_entry: i64,
    pub potion_ready_at: BTreeMap<i32, i64>,
    pub pending_story_object: Option<Value>,
    pub accepted_quests: Vec<u32>,
}
pub struct TownExitContext<'a, 'b> {
    pub selected: bool,
    pub current_owner: bool,
    pub now: i64,
    pub runtime: &'a TownExitRuntime,
    pub actor: &'a ActorContext<'b>,
}
pub struct TownExitPlan {
    pub character: CharacterRecord,
    pub runtime: TownExitRuntime,
    pub packets: Vec<EntryPacket>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Mode {
    mode: i32,
    dungeon: u32,
    reward: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    templates: BTreeMap<String, String>,
    oculus_modes: Vec<Mode>,
    exile_cards: Vec<u32>,
    crow_daily: Vec<u32>,
    crow_weekly: Vec<u32>,
    privilege_buff: u32,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/town-exit-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.oculus_modes.len() != 4
            || data.exile_cards.len() != 3
            || data.crow_daily.len() != 4
            || data.crow_weekly.len() != 4
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/town-exit-catalog.json"
    ))
    .map_err(|_| invalid())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed,
    }
}
fn upsert(rows: &mut Vec<(u32, u8)>, id: u32, value: u8) {
    if let Some(row) = rows.iter_mut().find(|row| row.0 == id) {
        row.1 = value
    } else {
        rows.push((id, value))
    }
}
fn count(state: &Value, key: &str) -> i32 {
    state
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
        .max(0)
}
/// Original N1734 dictionary order, effective daily/Thursday-week counters and
/// character/account special allowances; these are read projections only.
pub fn reward_counts_body(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let data = catalog()?;
    let state = row.state()?;
    for key in ["dungeon_counts_day", "dungeon_counts_week", "prey_week"] {
        if state
            .get(key)
            .is_some_and(|value| !value.is_null() && !value.is_string())
        {
            return Err(invalid());
        }
    }
    let day = FatigueDay::from_unix_seconds(now).ordinal();
    let stamp = fatigue_day(day);
    let week = fatigue_day(day - day.rem_euclid(7));
    let day_number = day.checked_add(719162).ok_or_else(invalid)?;
    let same_day = state.get("dungeon_counts_day").and_then(Value::as_str) == Some(stamp.as_str());
    let same_week = state.get("dungeon_counts_week").and_then(Value::as_str) == Some(week.as_str());
    let original = include_bytes!("../resources/native-entry/ExitOp1734.bin");
    if original.len() != 1 + 5 * usize::from(original[0]) {
        return Err(invalid());
    }
    let mut rows = Vec::new();
    for row in original[1..].chunks_exact(5) {
        upsert(
            &mut rows,
            u32::from_le_bytes(row[..4].try_into().map_err(|_| invalid())?),
            row[4],
        );
    }
    if let Some(saved) = state
        .get("adventure_special_reward_daily")
        .filter(|value| value.is_object())
    {
        if let Some(day) = saved.get("day").filter(|value| !value.is_null()) {
            let saved_day = day
                .as_i64()
                .and_then(|value| i32::try_from(value).ok())
                .ok_or_else(invalid)?;
            if i64::from(saved_day) == day_number {
                if let Some(counts) = saved.get("counts").filter(|value| !value.is_null()) {
                    let counts = counts.as_array().ok_or_else(invalid)?;
                    if counts.iter().any(|value| {
                        value
                            .as_i64()
                            .and_then(|value| i32::try_from(value).ok())
                            .is_none()
                    }) {
                        return Err(invalid());
                    }
                }
            }
        }
    }
    let daily = state
        .get("adventure_special_reward_daily")
        .filter(|saved| saved.get("day").and_then(Value::as_i64) == Some(day_number))
        .and_then(|saved| saved.get("counts"))
        .and_then(Value::as_array)
        .filter(|values| values.len() == 29);
    for (id, column, limit) in [
        (100000002, 28, 6),
        (100000176, 10, 3),
        (100000177, 11, 3),
        (100000178, 12, 2),
        (100000179, 13, 2),
    ] {
        let used = daily
            .and_then(|values| values[column].as_i64())
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(0);
        upsert(&mut rows, id, (limit - used.clamp(0, limit)) as u8);
    }
    let completed = crate::quests::ids(&state, "completed_quests")?;
    if row.level >= 100 && completed.contains(&12217) {
        // Original DarkUsed uses the raw ordinal substring as a fast path.
        // After that precheck, a missing or malformed decoded field is
        // exhausted. This distinction matters for legacy raw escapes and
        // unknown fields; it affects the display only, not admission.
        let key = "dark_trace_special_reward";
        let used = if !row.state_json.contains(key) {
            0
        } else {
            state
                .get(key)
                .and_then(Value::as_array)
                .filter(|v| v.len() == 2)
                .and_then(|v| Some((v[0].as_i64()?, v[1].as_i64()?)))
                .filter(|&(stamp, count)| {
                    i32::try_from(stamp).is_ok() && stamp <= day_number && (0..=5).contains(&count)
                })
                .map_or(
                    5,
                    |(stamp, count)| if stamp == day_number { count } else { 0 },
                )
        };
        upsert(&mut rows, 9650, (5 - used) as u8);
    }
    if row.level >= 100 && completed.contains(&12380) {
        let account = &snapshot.globals["AdventureAccounts"][row.account_id.as_str()];
        let period = (day_number + 4) / 7;
        let used = if account.get("RevelationWeek").and_then(Value::as_i64) == Some(period) {
            account
                .get("RevelationRewards")
                .and_then(Value::as_i64)
                .unwrap_or(0)
                .clamp(0, 6)
        } else {
            0
        };
        upsert(&mut rows, 100000548, (6 - used) as u8);
    }
    let reward = if same_week {
        count(&state, "oculus_reward_weekly")
    } else {
        0
    };
    let abyss = if same_day {
        count(&state, "oculus_abyss_reward_daily")
    } else {
        0
    };
    for mode in &data.oculus_modes {
        upsert(
            &mut rows,
            mode.dungeon,
            if mode.mode == 3 {
                1 - abyss
            } else {
                mode.reward - reward
            }
            .clamp(0, 127) as u8,
        );
    }
    let exile = if same_week {
        if state.get("exile_card_weekly").is_some() {
            count(&state, "exile_card_weekly")
        } else {
            count(&state, "exile_boss_reward_weekly")
        }
    } else {
        0
    };
    // C# chained indexer assignment evaluates its rightmost write first:
    // Map = Guide = Solo = value inserts Solo before Guide; Map may preexist.
    for &id in data.exile_cards.iter().rev() {
        upsert(&mut rows, id, (1 - exile).clamp(0, 127) as u8);
    }
    for (index, &id) in data.crow_daily.iter().enumerate() {
        let key = format!("blackcrow_daily_{}", 522 + index);
        let used = if same_day { count(&state, &key) } else { 0 };
        upsert(&mut rows, id, u8::from(used == 0));
    }
    let crow = if same_week {
        count(&state, "blackcrow_reward_weekly")
    } else {
        0
    };
    for &id in &data.crow_weekly {
        upsert(&mut rows, id, (1 - crow).clamp(0, 127) as u8);
    }
    let mut body = vec![u8::try_from(rows.len()).map_err(|_| invalid())?];
    for (id, left) in rows {
        body.extend(id.to_le_bytes());
        body.push(left);
    }
    Ok(body)
}
pub(crate) fn location_packets(
    row: &CharacterRecord,
    runtime: &TownExitRuntime,
) -> Vec<EntryPacket> {
    let mut area = row.id.to_le_bytes().to_vec();
    area.extend(runtime.town.to_le_bytes());
    area.push(runtime.area as u8);
    area.extend((runtime.x as u16).to_le_bytes());
    area.extend((runtime.y as u16).to_le_bytes());
    area.extend([runtime.dir, 0]);
    let mut users = runtime.town.to_le_bytes().to_vec();
    users.push(runtime.area as u8);
    users.extend(1u16.to_le_bytes());
    users.extend(row.id.to_le_bytes());
    users.extend((runtime.x as u16).to_le_bytes());
    users.extend((runtime.y as u16).to_le_bytes());
    users.extend([runtime.dir, 0, 1]);
    vec![packet(0, 23, area, false), packet(0, 24, users, false)]
}
/// Only the admitted tutorial/empty-town run is owned here. Settlement cards,
/// active pass 2520 and raid-team benefit publishers remain their own systems.
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
) -> Result<TownExitPlan, StoreError> {
    plan_view(snapshot, row, body, context, false, false)
}
/// Original GetInventory reads the supplied Selected view, even after another
/// store operation replaced its account's current fixed-material projection.
pub fn plan_source_selected(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
) -> Result<TownExitPlan, StoreError> {
    plan_view(snapshot, row, body, context, true, false)
}
/// Source first9501 normal incomplete return, no ordinary retreat debt or
/// tutorial/write path. Only an actual known paid-run witness can call it.
pub(crate) fn plan_first9501_incomplete(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    paid: &crate::store::VerifiedAcceleration9501Entry,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9501
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.pending_room.is_some()
        || !matches!((actual.room,actual.map_id), (0,310307)|(1,310308)|(2,310309))
        || actual.loaded_rooms.as_slice() != &[[0,0,310307],[1,0,310308],[2,0,310309]][..usize::try_from(actual.room+1).map_err(|_|invalid())?]
        || actual.settlement_started
        || actual.settlement_published
        || actual.op31_sent
        || actual.player_dead
        // The private run validates the exact current live killed actor ledger before
        // calling this known paid return; no drops or settled reward exists.
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !paid.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

/// Original completed acceleration return, consumes only the same actual
/// settled runtime evidence from the dedicated successful source transaction.
pub(crate) fn plan_first9501_settled(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    settled: &crate::store::Verified9501Settled,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9501
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.map_id != 310309
        || actual.room != 2
        || actual.pending_room.is_some()
        || actual.loaded_rooms.as_slice() != [[0, 0, 310307], [1, 0, 310308], [2, 0, 310309]]
        || !actual.settlement_started
        || !actual.settlement_published
        || !actual.op31_sent
        || actual.player_dead
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !settled.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

pub(crate) fn plan_next9507_incomplete(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    paid: &crate::store::Verified9507Paid,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9507
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.pending_room.is_some()
        || !matches!((actual.room,actual.map_id), (0,310310)|(1,310311)|(2,310312)|(3,310313))
        || actual.loaded_rooms.as_slice() != &[[0,0,310310],[1,0,310311],[2,0,310312],[3,0,310313]][..usize::try_from(actual.room+1).map_err(|_|invalid())?]
        || actual.settlement_started
        || actual.settlement_published
        || actual.op31_sent
        || actual.player_dead
        // The private run validates the exact current live killed actor ledger before
        // calling this known paid return; no drops or settled reward exists.
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !paid.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

/// Original completed acceleration return, consumes only the same actual
/// settled runtime evidence from the dedicated successful source transaction.
pub(crate) fn plan_next9507_settled(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    settled: &crate::store::Verified9507Settled,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9507
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.map_id != 310313
        || actual.room != 3
        || actual.pending_room.is_some()
        || actual.loaded_rooms.as_slice()
            != [
                [0, 0, 310310],
                [1, 0, 310311],
                [2, 0, 310312],
                [3, 0, 310313],
            ]
        || !actual.settlement_started
        || !actual.settlement_published
        || !actual.op31_sent
        || actual.player_dead
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !settled.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

pub(crate) fn plan_next9502_incomplete(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    paid: &crate::store::Verified9502Paid,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9502
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.pending_room.is_some()
        || !matches!((actual.room,actual.map_id), (0,310314)|(1,310315)|(2,310316)|(3,310317)|(4,310318)|(5,310319)|(6,310320))
        || actual.loaded_rooms.as_slice() != &[[0,1,310314],[1,1,310315],[2,1,310316],[3,1,310317],[3,0,310318],[4,0,310319],[5,0,310320]][..usize::try_from(actual.room+1).map_err(|_|invalid())?]
        || actual.settlement_started
        || actual.settlement_published
        || actual.op31_sent
        || actual.player_dead
        // The private run validates the exact current live killed actor ledger before
        // calling this known paid return; no drops or settled reward exists.
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !paid.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

/// Original completed acceleration return, consumes only the same actual
/// settled runtime evidence from the dedicated successful source transaction.
pub(crate) fn plan_next9502_settled(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    settled: &crate::store::Verified9502Settled,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9502
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.map_id != 310320
        || actual.room != 6
        || actual.pending_room.is_some()
        || actual.loaded_rooms.as_slice()
            != [
                [0, 1, 310314],
                [1, 1, 310315],
                [2, 1, 310316],
                [3, 1, 310317],
                [3, 0, 310318],
                [4, 0, 310319],
                [5, 0, 310320],
            ]
        || !actual.settlement_started
        || !actual.settlement_published
        || !actual.op31_sent
        || actual.player_dead
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !settled.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

pub(crate) fn plan_next9503_incomplete(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    paid: &crate::store::Verified9503Paid,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9503
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.pending_room.is_some()
        || !matches!((actual.room,actual.map_id), (0,310321)|(1,310322)|(2,310323)|(3,310324)|(4,310325)|(5,310326)|(6,310327))
        || actual.loaded_rooms.as_slice() != &[[3,1,310321],[2,1,310322],[1,1,310323],[0,1,310324],[0,0,310325],[1,0,310326],[2,0,310327]][..usize::try_from(actual.room+1).map_err(|_|invalid())?]
        || actual.settlement_started
        || actual.settlement_published
        || actual.op31_sent
        || actual.player_dead
        // The private run validates the exact current live killed actor ledger before
        // calling this known paid return; no drops or settled reward exists.
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !paid.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

/// Original completed acceleration return, consumes only the same actual
/// settled runtime evidence from the dedicated successful source transaction.
pub(crate) fn plan_next9503_settled(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
    actual: &crate::room_loading::RoomRuntime,
    settled: &crate::store::Verified9503Settled,
) -> Result<TownExitPlan, StoreError> {
    if !body.is_empty()
        || !context.selected
        || !context.current_owner
        || actual.dungeon_id != 9503
        || actual.dungeon_difficulty != 2
        || actual.phase != "Dungeon"
        || actual.map_id != 310327
        || actual.room != 6
        || actual.pending_room.is_some()
        || actual.loaded_rooms.as_slice()
            != [
                [3, 1, 310321],
                [2, 1, 310322],
                [1, 1, 310323],
                [0, 1, 310324],
                [0, 0, 310325],
                [1, 0, 310326],
                [2, 0, 310327],
            ]
        || !actual.settlement_started
        || !actual.settlement_published
        || !actual.op31_sent
        || actual.player_dead
        || !actual.ground_drops.is_empty()
        || actual.active_dungeon_route.is_some()
        || actual.siroco_chain_quest != 0
        || &actual.exit_view() != context.runtime
        || !settled.matches_current_row(snapshot, row, actual.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }
    plan_view(snapshot, row, body, context, true, true)
}

fn plan_view(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    _body: &[u8],
    context: &TownExitContext<'_, '_>,
    source_selected: bool,
    acceleration9501_incomplete: bool,
) -> Result<TownExitPlan, StoreError> {
    let mut runtime = context.runtime.clone();
    let mut character = row.clone();
    let mut packets = Vec::new();
    if !context.selected
        || !context.current_owner
        || !matches!(runtime.phase.as_str(), "Town" | "DungeonSelect" | "Dungeon")
    {
        packets.push(packet(1, 42, vec![0, 20, 0], false));
        return Ok(TownExitPlan {
            character,
            runtime,
            packets,
        });
    }
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let routes = crate::tutorial_bootstrap::NativeTutorialCatalog::metadata()?;
    let route = routes["Routes"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|route| route["Dungeon"].as_u64() == Some(u64::from(runtime.dungeon_id)));
    if let Some(route) = route {
        let mut state = character.state()?;
        if state.get("tutorial_finished").and_then(Value::as_bool) != Some(true) {
            state["tutorial_finished"] = json!(true);
            character.state_json = state.to_string();
        }
        if runtime.dungeon_id == 7115 {
            runtime.town = 38;
            runtime.area = 0;
            runtime.x = 1677;
            runtime.y = 222;
            runtime.dir = 5;
        } else {
            runtime.town = route["Town"][0]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(invalid)?;
            runtime.area = route["Town"][1]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(invalid)?;
            runtime.x = route["Position"][0]
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(invalid)?;
            runtime.y = route["Position"][1]
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(invalid)?;
            runtime.dir = 5;
        }
    } else if runtime.dungeon_id == 0
        || (acceleration9501_incomplete && matches!(runtime.dungeon_id, 9501 | 9507 | 9502 | 9503))
    {
        runtime.town = runtime.pre_dungeon_town;
        runtime.area = runtime.pre_dungeon_area;
        runtime.x = runtime.pre_dungeon_x;
        runtime.y = runtime.pre_dungeon_y;
        runtime.dir = runtime.pre_dungeon_dir;
    } else {
        return Err(invalid());
    }
    runtime.potion_ready_at.clear();
    runtime.pending_story_object = None;
    runtime.phase = "Town".to_owned();
    runtime.player_dead = false;
    if runtime.privilege_buff_entry != 0 {
        let mut body = vec![1];
        body.extend(catalog()?.privilege_buff.to_le_bytes());
        packets.push(packet(0, 474, body, false));
        runtime.privilege_buff_entry = 0;
    }
    packets.extend(location_packets(&character, &runtime));
    let state = character.state()?;
    if let Some(gauge) = crate::watcher_balance::read(&state) {
        packets.push(packet(0, 2086, gauge.to_le_bytes().to_vec(), false));
    }
    packets.push(packet(
        0,
        1734,
        reward_counts_body(snapshot, &character, context.now)?,
        false,
    ));
    packets.push(packet(
        0,
        345,
        STANDARD
            .decode(catalog()?.templates.get("ExitOp345").ok_or_else(invalid)?)
            .map_err(|_| invalid())?,
        false,
    ));
    let quests = NativeQuestCatalog::pinned()?;
    let source = if source_selected {
        character.clone()
    } else {
        crate::inventory::runtime_row(snapshot, &character, context.now)?
    };
    // MarkTutorialFinished preserves the session's original active list. Its
    // missing-field fallback may differ from the newly finished stored row.
    let mut active_row = source.clone();
    let mut active_state = active_row.state()?;
    active_state["accepted_quests"] = json!(runtime.accepted_quests);
    active_row.state_json = active_state.to_string();
    packets.push(packet(
        0,
        561,
        NativeQuestProgressView::new(
            &active_row,
            quests,
            NativeQuestProgressCatalog::pinned()?,
            context.now,
        )?
        .active561()?,
        false,
    ));
    packets.push(packet(0, 342, quests.completed342_body(&character)?, true));
    let events = BTreeSet::new();
    let environment = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    packets.push(packet(
        0,
        21,
        quests
            .entry_view(&source, &environment)?
            .available_quest21()
            .to_vec(),
        false,
    ));
    packets.push(packet(
        0,
        2,
        detailed_actor(&character, context.actor, true, context.now)?,
        false,
    ));
    runtime.need_town_avatar_resend = true;
    runtime.town_avatar_refresh_pending = true;
    packets.push(packet(1, 42, vec![1], false));
    Ok(TownExitPlan {
        character,
        runtime,
        packets,
    })
}

/// Original C31 one-shot detail after a genuine ordinary return. The caller
/// still runs the existing C31 handler; this never reads or changes a quest.
/// Use the already adopted same-owner snapshot, without an additional SQL
/// command or replacing the current row.
pub(crate) fn take_quest_accept_avatar_fallback(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &mut crate::room_loading::RoomRuntime,
    current_owner: bool,
    request_len: usize,
    now: i64,
    guild: (u32, u32),
) -> Result<Option<EntryPacket>, StoreError> {
    if !current_owner
        || request_len < 4
        || runtime.phase != "Town"
        || !runtime.need_town_avatar_resend
        || snapshot.account.id != row.account_id
        || snapshot.revision < 0
    {
        return Ok(None);
    }
    let physical = crate::selection_switch::source_selected_physical(snapshot, row)?;
    if !snapshot.characters.contains(&physical) {
        return Ok(None);
    }
    // The fixed source clears only this flag before building/sending N2.
    // The independent full 143/1715 readiness refresh remains pending even
    // if sending this detail fails.
    runtime.need_town_avatar_resend = false;
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
    let actor = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &snapshot.account.id,
            i32::from(row.id),
        )?,
        guild_id: guild.0,
        guild_group: guild.1,
    };
    Ok(Some(packet(
        0,
        2,
        detailed_actor(row, &actor, true, now)?,
        false,
    )))
}

/// Called after the ordinary command response, matching the source socket hook.
pub fn appearance_after_readiness(
    row: &CharacterRecord,
    opcode: u16,
    body: &[u8],
    context: &TownExitContext<'_, '_>,
) -> Result<TownExitPlan, StoreError> {
    let mut runtime = context.runtime.clone();
    let mut packets = Vec::new();
    let movement = runtime.need_town_avatar_resend
        && ((opcode == 35 && body.len() == 7) || (opcode == 623 && body.len() == 13));
    if (movement || matches!(opcode, 143 | 1715))
        && runtime.town_avatar_refresh_pending
        && context.selected
        && runtime.phase == "Town"
    {
        packets.push(packet(
            0,
            2,
            scene_actor(row, context.actor, context.now)?,
            false,
        ));
        packets.push(packet(
            0,
            2,
            detailed_actor(row, context.actor, true, context.now)?,
            false,
        ));
        packets.push(packet(
            0,
            13,
            crate::avatar_inventory::bag_body(row, context.now)?,
            false,
        ));
        let pets = read_pets(row)?;
        packets.push(packet(0, 105, pet_details_body(&pets)?, false));
        packets.push(packet(0, 13, pet_bag_body(&pets)?, false));
        let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, context.now)?;
        packets.push(packet(0, 13, worn, false));
        packets.push(packet(0, 14, weapon, false));
        runtime.town_avatar_refresh_pending = false;
        runtime.need_town_avatar_resend = false;
    }
    Ok(TownExitPlan {
        character: row.clone(),
        runtime,
        packets,
    })
}

#[cfg(test)]
mod quest_avatar_fallback_tests {
    use super::*;
    use crate::{room_loading::RoomRuntime, store::AccountRecord};

    #[test]
    fn original_c31_avatar_fallback_consumes_only_its_own_flag() {
        // Detached internal display fixture, never an accepted task,
        // new character, entry, item, or persisted state.
        let row = CharacterRecord {
            id: 1,
            account_id: "display-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level: 1,
            job: 0,
            state_json: json!({"equipment": [], "skills": [], "grow_type": 0}).to_string(),
            other: BTreeMap::new(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row.clone()],
        };
        let before = row.clone();
        let mut runtime = RoomRuntime {
            phase: "Town".into(),
            need_town_avatar_resend: true,
            town_avatar_refresh_pending: true,
            ..RoomRuntime::default()
        };
        let initial = runtime.clone();
        let now = 1_800_000_000;
        // The actual registered endpoint guard may fail even when the
        // cached numeric role and owner match (a replaced endpoint).
        let stale_same_numeric_endpoint_is_current = false;
        assert!(
            take_quest_accept_avatar_fallback(
                &snapshot,
                &row,
                &mut runtime,
                stale_same_numeric_endpoint_is_current,
                4,
                now,
                (0, 0),
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(runtime, initial);
        assert!(
            take_quest_accept_avatar_fallback(&snapshot, &row, &mut runtime, true, 3, now, (0, 0))
                .unwrap()
                .is_none()
        );
        let mut foreign = snapshot.clone();
        foreign.account.id = "different".into();
        assert!(
            take_quest_accept_avatar_fallback(&foreign, &row, &mut runtime, true, 4, now, (0, 0))
                .unwrap()
                .is_none()
        );
        assert_eq!(runtime, initial);
        let mut stale_row = row.clone();
        stale_row.name = "Older".into();
        assert!(
            take_quest_accept_avatar_fallback(
                &snapshot,
                &stale_row,
                &mut runtime,
                true,
                4,
                now,
                (0, 0),
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(runtime, initial);

        let detail =
            take_quest_accept_avatar_fallback(&snapshot, &row, &mut runtime, true, 4, now, (0, 0))
                .unwrap()
                .unwrap();
        let actor = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: "",
            adventure_level: 1,
            has_room: true,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        assert_eq!(
            (detail.class, detail.opcode, detail.compressed),
            (0, 2, false)
        );
        assert_eq!(
            detail.body,
            detailed_actor(&row, &actor, true, now).unwrap()
        );
        let mut expected = initial;
        expected.need_town_avatar_resend = false;
        assert_eq!(runtime, expected);
        assert!(
            take_quest_accept_avatar_fallback(&snapshot, &row, &mut runtime, true, 4, now, (0, 0))
                .unwrap()
                .is_none()
        );
        assert_eq!(runtime, expected);
        assert_eq!(row, before);
        assert_eq!(snapshot.characters, vec![before]);
        assert_eq!(snapshot.revision, 1);
        assert_eq!(snapshot.globals, json!({}));

        let view = runtime.exit_view();
        let ready = appearance_after_readiness(
            &row,
            143,
            &[],
            &TownExitContext {
                selected: true,
                current_owner: true,
                now,
                runtime: &view,
                actor: &actor,
            },
        )
        .unwrap();
        assert!(!ready.runtime.need_town_avatar_resend);
        assert!(!ready.runtime.town_avatar_refresh_pending);
        assert_eq!(
            ready
                .packets
                .iter()
                .filter(|packet| packet.class == 0 && packet.opcode == 2)
                .count(),
            2
        );
        assert_eq!(ready.character, row);
    }
}
