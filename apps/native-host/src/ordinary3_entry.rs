//! Source C16 admission for ordinary dungeon 3 and its four original mazes.
use crate::{
    entry_actor::ActorContext,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Ordinary3Cell {
    pub id: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Ordinary3Layout {
    pub quest: u32,
    pub dungeon: u32,
    pub first: u32,
    pub boss: u32,
    pub target: u32,
    pub rooms: Vec<Ordinary3Cell>,
    pub maze: u8,
    pub secondary: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Map {
    map: u32,
    body29: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    dungeon: u32,
    #[serde(default)]
    map_seed: u32,
    entry_rule: Option<Value>,
    #[serde(default)]
    on_entry_candidates: Vec<u32>,
    #[serde(default)]
    door: Option<Value>,
    first_map: u32,
    rooms: Vec<u32>,
    layouts: Vec<Ordinary3Layout>,
    maps: Vec<Map>,
    body28: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    ordinary3: Entry,
    templates: BTreeMap<String, String>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/town-movement-catalog.json"
        ))
        .map_err(|_| invalid())?;
        let entry = &data.ordinary3;
        if data.schema != 1
            || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || entry.dungeon != 3
            || entry.map_seed != 523124044
            || entry.entry_rule.is_some()
            || !entry.on_entry_candidates.is_empty()
            || entry.layouts.len() != 4
            || entry.rooms.len() != 6
            || entry.first_map != 58548
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
fn entry(dungeon: u32) -> Result<&'static Entry, StoreError> {
    if dungeon == 3 {
        return Ok(&catalog()?.ordinary3);
    }
    let (index, route) = crate::ordinary_catalog::additional(dungeon).ok_or_else(invalid)?;
    static DATA: [OnceLock<Result<Entry, StoreError>>; crate::ordinary_catalog::ADDITIONAL_COUNT] =
        [const { OnceLock::new() }; crate::ordinary_catalog::ADDITIONAL_COUNT];
    DATA[index]
        .get_or_init(|| {
            let value: Entry = serde_json::from_slice(route.metadata).map_err(|_| invalid())?;
            if value.dungeon != dungeon
                || value.entry_rule.is_some()
                || !value.on_entry_candidates.is_empty()
                || value.rooms.is_empty()
                || value.first_map != value.rooms[0]
                || !value.door.as_ref().is_some_and(|door| {
                    door["Gate"] == 2
                        && door["StartCost"] == 1
                        && door["FixedDifficulty"] == 0
                        && door["Fatigue"] == 0
                        && door["Active"] == json!([])
                        && door["Finished"] == json!([])
                        && door["LockQuest"] == 0
                })
            {
                return Err(invalid());
            }
            Ok(value)
        })
        .as_ref()
        .map_err(|error| *error)
}
pub struct Ordinary3Context<'a, 'b> {
    pub selected: bool,
    pub current_owner: bool,
    pub now: i64,
    pub entered_ticks: i64,
    pub loopback: bool,
    pub runtime: &'a RoomRuntime,
    pub actor: &'a ActorContext<'b>,
}
pub struct Ordinary3Plan {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub admitted: bool,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(packets: &mut Vec<EntryPacket>, text: &str) -> Result<(), StoreError> {
    let bytes = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text(text)
        .map_err(|_| invalid())?;
    if bytes.len() > 1000 {
        return Err(invalid());
    }
    for kind in [2, 3] {
        let mut body = vec![kind];
        body.extend((bytes.len() as u32).to_le_bytes());
        body.extend(&bytes);
        packets.push(packet(0, 488, body));
    }
    Ok(())
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Clear {
    quest: u32,
    sub_type: i32,
    required: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Steps {
    clears: Vec<Clear>,
}
fn steps() -> Result<&'static Steps, StoreError> {
    static DATA: OnceLock<Result<Steps, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-catalog.json"
        ))
        .map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|error| *error)
}
fn choose(row: &CharacterRecord, accepted: &[u32]) -> Result<Option<Ordinary3Layout>, StoreError> {
    let source = catalog()?;
    let state = row.state()?;
    let completed = crate::quests::ids(&state, "completed_quests")?
        .into_iter()
        .collect::<BTreeSet<_>>();
    let active = accepted.iter().copied().collect::<BTreeSet<_>>();
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let effective = quests.effective_completed(row)?.into_iter().collect();
    let mut layouts = source.ordinary3.layouts.iter().collect::<Vec<_>>();
    layouts.sort_by_key(|layout| layout.secondary);
    for layout in layouts {
        if completed.contains(&layout.quest) {
            continue;
        }
        let parent = steps()?
            .clears
            .iter()
            .rev()
            .find(|clear| clear.required.contains(&layout.quest));
        let allowed = parent.is_none_or(|parent| {
            !completed.contains(&parent.quest)
                && active.contains(&parent.quest)
                && (parent.sub_type != 2
                    || parent.required.iter().find(|id| !completed.contains(*id))
                        == Some(&layout.quest))
        });
        if allowed
            && (active.contains(&layout.quest)
                || parent.is_some_and(|parent| active.contains(&parent.quest)))
            && quests.character_eligible_state(row, &state, layout.quest, accepted, &effective)?
        {
            return Ok(Some(layout.clone()));
        }
    }
    Ok(None)
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PetForm {
    egg: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PetForms {
    pet_forms: BTreeMap<u32, PetForm>,
}
pub(crate) fn pet_serial(row: &CharacterRecord) -> Result<u32, StoreError> {
    let pets = crate::pet_inventory::read_pets(row)?;
    let mut equipped = pets.iter().filter(|pet| pet.slot == 1000);
    let Some(pet) = equipped.next() else {
        return Ok(0);
    };
    if equipped.next().is_some() {
        return Err(invalid());
    }
    static DATA: OnceLock<Result<PetForms, StoreError>> = OnceLock::new();
    let forms = DATA
        .get_or_init(|| {
            serde_json::from_slice(include_bytes!(
                "../resources/native-entry/quest-progress.json"
            ))
            .map_err(|_| invalid())
        })
        .as_ref()
        .map_err(|error| *error)?;
    Ok(
        if forms.pet_forms.get(&pet.item).is_some_and(|form| form.egg) {
            0
        } else {
            pet.serial
        },
    )
}
fn finish(
    row: CharacterRecord,
    runtime: RoomRuntime,
    packets: Vec<EntryPacket>,
    admitted: bool,
) -> Ordinary3Plan {
    Ordinary3Plan {
        character: row,
        runtime,
        packets,
        admitted,
    }
}
/// A real CommitCharacterState rejection leaves the source's selected row
/// untouched, but keeps the already assigned destination and return point.
pub fn save_failed(
    row: &CharacterRecord,
    before: &RoomRuntime,
) -> Result<Ordinary3Plan, StoreError> {
    save_failed_for(row, before, 3)
}
pub fn save_failed_for(
    row: &CharacterRecord,
    before: &RoomRuntime,
    dungeon: u32,
) -> Result<Ordinary3Plan, StoreError> {
    let mut runtime = before.clone();
    runtime.dungeon_id = dungeon;
    runtime.dungeon_difficulty = 0;
    runtime.in_login_room = false;
    runtime.pre_dungeon_town = runtime.town;
    runtime.pre_dungeon_area = runtime.area;
    runtime.pre_dungeon_x = runtime.x;
    runtime.pre_dungeon_y = runtime.y;
    runtime.pre_dungeon_dir = runtime.dir;
    let mut packets = vec![packet(1, 16, vec![0, 20, 0])];
    feedback(
        &mut packets,
        "本次入场未能保存，疲劳和任务进度已保留，请重新选图。",
    )?;
    Ok(finish(row.clone(), runtime, packets, false))
}
pub(crate) fn minimum_level(dungeon: u32) -> Result<u8, StoreError> {
    if dungeon == 3 {
        return Ok(1);
    }
    Ok(entry(dungeon)?
        .door
        .as_ref()
        .and_then(|door| door["Level"].as_u64())
        .ok_or_else(invalid)? as u8)
}

pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3Context<'_, '_>,
) -> Result<Ordinary3Plan, StoreError> {
    let mut runtime = context.runtime.clone();
    let mut packets = Vec::new();
    if context.selected && !context.current_owner {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if body.len() < 5 || body[4] > 4 {
        packets.push(packet(1, 16, vec![0, 0, 0]));
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    let dungeon = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    if !crate::ordinary_catalog::native_ordinary(dungeon) {
        return Err(invalid());
    }
    if context.selected
        && matches!(runtime.phase.as_str(), "Selected" | "TutorialPreview")
        && row
            .state()?
            .get("tutorial_finished")
            .and_then(Value::as_bool)
            != Some(true)
    {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if runtime.phase != "Town" {
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if !context.selected {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let entry = entry(dungeon)?;
    let minimum = minimum_level(dungeon)?;
    let reason = if runtime.town != 38 || runtime.area != 2 {
        Some("入场 · 请从任务指引所示的区域入口重新选择地下城。".to_owned())
    } else if row.level < minimum {
        Some(format!("入场 · 需要 {minimum} 级，当前 {} 级。", row.level))
    } else {
        None
    };
    if let Some(reason) = reason {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        feedback(&mut packets, &reason)?;
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if dungeon != 3
        && (!runtime.accepted_quests.is_empty()
            || !crate::quests::accepted_ids(&row.state()?)?.is_empty())
    {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    let data = catalog()?;
    runtime.dungeon_id = dungeon;
    runtime.dungeon_difficulty = 0;
    runtime.in_login_room = false;
    runtime.pre_dungeon_town = runtime.town;
    runtime.pre_dungeon_area = runtime.area;
    runtime.pre_dungeon_x = runtime.x;
    runtime.pre_dungeon_y = runtime.y;
    runtime.pre_dungeon_dir = runtime.dir;
    let mut state = crate::daily_fatigue::normalize_fatigue(&row.state()?, context.now)?;
    let number = |value: Option<&Value>, default: i32| {
        value
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
            .unwrap_or(default)
    };
    let raw_limit = number(state.get("fatigue_limit"), 156);
    let readable = state
        .get("fatigue")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .map_or(156, |value| value.clamp(0, raw_limit.max(0)));
    if readable <= 0 {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        feedback(&mut packets, "疲劳值已耗尽，请恢复疲劳后再进入地下城。")?;
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    let limit = raw_limit.clamp(0, 65535);
    let current = number(state.get("fatigue"), limit).clamp(0, limit);
    let remaining = current.saturating_sub(1).max(0);
    state["fatigue"] = json!(remaining);
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    let projected = crate::inventory::runtime_row(snapshot, &candidate, context.now)?;
    let counts = &snapshot.globals["AccountFixedMaterials"][row.account_id.as_str()]["Counts"];
    let before = if counts.as_array().is_some_and(|counts| {
        counts
            .iter()
            .any(|count| count.as_i64().is_some_and(|count| count > 0))
    }) {
        crate::inventory::runtime_row(snapshot, row, context.now)?
    } else {
        row.clone()
    };
    let pruned = crate::skill_switch_projection::prune_missing_on_commit(
        &before,
        &projected.state()?,
        context.now,
    )?;
    if let Some(value) = pruned.get("skill_switch_cn") {
        state["skill_switch_cn"] = value.clone();
    } else {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("skill_switch_cn");
    }
    let mut character = row.clone();
    character.state_json = state.to_string();
    let accepted = crate::quests::accepted_ids(&state)?;
    let changed = accepted != runtime.accepted_quests;
    runtime.accepted_quests = accepted.clone();
    let route = if dungeon == 3 {
        choose(&character, &accepted)?
    } else {
        None
    };
    runtime.siroco_chain_quest = route.as_ref().map_or(0, |route| route.quest);
    runtime.active_dungeon_route = route
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .map_err(|_| invalid())?;
    runtime.map_id = route.as_ref().map_or(entry.first_map, |route| route.first);
    runtime.room = route
        .as_ref()
        .filter(|route| route.quest > 0)
        .and_then(|route| {
            route
                .rooms
                .iter()
                .position(|room| room.id == runtime.map_id)
        })
        .map_or(0, |index| index as i32);
    runtime.ground_drops.clear();
    runtime.player_dead = false;
    runtime.kills = 0;
    runtime.op43_count = 0;
    runtime.picked_drops.clear();
    runtime.room_kills.clear();
    runtime.killed_by_map.clear();
    runtime.destroyed_quest_objects.clear();
    runtime.loaded_rooms.clear();
    runtime.pending_room = None;
    runtime.pending_story_object = None;
    runtime.settlement_started = false;
    runtime.settlement_published = false;
    runtime.cards = crate::ordinary3_settlement::OrdinaryCardState::default();
    runtime.entry_pet_serial = pet_serial(&character)?;
    // DispatchTestSerializedAsync observes actual fatigue after C16's core.
    // This ledger is independent of having a pet or a material-run reward.
    let paid = readable.saturating_sub(remaining).max(0);
    runtime.material_run_paid = paid > 0;
    runtime.pet_fatigue_paid = if runtime.entry_pet_serial != 0 {
        paid
    } else {
        0
    };
    runtime.dungeon_entered_at_ticks = context.entered_ticks;
    runtime.op31_sent = false;
    runtime.special_peer_ready_map = 0;
    runtime.special_peer_published_map = 0;
    runtime.phase = "DungeonSelect".to_owned();
    let mut reply = vec![1, 3];
    reply.extend(row.id.to_le_bytes());
    packets.push(packet(
        0,
        9,
        vec![
            1,
            0,
            15,
            39,
            0,
            0,
            context.actor.region,
            context.actor.channel,
            0,
            3,
            0,
        ],
    ));
    packets.push(packet(1, 16, reply));
    if changed {
        let quests = crate::quests::NativeQuestCatalog::pinned()?;
        let source = crate::inventory::runtime_row(snapshot, &character, context.now)?;
        packets.push(packet(
            0,
            561,
            crate::quest_progress::NativeQuestProgressView::new(
                &source,
                quests,
                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                context.now,
            )?
            .active561()?,
        ));
    }
    let permission = STANDARD
        .decode(data.templates.get("DungeonOp5").ok_or_else(invalid)?)
        .map_err(|_| invalid())?;
    packets.extend(crate::dungeon_entry::profile(
        snapshot,
        &character,
        context.actor,
        context.now,
        dungeon,
        permission,
    )?);
    let mut info = STANDARD.decode(&entry.body28).map_err(|_| invalid())?;
    if info.len() < 10 {
        return Err(invalid());
    }
    if let Some(route) = &route {
        info[7] = if route.maze != 255 {
            route.maze
        } else {
            u8::try_from(
                data.ordinary3
                    .layouts
                    .iter()
                    .position(|layout| layout.quest == route.quest)
                    .ok_or_else(invalid)?,
            )
            .map_err(|_| invalid())?
        };
        let boss = route
            .rooms
            .iter()
            .find(|room| room.id == route.boss)
            .ok_or_else(invalid)?;
        info[8] = boss.x;
        info[9] = boss.y;
    }
    let map = entry
        .maps
        .iter()
        .find(|map| map.map == runtime.map_id)
        .ok_or_else(invalid)?;
    let map = STANDARD.decode(&map.body29).map_err(|_| invalid())?;
    if map.len() < 23 {
        return Err(invalid());
    }
    runtime.pending_room = Some([u32::from(map[0]), u32::from(map[1]), runtime.map_id]);
    if context.loopback {
        runtime.room_load = true;
    }
    runtime.backpack_init_sent = true;
    packets.push(packet(0, 28, info));
    packets.push(packet(0, 29, map));
    let fatigue = (limit - remaining) as u16;
    let mut fatigue_body = fatigue.to_le_bytes().to_vec();
    fatigue_body.extend((limit as u16).to_le_bytes());
    fatigue_body.extend([0; 6]);
    packets.push(packet(0, 36, fatigue_body));
    packets.push(packet(
        0,
        120,
        crate::entry_static::TownLiteral::N120.body().to_vec(),
    ));
    Ok(finish(character, runtime, packets, true))
}
