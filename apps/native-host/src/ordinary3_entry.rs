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
struct DifficultyBody {
    difficulty: u8,
    body28: String,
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
    #[serde(default)]
    gate: Option<Value>,
    #[serde(default)]
    origin_town: Option<u32>,
    #[serde(default)]
    origin_area: Option<u32>,
    #[serde(default)]
    cost: Option<[i64; 2]>,
    #[serde(default)]
    difficulty_bodies: Vec<DifficultyBody>,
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
            if let Some(layout) = crate::ordinary_catalog::hunt_layout(dungeon) {
                let door = value.door.as_ref().ok_or_else(invalid)?;
                let gate = value.gate.as_ref().ok_or_else(invalid)?;
                let (cost, fatigue, level, finished) = if dungeon == 61086 {
                    (Some([3341, 50]), 0, 86, 0)
                } else {
                    (Some([3341, 8]), 4, 85, 3757)
                };
                if value.dungeon != dungeon
                    || value.first_map != layout.first_map
                    || !value
                        .rooms
                        .iter()
                        .copied()
                        .eq(layout.rooms.iter().map(|r| r.map))
                    || !value
                        .maps
                        .iter()
                        .map(|r| r.map)
                        .eq(value.rooms.iter().copied())
                    || value.origin_town != Some(20)
                    || value.origin_area != Some(2)
                    || value.cost != cost
                    || gate["Id"] != 28
                    || gate["Finished"] != finished
                    || door["Gate"] != 28
                    || door["StartCost"] != fatigue
                    || door["Fatigue"] != fatigue
                    || door["Level"] != level
                    || door["Party"] != 0
                    || door["DifficultyMask"] != 31
                    || door["FixedDifficulty"] != 2
                {
                    return Err(invalid());
                }
                return Ok(value);
            }
            // West Coast has two towers. Only 10 is the permanent one,
            // 11 remains available solely through the live quest route.
            if crate::ordinary_catalog::sky_castle(dungeon) {
                let door = value.door.as_ref().ok_or_else(invalid)?;
                let gate = value.gate.as_ref().ok_or_else(invalid)?;
                if value.dungeon != dungeon
                    || value.entry_rule.is_some()
                    || !value.on_entry_candidates.is_empty()
                    || value.rooms.first() != Some(&value.first_map)
                    || value.origin_town != Some(40)
                    || value.origin_area != Some(7)
                    || gate["Id"] != 185
                    || gate["Level"] != 17
                    || gate["Finished"] != 3161
                    || door["Gate"] != 185
                    || door["StartCost"] != 1
                    || door["Party"] != 0
                    || door["Fatigue"] != 0
                    || door["DifficultyMask"] != 3
                    || door["FixedDifficulty"] != -1
                    || door["Active"] != json!([])
                    || door["Finished"] != json!([3167])
                    || door["LockQuest"] != 0
                    || value.difficulty_bodies.len() != 2
                    || value.difficulty_bodies[0].difficulty != 0
                    || value.difficulty_bodies[1].difficulty != 1
                    || value.difficulty_bodies[0].body28 != value.body28
                {
                    return Err(invalid());
                }
                return Ok(value);
            }
            if value.dungeon != dungeon
                || value.entry_rule.is_some()
                || !value.on_entry_candidates.is_empty()
                || value.rooms.is_empty()
                || value.first_map != value.rooms[0]
                || !value.door.as_ref().is_some_and(|door| {
                    door["StartCost"] == 1
                        && door["Party"] == 0
                        && door["Fatigue"] == 0
                        && door["DifficultyMask"] == 31
                        && door["Active"] == json!([])
                        && door["Finished"] == json!([])
                        && door["LockQuest"] == 0
                        && if let Some(district) = crate::ordinary_catalog::district(dungeon) {
                            door["Gate"] == district.gate
                                && door["FixedDifficulty"] == -1
                                && value.origin_town == Some(district.town)
                                && value.origin_area == Some(2)
                                && value.gate.as_ref().is_some_and(|gate| {
                                    gate["Id"] == district.gate
                                        && gate["Level"] == district.minimum
                                        && gate["Finished"] == district.finished
                                        && gate["Alternative"] == 0
                                })
                                && value.difficulty_bodies.len() == 5
                                && value
                                    .difficulty_bodies
                                    .iter()
                                    .enumerate()
                                    .all(|(index, body)| usize::from(body.difficulty) == index)
                                && value.difficulty_bodies[0].body28 == value.body28
                        } else {
                            door["Gate"] == 2 && door["FixedDifficulty"] == 0
                        }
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
pub(crate) fn feedback(packets: &mut Vec<EntryPacket>, text: &str) -> Result<(), StoreError> {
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
    save_failed_for_request(row, before, dungeon, 0)
}

pub(crate) fn save_failed_for_request(
    row: &CharacterRecord,
    before: &RoomRuntime,
    dungeon: u32,
    requested_difficulty: u8,
) -> Result<Ordinary3Plan, StoreError> {
    let mut runtime = before.clone();
    runtime.dungeon_id = dungeon;
    runtime.dungeon_difficulty = selected_difficulty(dungeon, requested_difficulty)?;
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
    let info = entry(dungeon)?;
    if crate::campaign86::t_profile() && crate::ordinary_catalog::anton_hunt(dungeon) {
        return Ok(86);
    }
    let door_level = info
        .door
        .as_ref()
        .and_then(|door| door["Level"].as_u64())
        .ok_or_else(invalid)?;
    let gate_level = info
        .gate
        .as_ref()
        .and_then(|gate| gate["Level"].as_u64())
        .unwrap_or(0);
    u8::try_from(door_level.max(gate_level)).map_err(|_| invalid())
}

fn selected_difficulty(dungeon: u32, requested: u8) -> Result<u8, StoreError> {
    if requested > 4 {
        return Err(invalid());
    }
    if crate::ordinary_catalog::hunt_layout(dungeon).is_some() {
        return Ok(2);
    }
    if !entry(dungeon)?.difficulty_bodies.is_empty() {
        let mask = entry(dungeon)?
            .door
            .as_ref()
            .and_then(|door| door["DifficultyMask"].as_u64())
            .ok_or_else(invalid)?;
        if mask & (1u64 << requested) == 0 {
            return Err(invalid());
        }
        Ok(requested)
    } else {
        Ok(0)
    }
}

fn admission_feedback(
    dungeon: u32,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    requested: u8,
) -> Result<Option<String>, StoreError> {
    let data = entry(dungeon)?;
    let town = data.origin_town.unwrap_or(38);
    let area = data.origin_area.unwrap_or(2);
    if runtime.town != town || runtime.area != area {
        return Ok(Some(
            "入场 · 请从任务指引所示的区域入口重新选择地下城。".to_owned(),
        ));
    }
    let minimum = minimum_level(dungeon)?;
    if row.level < minimum {
        return Ok(Some(format!(
            "入场 · 需要 {minimum} 级，当前 {} 级。",
            row.level
        )));
    }
    if selected_difficulty(dungeon, requested).is_err() {
        return Ok(Some("入场 · 请按当前剧情可选的难度重新选图。".to_owned()));
    }
    if dungeon != 61086
        && crate::ordinary_catalog::anton_hunt(dungeon)
        && !crate::quests::NativeQuestCatalog::pinned()?
            .effective_completed(row)?
            .contains(&3757)
    {
        return Ok(Some(
            "安徒恩 · 请先完成通往苍穹贵族号的主线任务。".to_owned(),
        ));
    }
    if crate::ordinary_catalog::sky_castle(dungeon) {
        let done = crate::quests::NativeQuestCatalog::pinned()?.effective_completed(row)?;
        if !done.contains(&3161) || !done.contains(&3167) {
            return Ok(Some(
                "天空之城 · 请先完成进入天空之城的主线任务。".to_owned(),
            ));
        }
    }
    if let Some(district) = crate::ordinary_catalog::district(dungeon)
        && !crate::quests::NativeQuestCatalog::pinned()?
            .effective_completed(row)?
            .contains(&district.finished)
    {
        return Ok(Some(format!(
            "入场 · 请先完成「{}」。",
            district.finished_name
        )));
    }
    Ok(None)
}

/// Stage the entrance debit on the candidate character so an admission
/// failure (including partial payment across stacks) leaves both ledgers intact.
fn hunt_payment(
    state: &Value,
    now: i64,
    [item, mut needed]: [i64; 2],
) -> Result<Option<Value>, StoreError> {
    let mut inventory = crate::period_inventory::effective_inventory(state, now);
    inventory.sort_by_key(|stack| stack.0);
    if inventory.windows(2).any(|w| w[0].0 == w[1].0) {
        return Ok(None);
    }
    let mut next = state.clone();
    for (slot, id, count) in &mut inventory {
        if *id != item
            || *count <= 0
            || !crate::terranium_sale::material_slot(state, *slot)
            || crate::terranium_sale::locked_for_craft(state, *slot)
        {
            continue;
        }
        let taken = needed.min(*count);
        *count -= taken;
        needed -= taken;
        if *count == 0
            && !crate::tutorial_flags::clear_position(&mut next, state, *slot, false, now)
        {
            return Ok(None);
        }
        if needed == 0 {
            break;
        }
    }
    if needed != 0 {
        return Ok(None);
    }
    inventory.retain(|stack| stack.2 != 0);
    crate::period_inventory::write_remaining_inventory(&next, &inventory, now).map(Some)
}

fn base_quest_scope(
    dungeon: u32,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
) -> Result<bool, StoreError> {
    if dungeon == 3 {
        return Ok(true);
    }
    Ok(
        crate::ordinary3_combat::ordinary_quest_scope(dungeon, &runtime.accepted_quests)
            && crate::ordinary3_combat::ordinary_quest_scope(
                dungeon,
                &crate::quests::accepted_ids(&row.state()?)?,
            ),
    )
}

/// The source remembers the valid gate before the independent fatigue debit.
/// Unsupported story/party variants must not be treated as an ordinary base
/// admission or update the retained public location.
pub(crate) fn remember_admitted(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    dungeon: u32,
    requested: u8,
) -> Result<bool, StoreError> {
    Ok(runtime.phase == "Town"
        && admission_feedback(dungeon, row, runtime, requested)?.is_none()
        && base_quest_scope(dungeon, row, runtime)?)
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
    let story = crate::campaign86::requested(row, &runtime, dungeon)?;
    if !story && !crate::ordinary_catalog::native_ordinary(dungeon) {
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
    let campaign = if story {
        crate::campaign86::configured()?
            .ok_or_else(invalid)?
            .select(row, runtime.town, runtime.area, dungeon, body[4])?
            .filter(|(l, _)| {
                crate::campaign86::Campaign::handles_job(l.quest, row.job)
                    && runtime.accepted_quests.contains(&l.quest)
                    && context.actor.guild_id == 0
                    && context.actor.guild_group == 0
                    && snapshot
                        .globals
                        .get("DevilServices")
                        .and_then(|v| v.get(&row.account_id))
                        .is_none_or(Value::is_null)
            })
    } else {
        None
    };
    if let Some((layout, _)) = campaign
        && layout.quest <= 3150
    {
        let state = row.state()?;
        let accepted = crate::quests::accepted_ids(&state)?;
        let done = crate::quests::ids(&state, "completed_quests")?
            .into_iter()
            .collect();
        let next =
            crate::quests::NativeQuestCatalog::pinned()?.next_accept_step(layout.quest, &done);
        if !crate::quests::starter_history(row, layout.quest)?
            || next.is_some_and(|step| {
                !accepted.contains(&step) || !runtime.accepted_quests.contains(&step)
            })
        {
            packets.push(packet(1, 16, vec![0, 20, 0]));
            return Ok(finish(row.clone(), runtime, packets, false));
        }
    }
    if !story && let Some(reason) = admission_feedback(dungeon, row, &runtime, body[4])? {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        feedback(&mut packets, &reason)?;
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if !story
        && let Some((reason, info)) =
            crate::ordinary_catalog::anton_progress::blocked(row, dungeon, context.now)?
    {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        packets.push(packet(0, 589, info));
        feedback(&mut packets, &reason)?;
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    let story3147 = !story && crate::story3147_entry::requested(row, &runtime, dungeon)?;
    let story3148 = !story && crate::story3148_entry::requested(row, &runtime, dungeon)?;
    let story3149 = !story && crate::story3149_entry::requested(row, &runtime, dungeon)?;
    let story3150 = !story && crate::story3150_entry::requested(row, &runtime, dungeon)?;
    let story3151 = !story && crate::story3151_entry::requested(row, &runtime, dungeon)?;
    let supported = if story {
        campaign.is_some()
    } else if story3151 {
        context.actor.guild_id == 0
            && context.actor.guild_group == 0
            && crate::story3151_entry::preflight(
                snapshot,
                row,
                &runtime,
                context.current_owner,
                body[4],
                context.now,
                context.entered_ticks,
            )?
            .is_some()
    } else if story3150 {
        context.actor.guild_id == 0
            && context.actor.guild_group == 0
            && crate::story3150_entry::preflight(
                snapshot,
                row,
                &runtime,
                context.current_owner,
                body[4],
                context.now,
                context.entered_ticks,
            )?
            .is_some()
    } else if story3149 {
        context.actor.guild_id == 0
            && context.actor.guild_group == 0
            && crate::story3149_entry::preflight(
                snapshot,
                row,
                &runtime,
                context.current_owner,
                body[4],
                context.now,
                context.entered_ticks,
            )?
            .is_some()
    } else if story3148 {
        context.actor.guild_id == 0
            && context.actor.guild_group == 0
            && crate::story3148_entry::preflight(
                snapshot,
                row,
                &runtime,
                context.current_owner,
                body[4],
                context.now,
                context.entered_ticks,
            )?
            .is_some()
    } else if story3147 {
        context.actor.guild_id == 0
            && context.actor.guild_group == 0
            && crate::story3147_entry::preflight(
                snapshot,
                row,
                &runtime,
                context.current_owner,
                body[4],
                context.now,
                context.entered_ticks,
            )?
            .is_some()
    } else {
        base_quest_scope(dungeon, row, &runtime)?
    };
    if !supported {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        if crate::ordinary_catalog::district(dungeon).is_some() {
            feedback(&mut packets, "入场 · 当前任务路线尚未支持。")?;
        }
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if story && !crate::pet_growth_ordinary::can_settle_story(snapshot, row)? {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        feedback(
            &mut packets,
            "当前宠物或宠物装备暂不支持剧情结算，请先卸下宠物再进入。疲劳值未扣除。",
        )?;
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    let data = catalog()?;
    runtime.dungeon_id = dungeon;
    runtime.campaign86 = story;
    runtime.campaign_handin = None;
    runtime.dungeon_difficulty = if let Some((_, d)) = campaign {
        d
    } else {
        selected_difficulty(dungeon, body[4])?
    };
    runtime.in_login_room = false;
    runtime.pre_dungeon_town = runtime.town;
    runtime.pre_dungeon_area = runtime.area;
    runtime.pre_dungeon_x = runtime.x;
    runtime.pre_dungeon_y = runtime.y;
    runtime.pre_dungeon_dir = runtime.dir;
    let mut state = crate::daily_fatigue::normalize_fatigue(&row.state()?, context.now)?;
    runtime.hell86 = None;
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
    let tournament = story && matches!(dungeon, 123 | 124);
    let challenge = !story && dungeon == 61086 && crate::campaign86::t_profile();
    if readable <= 0 && !tournament && !challenge {
        packets.push(packet(1, 16, vec![0, 20, 0]));
        feedback(&mut packets, "疲劳值已耗尽，请恢复疲劳后再进入地下城。")?;
        return Ok(finish(row.clone(), runtime, packets, false));
    }
    if crate::ordinary_hell::requested(body)
        && (crate::campaign86::configured()?.is_some()
            || crate::stage_resources::configured()?.is_some())
    {
        let admission = match crate::stage_resources::configured()? {
            Some(resources) if !story && context.entered_ticks > 0 => {
                crate::ordinary_hell::admit(resources, row, &runtime, body, &state, context.now)?
            }
            _ => None,
        };
        let Some((run, paid)) = admission else {
            packets.push(packet(1, 16, vec![0, 20, 0]));
            feedback(&mut packets, "深渊派对 · 请确认地区任务、难度和入场材料。")?;
            return Ok(finish(row.clone(), context.runtime.clone(), packets, false));
        };
        runtime.hell86 = Some(run);
        state = paid;
    }
    let limit = raw_limit.clamp(0, 65535);
    let current = number(state.get("fatigue"), limit).clamp(0, limit);
    let hunt = !story && crate::ordinary_catalog::anton_hunt(dungeon);
    let remaining = if hunt {
        let cost = entry(dungeon)?.cost.ok_or_else(invalid)?;
        let paid = hunt_payment(&state, context.now, cost)?;
        let gold = number(state.get("gold"), 0);
        let reason = if paid.is_none() || (challenge && gold < 100_000) {
            Some(
                if challenge {
                    "湮灭安图恩 · 入场需要 50 个魔刹石和 10 万金币。"
                } else {
                    "安徒恩 · 入场需要 8 个魔刹石。"
                }
                .to_owned(),
            )
        } else if challenge {
            crate::ordinary_catalog::annihilation_reward::admission_feedback(
                row,
                context.now,
                &snapshot.globals,
            )?
        } else {
            None
        };
        if let Some(message) = reason {
            packets.push(packet(1, 16, vec![0, 20, 0]));
            feedback(&mut packets, &message)?;
            return Ok(finish(row.clone(), context.runtime.clone(), packets, false));
        }
        state = paid.ok_or_else(invalid)?;
        if challenge {
            state["gold"] = json!(gold - 100_000);
            current
        } else {
            current.saturating_sub(4).max(0)
        }
    } else if tournament {
        current
    } else {
        current.saturating_sub(1).max(0)
    };
    state["fatigue"] = json!(remaining);
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    if !story && let Some(district) = crate::ordinary_catalog::district(dungeon) {
        let quests = crate::quests::NativeQuestCatalog::pinned()?;
        let accepted = match district.auto_quest {
            13050 => quests.auto_entry_13050(&candidate, dungeon)?,
            13053 => quests.auto_entry_13053(&candidate, dungeon)?,
            _ => return Err(invalid()),
        };
        if let Some(accepted) = accepted {
            candidate = accepted;
            state = candidate.state()?;
        }
    }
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
    character.state_json = crate::source_state_json::state(&state)?;
    let accepted = crate::quests::accepted_ids(&state)?;
    let changed = accepted != runtime.accepted_quests;
    runtime.accepted_quests = accepted.clone();
    let route = if let Some((l, _)) = campaign {
        Some(l.clone())
    } else if story3151 {
        Some(crate::story3151_entry::layout()?.clone())
    } else if story3150 {
        Some(crate::story3150_entry::layout()?.clone())
    } else if story3149 {
        Some(crate::story3149_room::layout()?.clone())
    } else if story3148 {
        Some(crate::story3148_room::layout()?.clone())
    } else if story3147 {
        Some(crate::story3147_room::layout()?.clone())
    } else if dungeon == 3 {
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
    runtime.map_id = if let Some(l) = &route {
        l.first
    } else {
        entry(dungeon)?.first_map
    };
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
    runtime.story3146_terminal = None;
    runtime.story3146_settled = None;
    runtime.story3146_pickup_ledger = None;
    runtime.story3147_entry = None;
    runtime.story3147_terminal = None;
    runtime.story3147_settled = None;
    runtime.story3147_pickup_ledger = None;
    runtime.story3148_entry = None;
    runtime.story3148_terminal = None;
    runtime.story3148_settled = None;
    runtime.story3148_pickup_ledger = None;
    runtime.story3149_entry = None;
    runtime.story3149_terminal = None;
    runtime.story3149_settled = None;
    runtime.story3149_pickup_ledger = None;
    runtime.story3151_entry = None;
    if story || story3151 {
        // A newly committed visit may never reuse obsolete 3150 live tokens.
        runtime.story3150_event = None;
        runtime.story3150_terminal = None;
        runtime.story3150_settled = None;
        runtime.story3150_claimed = None;
    }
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
    if challenge {
        let gold = state["gold"]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(invalid)?;
        packets.push(packet(
            0,
            14,
            dof100_wire::GoldWallet14::new(gold)
                .map_err(|_| invalid())?
                .encode()
                .to_vec(),
        ));
    }
    if hunt || runtime.hell86.is_some() {
        packets.extend(crate::wisdom_pillar::entry::inventory_changes(
            row,
            &character,
            context.now,
        )?);
    }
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
    let fatigue = (limit - remaining) as u16;
    let mut fatigue_body = fatigue.to_le_bytes().to_vec();
    fatigue_body.extend((limit as u16).to_le_bytes());
    fatigue_body.extend([0; 6]);
    if tournament {
        if !crate::campaign86::second::start(&mut runtime, &character, context.now, &mut packets)? {
            return Ok(finish(
                row.clone(),
                context.runtime.clone(),
                vec![packet(1, 16, vec![0, 20, 0])],
                false,
            ));
        }
        runtime.room_load = context.loopback;
        runtime.backpack_init_sent = true;
        packets.push(packet(0, 36, fatigue_body));
        return Ok(finish(character, runtime, packets, true));
    }
    let (info, mut map) = if let Some((l, d)) = campaign {
        let first = l.rooms.get(runtime.room as usize).ok_or_else(invalid)?;
        (
            crate::campaign86::Campaign::info(l, d),
            crate::campaign86::configured()?
                .ok_or_else(invalid)?
                .packet(&mut runtime, first, 0),
        )
    } else {
        ordinary_bodies(dungeon, &runtime, route.as_ref(), data)?
    };
    if map.len() < 23 {
        return Err(invalid());
    }
    runtime.pending_room = Some([u32::from(map[0]), u32::from(map[1]), runtime.map_id]);
    if let Some(run) = &runtime.hell86
        && crate::campaign86::j_profile()
    {
        run.enter_first(&runtime, &mut map)?;
    }
    if context.loopback {
        runtime.room_load = true;
    }
    runtime.backpack_init_sent = true;
    packets.push(packet(0, 28, info));
    packets.push(packet(0, 29, map));
    packets.push(packet(0, 36, fatigue_body));
    packets.push(packet(
        0,
        120,
        crate::entry_static::TownLiteral::N120.body().to_vec(),
    ));
    Ok(finish(character, runtime, packets, true))
}

fn ordinary_bodies(
    dungeon: u32,
    runtime: &RoomRuntime,
    route: Option<&Ordinary3Layout>,
    data: &Catalog,
) -> Result<(Vec<u8>, Vec<u8>), StoreError> {
    // Indexed campaigns always use Campaign::info/packet above, never the
    // historical job-9 room publishers sharing the same quest numbers.
    if runtime.campaign86 {
        return Err(invalid());
    }
    let entry = entry(dungeon)?;
    let story3147 = runtime.siroco_chain_quest == 3147;
    let story3148 = runtime.siroco_chain_quest == 3148;
    let story3149 = runtime.siroco_chain_quest == 3149;
    let story3150 = runtime.siroco_chain_quest == 3150;
    let story3151 = runtime.siroco_chain_quest == 3151;
    let raw_info = if !entry.difficulty_bodies.is_empty() {
        &entry
            .difficulty_bodies
            .get(usize::from(runtime.dungeon_difficulty))
            .ok_or_else(invalid)?
            .body28
    } else {
        &entry.body28
    };
    let mut info = STANDARD.decode(raw_info).map_err(|_| invalid())?;
    if info.len() < 10 {
        return Err(invalid());
    }
    if let Some(run) = &runtime.hell86 {
        run.info(&mut info)?;
    }
    if let Some(layout) = crate::ordinary_catalog::hunt_layout(dungeon) {
        let boss = layout
            .rooms
            .iter()
            .find(|r| r.map == layout.boss_map)
            .ok_or_else(invalid)?;
        info[8] = boss.x;
        info[9] = boss.y;
    }
    if let Some(route) = route {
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
    let map = if story3151 {
        crate::story3151_entry::first_room_body()?
    } else if story3150 {
        crate::story3150_entry::first_room_body()?
    } else if story3149 {
        crate::story3149_room::room_body(runtime.map_id, None)?
    } else if story3148 {
        crate::story3148_room::room_body(runtime.map_id, None)?
    } else if story3147 {
        crate::story3147_room::room_body(runtime.map_id, None)?
    } else {
        let map = entry
            .maps
            .iter()
            .find(|map| map.map == runtime.map_id)
            .ok_or_else(invalid)?;
        STANDARD.decode(&map.body29).map_err(|_| invalid())?
    };
    Ok((info, map))
}
#[cfg(test)]
mod gate19_admission {
    use super::*;

    #[test]
    fn gate19_original_admission_rules() {
        for (dungeon, minimum) in [(101, 81), (102, 81), (103, 82), (104, 83)] {
            let mut row = CharacterRecord {
                id: 1,
                account_id: "gate19".to_owned(),
                slot: 0,
                name: "gate19".to_owned(),
                level: minimum - 1,
                job: 9,
                state_json: json!({"completed_quests":[3697],"accepted_quests":[]}).to_string(),
                favorite_slot: 0,
                other: BTreeMap::new(),
            };
            let mut runtime = RoomRuntime {
                phase: "Town".to_owned(),
                town: 14,
                area: 2,
                ..Default::default()
            };
            assert_eq!(
                admission_feedback(dungeon, &row, &runtime, 0).unwrap(),
                Some(format!(
                    "入场 · 需要 {minimum} 级，当前 {} 级。",
                    minimum - 1
                ))
            );
            assert!(!remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            row.level = minimum;
            runtime.area = 0;
            assert_eq!(
                admission_feedback(dungeon, &row, &runtime, 0).unwrap(),
                Some("入场 · 请从任务指引所示的区域入口重新选择地下城。".to_owned())
            );
            runtime.area = 2;
            row.state_json = json!({"completed_quests":[],"accepted_quests":[]}).to_string();
            assert_eq!(
                admission_feedback(dungeon, &row, &runtime, 0).unwrap(),
                Some("入场 · 请先完成「再次前往天界」。".to_owned())
            );
            assert!(!remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            row.state_json = json!({"completed_quests":[3697],"accepted_quests":[]}).to_string();
            assert!(remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            row.level = 85;
            assert!(remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            row.state_json =
                json!({"completed_quests":[3697,3757],"accepted_quests":[]}).to_string();
            row.level = 84;
            assert!(remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            row.level = 85;
            for difficulty in 0..5 {
                assert_eq!(
                    admission_feedback(dungeon, &row, &runtime, difficulty).unwrap(),
                    None
                );
                assert!(remember_admitted(&row, &runtime, dungeon, difficulty).unwrap());
                assert_eq!(
                    selected_difficulty(dungeon, difficulty).unwrap(),
                    difficulty
                );
                let rejected =
                    save_failed_for_request(&row, &runtime, dungeon, difficulty).unwrap();
                assert_eq!(rejected.runtime.dungeon_difficulty, difficulty);
                assert_eq!(rejected.character, row);
                assert!(!rejected.admitted);
            }
            runtime.phase = "Dungeon".to_owned();
            assert!(!remember_admitted(&row, &runtime, dungeon, 0).unwrap());
        }
    }
    #[test]
    fn gate32_original_admission_rules() {
        for (dungeon, minimum) in [(190, 85), (191, 85), (192, 85), (193, 86), (194, 86)] {
            let mut row = CharacterRecord {
                id: 1,
                account_id: "gate32".to_owned(),
                slot: 0,
                name: "gate32".to_owned(),
                level: minimum - 1,
                job: 9,
                state_json: json!({"completed_quests":[3779],"accepted_quests":[]}).to_string(),
                favorite_slot: 0,
                other: BTreeMap::new(),
            };
            let mut runtime = RoomRuntime {
                phase: "Town".to_owned(),
                town: 22,
                area: 2,
                ..Default::default()
            };
            assert_eq!(
                admission_feedback(dungeon, &row, &runtime, 0).unwrap(),
                Some(format!(
                    "入场 · 需要 {minimum} 级，当前 {} 级。",
                    minimum - 1
                ))
            );
            assert!(!remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            row.level = minimum;
            runtime.area = 1;
            assert!(!remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            runtime.area = 2;
            row.state_json = json!({"completed_quests":[3697],"accepted_quests":[]}).to_string();
            assert_eq!(
                admission_feedback(dungeon, &row, &runtime, 0).unwrap(),
                Some("入场 · 请先完成「胜利之后」。".to_owned())
            );
            assert!(!remember_admitted(&row, &runtime, dungeon, 0).unwrap());
            row.state_json =
                json!({"completed_quests":[3779],"accepted_quests":[13050]}).to_string();
            runtime.accepted_quests = vec![13050];
            assert_eq!(
                remember_admitted(&row, &runtime, dungeon, 0).unwrap(),
                crate::campaign86::k_profile()
            );
            row.state_json =
                json!({"completed_quests":[3779],"accepted_quests":[13053]}).to_string();
            runtime.accepted_quests = vec![13053];
            for difficulty in 0..=4 {
                assert!(remember_admitted(&row, &runtime, dungeon, difficulty).unwrap());
                assert_eq!(
                    selected_difficulty(dungeon, difficulty).unwrap(),
                    difficulty
                );
                let failed = save_failed_for_request(&row, &runtime, dungeon, difficulty).unwrap();
                assert_eq!(failed.runtime.dungeon_difficulty, difficulty);
                assert_eq!(failed.character, row);
                assert!(!failed.admitted);
            }
            runtime.phase = "Dungeon".to_owned();
            assert!(!remember_admitted(&row, &runtime, dungeon, 0).unwrap());
        }
        assert!(!crate::ordinary_catalog::native_ordinary(195));
    }
}
