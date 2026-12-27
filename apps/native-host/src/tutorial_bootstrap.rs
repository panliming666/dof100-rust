//! Original tutorial route selection and C120 -> C16 entry planning.
use crate::{
    daily_fatigue::normalize_fatigue,
    entry_selection::ordinary_selection_bodies,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct TutorialRoute {
    pub job: u8,
    pub grow: u8,
    pub dungeon: u32,
    pub town: Vec<i32>,
    pub position: Vec<i32>,
    pub event_only: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Dungeon {
    dungeon: u32,
    first_map: u32,
    rooms: Vec<u32>,
    body28: String,
    #[serde(default)]
    on_entry_quests: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Map {
    map: u32,
    body29: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeTutorialCatalog {
    schema: u32,
    source_commit: String,
    routes: Vec<TutorialRoute>,
    templates: BTreeMap<String, String>,
    dungeons: Vec<Dungeon>,
    maps: Vec<Map>,
    map_seed: u32,
}
impl NativeTutorialCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<NativeTutorialCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let data: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/tutorial-entry-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if data.schema != 1
                || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || data.routes.len() != 18
                || data.dungeons.len() != 18
                || data.map_seed != 523124044
                || data
                    .dungeons
                    .iter()
                    .any(|d| !d.on_entry_quests.is_empty() || d.rooms.first() != Some(&d.first_map))
            {
                return Err(invalid());
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|e| *e)
    }
    pub fn metadata() -> Result<Value, StoreError> {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/tutorial-entry-catalog.json"
        ))
        .map_err(|_| invalid())
    }
    pub fn template(&self, name: &str) -> Result<Vec<u8>, StoreError> {
        STANDARD
            .decode(self.templates.get(name).ok_or_else(invalid)?)
            .map_err(|_| invalid())
    }
    pub fn route(&self, row: &CharacterRecord) -> Result<&TutorialRoute, StoreError> {
        let state = row.state()?;
        let mut grow = state
            .get("grow_type")
            .map_or(Some(0), Value::as_u64)
            .and_then(|v| u8::try_from(v).ok())
            .ok_or_else(invalid)?;
        if matches!(row.job, 9 | 10) && grow & 15 == 1 {
            grow &= 0xf0;
        }
        self.routes
            .iter()
            .find(|r| r.job == row.job && r.grow == grow & 15 && r.event_only)
            .or_else(|| {
                self.routes
                    .iter()
                    .find(|r| r.job == row.job && !r.event_only)
            })
            .ok_or_else(invalid)
    }
}
#[derive(Clone, Copy)]
pub struct TutorialLocation {
    pub town: u32,
    pub area: u32,
    pub x: i32,
    pub y: i32,
    pub direction: u8,
}
pub struct TutorialBootstrapContext<'a> {
    pub phase: &'a str,
    pub current_owner: bool,
    pub now: i64,
    pub location: TutorialLocation,
    pub region: u8,
    pub channel: u8,
    pub legacy_room: bool,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct TutorialRuntime {
    pub phase: &'static str,
    pub town: u32,
    pub area: u32,
    pub x: i32,
    pub y: i32,
    pub dir: u8,
    pub dungeon_id: u32,
    pub dungeon_difficulty: u8,
    pub map_id: u32,
    pub room: i32,
    pub pre_dungeon_town: u32,
    pub pre_dungeon_area: u32,
    pub pre_dungeon_x: i32,
    pub pre_dungeon_y: i32,
    pub pre_dungeon_dir: u8,
    pub pending_room: Option<[u32; 3]>,
    pub backpack_init_sent: bool,
}
pub struct TutorialBootstrapPlan {
    pub character: CharacterRecord,
    pub route: TutorialRoute,
    pub runtime: TutorialRuntime,
    pub before_profile: Vec<EntryPacket>,
    pub permission5: Vec<u8>,
    pub after_profile: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
/// Only called after the normal authenticated/current-owner dispatch boundary.
/// The complete dynamic dungeon profile belongs between before/after_profile.
pub fn plan_bootstrap(
    row: &CharacterRecord,
    context: &TutorialBootstrapContext<'_>,
) -> Result<Option<TutorialBootstrapPlan>, StoreError> {
    let state = row.state()?;
    if !context.current_owner
        || !matches!(context.phase, "Selected" | "Town")
        || state.get("tutorial_finished").and_then(Value::as_bool) == Some(true)
    {
        return Ok(None);
    }
    let catalog = NativeTutorialCatalog::pinned()?;
    let route = catalog.route(row)?.clone();
    let dungeon = catalog
        .dungeons
        .iter()
        .find(|d| d.dungeon == route.dungeon)
        .ok_or_else(invalid)?;
    let body28 = STANDARD.decode(&dungeon.body28).map_err(|_| invalid())?;
    let body29 = STANDARD
        .decode(
            &catalog
                .maps
                .iter()
                .find(|m| m.map == dungeon.first_map)
                .ok_or_else(invalid)?
                .body29,
        )
        .map_err(|_| invalid())?;
    if body29.len() < 23 {
        return Err(invalid());
    }
    // None of the pinned tutorial dungeons occurs in the original OnEntry
    // auto-mission definitions. PrepareQuestDungeon therefore only reconciles
    // the source daily/fatigue state; tutorial entry never debits fatigue.
    let mut character = row.clone();
    let normalized = normalize_fatigue(&state, context.now)?;
    if normalized != state {
        character.state_json = normalized.to_string();
    }
    let fatigue = ordinary_selection_bodies(&character, context.now, context.legacy_room)?
        .fatigue36
        .to_vec();
    let mut permission5 = catalog.template("DungeonOp5")?;
    if permission5.len() < 6 {
        return Err(invalid());
    }
    permission5[2..6].copy_from_slice(&route.dungeon.to_le_bytes());
    let party9 = vec![1, 0, 15, 39, 0, 0, context.region, context.channel, 0, 3, 0];
    let mut selected16 = vec![1, 3];
    selected16.extend(row.id.to_le_bytes());
    let before_profile = vec![
        packet(1, 15, vec![1, 1, 0]),
        packet(0, 27, vec![0; 47]),
        packet(0, 9, party9),
        packet(1, 16, selected16),
    ];
    let after_profile = vec![
        packet(0, 28, body28),
        packet(0, 29, body29.clone()),
        packet(0, 36, fatigue),
        packet(0, 120, catalog.template("TownOp120Noti")?),
    ];
    let location = context.location;
    let runtime = TutorialRuntime {
        phase: "DungeonSelect",
        town: location.town,
        area: location.area,
        x: location.x,
        y: location.y,
        dir: location.direction,
        dungeon_id: route.dungeon,
        dungeon_difficulty: 0,
        map_id: dungeon.first_map,
        room: 0,
        pre_dungeon_town: location.town,
        pre_dungeon_area: location.area,
        pre_dungeon_x: location.x,
        pre_dungeon_y: location.y,
        pre_dungeon_dir: location.direction,
        pending_room: (route.dungeon != 7115).then_some([
            u32::from(body29[0]),
            u32::from(body29[1]),
            dungeon.first_map,
        ]),
        backpack_init_sent: true,
    };
    Ok(Some(TutorialBootstrapPlan {
        character,
        route,
        runtime,
        before_profile,
        permission5,
        after_profile,
    }))
}
