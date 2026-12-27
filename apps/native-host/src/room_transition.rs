//! C45 for the eighteen native tutorials, including the distinct 7115 route.
use crate::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RoomTransitionRuntime {
    pub phase: String,
    pub dungeon_id: u32,
    pub dungeon_difficulty: u8,
    pub map_id: u32,
    pub room: i32,
    pub room_kills: BTreeSet<u32>,
    pub killed_by_map: BTreeMap<u32, BTreeSet<u32>>,
    /// [X,Y,Map], sorted by cell; source dictionary insertion order is inert.
    pub loaded_rooms: Vec<[u32; 3]>,
    pub pending_room: Option<[u32; 3]>,
    pub special_peer_ready_map: u32,
    pub special_peer_published_map: u32,
    pub settlement_started: bool,
    pub player_dead: bool,
}
pub struct RoomTransitionContext<'a> {
    pub selected: bool,
    pub current_owner: bool,
    pub now: i64,
    pub runtime: &'a RoomTransitionRuntime,
}
pub struct RoomTransitionPlan {
    pub character: CharacterRecord,
    pub runtime: RoomTransitionRuntime,
    pub packets: Vec<EntryPacket>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Templates {
    schema: u8,
    source_commit: String,
    map_seed: u32,
    templates: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Layout {
    id: u32,
    rooms: Vec<Cell>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Cell {
    id: u32,
    x: u8,
    y: u8,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Map {
    map: u32,
    body29: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    layouts: Vec<Layout>,
    maps: Vec<Map>,
}
struct Data {
    templates: Templates,
    catalog: Catalog,
}
fn data() -> Result<&'static Data, StoreError> {
    static DATA: OnceLock<Result<Data, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let templates: Templates = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/tutorial-room-transition.json"
        ))
        .map_err(|_| invalid())?;
        let catalog: Catalog =
            serde_json::from_value(crate::tutorial_bootstrap::NativeTutorialCatalog::metadata()?)
                .map_err(|_| invalid())?;
        if templates.schema != 1
            || templates.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || templates.map_seed != 523124044
            || templates.templates.len() != 3
            || catalog.layouts.len() != 18
            || catalog.maps.len() != 85
        {
            return Err(invalid());
        }
        Ok(Data { templates, catalog })
    })
    .as_ref()
    .map_err(|error| *error)
}
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/tutorial-room-transition.json"
    ))
    .map_err(|_| invalid())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn fatigue36(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let int = |value: Option<&Value>, fallback: i32| {
        value
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(fallback)
    };
    let limit = int(state.get("fatigue_limit"), 156);
    let remaining = crate::daily_fatigue::normalize_fatigue(&state, now)
        .ok()
        .and_then(|state| {
            state
                .get("fatigue")
                .and_then(Value::as_i64)
                .and_then(|value| i32::try_from(value).ok())
        })
        .map_or(156, |value| value.clamp(0, limit.max(0)));
    let mut body = Vec::with_capacity(10);
    body.extend((limit.wrapping_sub(remaining) as u16).to_le_bytes());
    body.extend((limit as u16).to_le_bytes());
    body.extend([0; 6]);
    Ok(body)
}
/// Exclusion retains original actor placement ordinals and every other byte.
pub fn filtered_map29(map: u32, killed: &BTreeSet<u32>) -> Result<Vec<u8>, StoreError> {
    let map = data()?
        .catalog
        .maps
        .iter()
        .find(|entry| entry.map == map)
        .ok_or_else(invalid)?;
    let bytes = STANDARD.decode(&map.body29).map_err(|_| invalid())?;
    if bytes.len() < 23 || bytes.len() != 23 + 22 * usize::from(bytes[18]) {
        return Err(invalid());
    }
    let mut result = bytes[..19].to_vec();
    let mut count = 0u8;
    for actor in bytes[19..bytes.len() - 4].chunks_exact(22) {
        let id = u32::from(u16::from_le_bytes([actor[6], actor[7]]));
        if !killed.contains(&id) {
            result.extend(actor);
            count = count.checked_add(1).ok_or_else(invalid)?;
        }
    }
    result[18] = count;
    result.extend(&bytes[bytes.len() - 4..]);
    Ok(result)
}
/// TutorialCatalog.IsTutorial excludes all these routes from the ordinary
/// adjacency/cleared-room gate. In particular same-cell moves and moving while
/// dead/settling retain the original tutorial dispatcher behavior.
pub fn plan(
    row: &CharacterRecord,
    body: &[u8],
    context: &RoomTransitionContext<'_>,
) -> Result<RoomTransitionPlan, StoreError> {
    let mut runtime = context.runtime.clone();
    let mut packets = Vec::new();
    if !context.selected
        || !context.current_owner
        || runtime.phase != "Dungeon"
        || runtime.dungeon_id == 0
        || runtime.map_id == 0
    {
        packets.push(packet(1, 45, vec![0, 20, 0]));
        return Ok(RoomTransitionPlan {
            character: row.clone(),
            runtime,
            packets,
        });
    }
    let source = data()?;
    let layout = source
        .catalog
        .layouts
        .iter()
        .find(|layout| layout.id == runtime.dungeon_id)
        .ok_or_else(invalid)?;
    if body.len() < 2 {
        return Ok(RoomTransitionPlan {
            character: row.clone(),
            runtime,
            packets,
        });
    }
    let mut room29;
    if runtime.dungeon_id == 7115 {
        let name = match body[0] {
            1 => "DungeonRoom2_Op29",
            2 => "DungeonRoom3_Op29",
            3 => "DungeonRoom4_Op29",
            _ => {
                return Ok(RoomTransitionPlan {
                    character: row.clone(),
                    runtime,
                    packets,
                });
            }
        };
        room29 = STANDARD
            .decode(source.templates.templates.get(name).ok_or_else(invalid)?)
            .map_err(|_| invalid())?;
        runtime.room = i32::from(body[0]);
        runtime.map_id = 53127 + u32::from(body[0]);
    } else {
        let Some((index, target)) = layout
            .rooms
            .iter()
            .enumerate()
            .find(|(_, cell)| cell.x == body[0] && cell.y == body[1])
        else {
            return Ok(RoomTransitionPlan {
                character: row.clone(),
                runtime,
                packets,
            });
        };
        runtime.map_id = target.id;
        runtime.room = i32::try_from(index).map_err(|_| invalid())?;
        let empty = BTreeSet::new();
        let killed = runtime.killed_by_map.get(&target.id).unwrap_or(&empty);
        room29 = filtered_map29(target.id, killed)?;
    }
    runtime.room_kills.clear();
    runtime.special_peer_ready_map = 0;
    runtime.special_peer_published_map = 0;
    // RoomVisitPacket always clears the previous pending confirmation, even
    // when 7115 bypasses its cached-cell projection.
    runtime.pending_room = None;
    if runtime.dungeon_id != 7115
        && room29.len() >= 23
        && room29[13] == 1
        && room29[2] == 0
        && u32::from_le_bytes(room29[14..18].try_into().map_err(|_| invalid())?) == runtime.map_id
    {
        let (x, y) = (u32::from(room29[0]), u32::from(room29[1]));
        if runtime
            .loaded_rooms
            .iter()
            .any(|cell| *cell == [x, y, runtime.map_id])
        {
            let mut revisit = room29[..13].to_vec();
            revisit.extend([0, 0, 255]);
            room29 = revisit;
        } else {
            runtime.pending_room = Some([x, y, runtime.map_id]);
        }
    }
    packets.push(packet(1, 45, vec![1]));
    packets.push(packet(0, 29, room29));
    packets.push(packet(0, 36, fatigue36(row, context.now)?));
    Ok(RoomTransitionPlan {
        character: row.clone(),
        runtime,
        packets,
    })
}
