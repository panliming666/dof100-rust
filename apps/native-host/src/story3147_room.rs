//! The exact independently produced fixed-source ordinary 3147 static
//! room resource. Lookup alone cannot admit a player or certify live actor
//! state. No route dispatch, owner proof, movement or reward is implemented.
use crate::{ordinary3_entry::Ordinary3Layout, store::StoreError, story3147_catalog};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::OnceLock};

const SOURCE: &[u8] = include_bytes!("../resources/native-entry/story3147-room-resource.json");
const OBSERVATION: &[u8] =
    include_bytes!("../resources/native-entry/story3147-room-observation.json");
const DIRECTORY: &[u8] = include_bytes!("../resources/native-entry/ordinary6-source-catalog.json");
const SOURCE_HASH: &str = "5626d7e39c0e3e5b9cac1c0e07d00b728606ddb8631309f3ec759285a0b3ef2c";
const OBSERVATION_HASH: &str = "d0b14409757a079305d3b1e7c26ed0dc4caccf8ea0ef046ecbf75639c03e9d03";
const COMBAT_HASH: &str = "cb82a2138d8ba1885fc6952329947cb4b7a81daf97ef7549ddb6d553816f1ee7";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Actor {
    id: u16,
    code: u32,
    level: u8,
    kind: u8,
    special: u8,
    friend: bool,
    // Preserve the original field, without deriving clear or entry authority.
    #[serde(rename = "Boss")]
    _boss: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct MapResource {
    map: u32,
    body29: String,
    room_monster_count: usize,
    #[serde(rename = "BossRoom")]
    _boss_room: bool,
    actors: Vec<Actor>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Resource {
    schema: u8,
    source_commit: String,
    dungeon: u32,
    quest: u32,
    maze: u8,
    room_observation_sha256: String,
    combat_catalog_sha256: String,
    layout: Ordinary3Layout,
    grid: Vec<String>,
    maps: Vec<MapResource>,
}
struct VerifiedRoom {
    map: u32,
    body: Vec<u8>,
    enemies: BTreeSet<u32>,
    neighbors: BTreeSet<u32>,
}
struct VerifiedResource {
    layout: Ordinary3Layout,
    rooms: Vec<VerifiedRoom>,
}

fn load() -> Result<&'static VerifiedResource, StoreError> {
    static CACHE: OnceLock<Result<VerifiedResource, StoreError>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            story3147_catalog::validate_story3147_source_catalog()?;
            story3147_catalog::validate_story3147_room_observation()?;
            if SOURCE.len() != 5856 || format!("{:x}", Sha256::digest(SOURCE)) != SOURCE_HASH {
                return Err(invalid());
            }
            let data: Resource = serde_json::from_slice(SOURCE).map_err(|_| invalid())?;
            let observed: Value = serde_json::from_slice(OBSERVATION).map_err(|_| invalid())?;
            let directory: Value = serde_json::from_slice(DIRECTORY).map_err(|_| invalid())?;
            let expected_layout = directory["Layouts"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .find(|route| route["Quest"] == 3147)
                .ok_or_else(invalid)?;
            let observed_rooms = observed["Rooms"].as_array().ok_or_else(invalid)?;
            if data.schema != 1
                || data.source_commit != crate::ordinary_catalog::SOURCE_COMMIT
                || data.dungeon != 6
                || data.quest != 3147
                || data.maze != 1
                || data.room_observation_sha256 != OBSERVATION_HASH
                || data.combat_catalog_sha256 != COMBAT_HASH
                || serde_json::to_value(&data.layout).map_err(|_| invalid())? != *expected_layout
                || serde_json::to_value(&data.grid).map_err(|_| invalid())? != observed["Grid"]
                || data.maps.len() != 6
                || observed_rooms.len() != 6
                || data.layout.rooms.len() != 6
            {
                return Err(invalid());
            }

            let mut rooms = Vec::new();
            for ((map, cell), observation) in
                data.maps.iter().zip(&data.layout.rooms).zip(observed_rooms)
            {
                if map.map != cell.id || observation["Map"] != map.map {
                    return Err(invalid());
                }
                let body = STANDARD.decode(&map.body29).map_err(|_| invalid())?;
                if body.len() < 23
                    || body.len() != 23 + 22 * usize::from(body[18])
                    || body[13] != 1
                    || u32::from_le_bytes(body[14..18].try_into().map_err(|_| invalid())?)
                        != map.map
                    || observation["SerializedRoomBytes"].as_u64() != u64::try_from(body.len()).ok()
                    || observation["SerializedActorRows"].as_u64() != Some(u64::from(body[18]))
                    || observation["SerializedRoomSha256"].as_str()
                        != Some(format!("{:x}", Sha256::digest(&body)).as_str())
                    || map.actors.len() != usize::from(body[18])
                    || observation["SourceActorRows"].as_u64()
                        != u64::try_from(map.actors.len()).ok()
                    || observation["EnemyCount"].as_u64()
                        != u64::try_from(map.room_monster_count).ok()
                {
                    return Err(invalid());
                }
                let mut all_ids = BTreeSet::new();
                let mut enemies = BTreeSet::new();
                for actor in &map.actors {
                    if actor.id == 0 || !all_ids.insert(u32::from(actor.id)) {
                        return Err(invalid());
                    }
                    let original = story3147_catalog::observe_story3147_actor(map.map, actor.id)?;
                    if actor.special != 1 && !actor.friend {
                        let original = original.ok_or_else(invalid)?;
                        if (original.monster, original.level, original.kind)
                            != (actor.code, actor.level, actor.kind)
                            || !enemies.insert(u32::from(actor.id))
                        {
                            return Err(invalid());
                        }
                    } else if original.is_some() {
                        return Err(invalid());
                    }
                }
                let ids_in_body = body[19..body.len() - 4]
                    .chunks_exact(22)
                    .map(|actor| u32::from(u16::from_le_bytes([actor[6], actor[7]])))
                    .collect::<BTreeSet<_>>();
                let room =
                    story3147_catalog::observe_story3147_room(map.map)?.ok_or_else(invalid)?;
                if ids_in_body.len() != map.actors.len()
                    || ids_in_body != all_ids
                    || enemies.len() != room.actor_count
                    || enemies.len() != map.room_monster_count
                {
                    return Err(invalid());
                }
                let neighbors = serde_json::from_value(observation["Neighbors"].clone())
                    .map_err(|_| invalid())?;
                rooms.push(VerifiedRoom {
                    map: map.map,
                    body,
                    enemies,
                    neighbors,
                });
            }
            Ok(VerifiedResource {
                layout: data.layout,
                rooms,
            })
        })
        .as_ref()
        .map_err(|error| *error)
}

/// The original fixed source layout only. The caller must independently
/// authorize a real entry before using any of these static facts.
pub(crate) fn layout() -> Result<&'static Ordinary3Layout, StoreError> {
    Ok(&load()?.layout)
}

/// Original fixed source enemy IDs, for comparison with live confirmed events.
pub(crate) fn enemy_ids(map: u32) -> Result<&'static BTreeSet<u32>, StoreError> {
    load()?
        .rooms
        .iter()
        .find(|room| room.map == map)
        .map(|room| &room.enemies)
        .ok_or_else(invalid)
}

/// Read-only reciprocal normal door links from the actual source observation.
pub(crate) fn source_linked(from: u32, to: u32) -> Result<bool, StoreError> {
    Ok(load()?
        .rooms
        .iter()
        .find(|room| room.map == from)
        .is_some_and(|room| room.neighbors.contains(&to)))
}

/// Static display lookup with the same filtering as the existing ordinary
/// room loader. Only IDs in this exact source room's eligible enemy set
/// may be filtered. The caller owns live, current-role kill authority.
pub(crate) fn room_body(map: u32, killed: Option<&BTreeSet<u32>>) -> Result<Vec<u8>, StoreError> {
    let room = load()?
        .rooms
        .iter()
        .find(|room| room.map == map)
        .ok_or_else(invalid)?;
    if killed.is_some_and(|keys| !keys.is_subset(&room.enemies)) {
        return Err(invalid());
    }
    let bytes = &room.body;
    let mut result = bytes[..19].to_vec();
    let mut count = 0u8;
    for actor in bytes[19..bytes.len() - 4].chunks_exact(22) {
        let id = u32::from(u16::from_le_bytes([actor[6], actor[7]]));
        if !killed.is_some_and(|keys| keys.contains(&id)) {
            result.extend(actor);
            count = count.checked_add(1).ok_or_else(invalid)?;
        }
    }
    result[18] = count;
    result.extend(&bytes[bytes.len() - 4..]);
    Ok(result)
}

/// Read-only exact resource verification. No runtime path is connected.
pub fn validate_story3147_room_resource() -> Result<(), StoreError> {
    let route = layout()?;
    for cell in &route.rooms {
        let _ = room_body(cell.id, None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_source_rooms_and_filtering_keep_only_the_selected_map() {
        assert!(validate_story3147_room_resource().is_ok());
        let source = load().unwrap();
        assert_eq!(source.rooms.len(), 6);
        assert_eq!(
            source
                .rooms
                .iter()
                .map(|room| room.enemies.len())
                .sum::<usize>(),
            39
        );
        for room in &source.rooms {
            assert_eq!(room_body(room.map, None).unwrap(), room.body);
            // Pure static display filtering only: no player or actual
            // kill event is constructed in this test.
            let enemy = *room.enemies.iter().next().unwrap();
            let filtered = room_body(room.map, Some(&BTreeSet::from([enemy]))).unwrap();
            assert_eq!(filtered.len() + 22, room.body.len());
            assert_eq!(filtered[18] + 1, room.body[18]);
            let other = source
                .rooms
                .iter()
                .find(|other| other.map != room.map)
                .unwrap();
            let foreign = *other.enemies.iter().next().unwrap();
            assert!(room_body(room.map, Some(&BTreeSet::from([foreign]))).is_err());
        }
        let normal: Value = serde_json::from_slice(DIRECTORY).unwrap();
        for map in normal["Maps"].as_array().unwrap() {
            let id = u32::try_from(map["Map"].as_u64().unwrap()).unwrap();
            assert!(room_body(id, None).is_err());
        }
    }
}
