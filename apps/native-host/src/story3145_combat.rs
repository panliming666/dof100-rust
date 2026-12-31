//! Strictly the already admitted natural job-9 3145 ordinary story run.
//! This is not a general story or base-dungeon admission predicate.
use crate::{
    ordinary3_entry::Ordinary3Layout,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

const QUEST: u32 = 3145;
const DUNGEON: u32 = 3;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Placement {
    id: u32,
    code: u32,
    level: u8,
    kind: u8,
    special: u8,
    friend: bool,
    boss: bool,
}
impl Placement {
    fn eligible(&self) -> bool {
        !self.friend && self.special == 0 && matches!(self.kind, 0 | 3)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Room {
    map: u32,
    room_monster_count: usize,
    actors: Vec<Placement>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Layout {
    layout: Ordinary3Layout,
    scene: Option<Value>,
    full_clear_required: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    dungeon: u32,
    layouts: Vec<Layout>,
    maps: Vec<Room>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-room-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.dungeon != DUNGEON
        {
            return Err(invalid());
        }
        let scoped = data
            .layouts
            .iter()
            .filter(|entry| entry.layout.quest == QUEST);
        let selected = scoped.clone().next().ok_or_else(invalid)?;
        let layout = &selected.layout;
        if scoped.count() != 1
            || layout.dungeon != DUNGEON
            || layout.maze != 1
            || layout.secondary
            || layout.target == 0
            || layout.target != layout.boss
            || layout.rooms.len() != 6
            || selected.scene.is_some()
            || selected.full_clear_required
            || layout.rooms.iter().any(|cell| cell.layer)
            || layout.rooms.first().map(|cell| cell.id) != Some(layout.first)
            || layout.rooms.last().map(|cell| cell.id) != Some(layout.target)
        {
            return Err(invalid());
        }
        let mut count = 0usize;
        let mut bosses = 0usize;
        let mut levels = BTreeSet::new();
        let mut rooms = BTreeSet::new();
        for cell in &layout.rooms {
            if !rooms.insert(cell.id) {
                return Err(invalid());
            }
            let mut matches = data.maps.iter().filter(|map| map.map == cell.id);
            let map = matches.next().ok_or_else(invalid)?;
            if matches.next().is_some() {
                return Err(invalid());
            }
            let mut actors = BTreeSet::new();
            for actor in &map.actors {
                if !actors.insert(actor.id) {
                    return Err(invalid());
                }
                if actor.eligible() {
                    if !matches!(actor.level, 3 | 5) || actor.boss && cell.id != layout.target {
                        return Err(invalid());
                    }
                    count += 1;
                    bosses += usize::from(actor.boss);
                    levels.insert(actor.level);
                }
            }
            if map.room_monster_count == 0
                || map.actors.iter().filter(|actor| actor.eligible()).count()
                    != map.room_monster_count
            {
                return Err(invalid());
            }
        }
        if count != 28 || bosses != 1 || levels != BTreeSet::from([3, 5]) {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
fn layout(data: &Catalog) -> Result<&Ordinary3Layout, StoreError> {
    data.layouts
        .iter()
        .find(|entry| entry.layout.quest == QUEST)
        .map(|entry| &entry.layout)
        .ok_or_else(invalid)
}
fn room(data: &Catalog, map: u32) -> Result<&Room, StoreError> {
    data.maps
        .iter()
        .find(|entry| entry.map == map)
        .ok_or_else(invalid)
}

/// Expected monster codes come from the same pinned original placement set,
/// never from a client message or a whole-dungeon drop table.
pub(crate) fn loot_monsters(level: u8) -> Result<BTreeSet<u32>, StoreError> {
    let data = catalog()?;
    let mut result = BTreeSet::new();
    for cell in &layout(data)?.rooms {
        for actor in &room(data, cell.id)?.actors {
            if actor.eligible() && actor.level == level {
                result.insert(actor.code);
            }
        }
    }
    if result.is_empty() {
        return Err(invalid());
    }
    Ok(result)
}

/// True only for the authenticated caller's exact latest physical role and
/// the actual existing paid, loaded, unmodified source story route.
/// The original completed 3145 route identity survives C7/C4. It is
/// historical only: this exact inactive shape may support the separate
/// earned-coat hero display suffix, never combat or a new entry.
pub(crate) fn earned_coat_hero_route_is_inactive(
    runtime: &RoomRuntime,
) -> Result<bool, StoreError> {
    if runtime.phase != "Town"
        || !runtime.backpack_init_sent
        || !runtime.in_login_room
        || runtime.town != 38
        || runtime.area != 1
        || runtime.siroco_chain_quest != QUEST
        || runtime.dungeon_id != 0
        || runtime.map_id != 0
        || runtime.room != 0
        || runtime.kills != 0
        || runtime.op43_count != 0
        || runtime.op31_sent
        || runtime.room_load
        || runtime.player_dead
        || runtime.settlement_started
        || runtime.pending_room.is_some()
        || runtime.pending_story_object.is_some()
        || runtime.pending_story_walk.is_some()
        || !runtime.destroyed_quest_objects.is_empty()
        || !runtime.loaded_rooms.is_empty()
        || !runtime.killed_by_map.is_empty()
        || !runtime.room_kills.is_empty()
        || !runtime.picked_drops.is_empty()
        || runtime.accepted_quests.as_slice() != [4873]
    {
        return Ok(false);
    }
    Ok(runtime.active_dungeon_route.as_ref()
        == Some(&serde_json::to_value(layout(catalog()?)?).map_err(|_| invalid())?))
}

pub(crate) fn route_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if !current_owner
        || snapshot.account.id != row.account_id
        || !snapshot.characters.iter().any(|physical| physical == row)
        || row.job != 9
        || row.level >= 100
        || runtime.phase != "Dungeon"
        || runtime.dungeon_id != DUNGEON
        || runtime.dungeon_difficulty != 0
        || runtime.siroco_chain_quest != QUEST
        || runtime.pre_dungeon_town != 38
        || runtime.pre_dungeon_area != 2
        || !runtime.material_run_paid
        || runtime.dungeon_entered_at_ticks <= 0
        || runtime.entry_pet_serial != 0
        || runtime.pet_fatigue_paid != 0
        || runtime.player_dead
        || runtime.pending_room.is_some()
        || runtime.room_load
        || runtime.pending_story_object.is_some()
        || runtime.pending_story_walk.is_some()
        || !runtime.destroyed_quest_objects.is_empty()
        || runtime.accepted_quests.as_slice() != [QUEST]
        || snapshot
            .globals
            .get("DevilServices")
            .and_then(|services| services.get(&row.account_id))
            .is_some_and(|value| !value.is_null())
    {
        return Ok(false);
    }
    let state = row.state()?;
    if state.get("tutorial_finished").and_then(Value::as_bool) != Some(true)
        || !state.get("accepted_quests").is_some_and(Value::is_array)
        || !state.get("completed_quests").is_some_and(Value::is_array)
        || crate::quests::accepted_ids(&state)?.as_slice() != [QUEST]
        || crate::quests::ids(&state, "completed_quests")?.contains(&QUEST)
    {
        return Ok(false);
    }
    let data = catalog()?;
    let layout = layout(data)?;
    if runtime.active_dungeon_route.as_ref()
        != Some(&serde_json::to_value(layout).map_err(|_| invalid())?)
    {
        return Ok(false);
    }
    let Some(cell) = layout.rooms.iter().find(|cell| cell.id == runtime.map_id) else {
        return Ok(false);
    };
    if !runtime
        .loaded_rooms
        .contains(&[u32::from(cell.x), u32::from(cell.y), cell.id])
    {
        return Ok(false);
    }
    let mut visited = BTreeSet::new();
    if runtime.loaded_rooms.iter().any(|loaded| {
        !visited.insert(loaded[2])
            || !layout
                .rooms
                .iter()
                .any(|entry| *loaded == [u32::from(entry.x), u32::from(entry.y), entry.id])
    }) {
        return Ok(false);
    }
    let mut killed = 0usize;
    for (map, dead) in &runtime.killed_by_map {
        if !visited.contains(map) {
            return Ok(false);
        }
        let actors = &room(data, *map)?.actors;
        if dead.iter().any(|id| {
            !actors
                .iter()
                .any(|actor| actor.id == *id && actor.eligible())
        }) {
            return Ok(false);
        }
        killed = killed.checked_add(dead.len()).ok_or_else(invalid)?;
    }
    if i32::try_from(killed).map_err(|_| invalid())? != runtime.kills {
        return Ok(false);
    }
    // Re-entry/recovery after a previous story clear or prepared objective is
    // not part of this verified natural first-run path.
    if state.get("story_clear_entry").is_some_and(|value| {
        !value.is_null() && value.as_i64() != Some(runtime.dungeon_entered_at_ticks)
    }) {
        return Ok(false);
    }
    if state
        .get("wisdom_map_ready")
        .and_then(|value| value.get("3145"))
        .and_then(Value::as_bool)
        == Some(true)
    {
        if runtime.map_id != layout.target {
            return Ok(false);
        }
        let Some(dead) = runtime.killed_by_map.get(&layout.target) else {
            return Ok(false);
        };
        if room(data, layout.target)?
            .actors
            .iter()
            .filter(|actor| actor.eligible())
            .any(|actor| !dead.contains(&actor.id))
        {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Only the actual loaded original current normal enemy placement is accepted.
pub(crate) fn actor_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    actor: u32,
) -> Result<bool, StoreError> {
    if !route_supported(snapshot, row, runtime, current_owner)?
        || runtime.settlement_started
        || runtime.settlement_published
    {
        return Ok(false);
    }
    Ok(room(catalog()?, runtime.map_id)?
        .actors
        .iter()
        .any(|p| p.id == actor && p.eligible()))
}
fn terminal(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if !route_supported(snapshot, row, runtime, current_owner)? {
        return Ok(false);
    }
    let data = catalog()?;
    if runtime.map_id != layout(data)?.target {
        return Ok(false);
    }
    let Some(killed) = runtime.killed_by_map.get(&runtime.map_id) else {
        return Ok(false);
    };
    // Source requires the target room's actual enemy set, not all previous
    // rooms and never an unrelated friendly/scene placement.
    let actors = &room(data, runtime.map_id)?.actors;
    Ok(actors
        .iter()
        .filter(|actor| actor.eligible())
        .all(|actor| killed.contains(&actor.id)))
}
pub(crate) fn target_ready(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(!runtime.settlement_started
        && !runtime.settlement_published
        && terminal(snapshot, row, runtime, current_owner)?)
}
fn persisted_ready(row: &CharacterRecord) -> Result<bool, StoreError> {
    Ok(row
        .state()?
        .get("wisdom_map_ready")
        .and_then(|value| value.get("3145"))
        .and_then(Value::as_bool)
        == Some(true))
}
pub(crate) fn settlement_ready(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(runtime.settlement_started
        && !runtime.settlement_published
        && persisted_ready(row)?
        && terminal(snapshot, row, runtime, current_owner)?)
}
pub(crate) fn exit_ready(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(runtime.settlement_started
        && runtime.settlement_published
        && persisted_ready(row)?
        && terminal(snapshot, row, runtime, current_owner)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_earned_coat_hero_route_is_retained_but_not_live() {
        // Detached route shape only, not a player, combat or reward record.
        let mut route = RoomRuntime {
            phase: "Town".into(),
            backpack_init_sent: true,
            in_login_room: true,
            town: 38,
            area: 1,
            siroco_chain_quest: QUEST,
            active_dungeon_route: Some(
                serde_json::to_value(layout(catalog().unwrap()).unwrap()).unwrap(),
            ),
            settlement_published: true,
            accepted_quests: vec![4873],
            ..Default::default()
        };
        assert!(earned_coat_hero_route_is_inactive(&route).unwrap());
        route.dungeon_id = DUNGEON;
        assert!(!earned_coat_hero_route_is_inactive(&route).unwrap());
        route.dungeon_id = 0;
        route.accepted_quests = vec![QUEST];
        assert!(!earned_coat_hero_route_is_inactive(&route).unwrap());
        route.accepted_quests = vec![4873];
        route.active_dungeon_route = None;
        assert!(!earned_coat_hero_route_is_inactive(&route).unwrap());
    }

    #[test]
    fn original_story_layout_scope_is_exact() {
        let data = catalog().expect("pinned ordinary story layout");
        let route = layout(data).unwrap();
        assert_eq!(route.rooms.len(), 6);
        assert_eq!(route.target, route.boss);
    }
}
