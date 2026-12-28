//! Fixed public-source ordinary 3148 room resource validation only.
//! This does not admit a character, create a runtime room or authorize an event.
use crate::{ordinary_catalog::SOURCE_COMMIT, store::StoreError, story3148_catalog};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::OnceLock};

const SOURCE: &[u8] = include_bytes!("../resources/native-entry/story3148-room-resource.json");
const CATALOG: &[u8] = include_bytes!("../resources/native-entry/story3148-combat-catalog.json");
const SOURCE_HASH: &str = "d27d36d2fc2253331f7987f4e24602192c12a4949b2d88e09083f2510acf9156";
const COMBAT_HASH: &str = "5ccc4ce1b5843728952c3bd52873721a3d8af4e22eddcc568610e00d105da124";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

type Placement = (u32, u16, u32, u8, u8);

fn number<T: TryFrom<u64>>(value: &Value) -> Result<T, StoreError> {
    value
        .as_u64()
        .and_then(|n| T::try_from(n).ok())
        .ok_or_else(invalid)
}

fn shape(data: &Value, catalog: &Value) -> Result<(), StoreError> {
    if data["Schema"] != 1
        || data["SourceCommit"] != SOURCE_COMMIT
        || data["Dungeon"] != 9
        || data["Quest"] != 3148
        || data["Maze"] != 1
        || data["CombatCatalogSha256"] != COMBAT_HASH
        || data["Layout"] != catalog["Layout"]
        || data["Grid"] != catalog["Grid"]
    {
        return Err(invalid());
    }
    let layout: crate::ordinary3_entry::Ordinary3Layout =
        serde_json::from_value(data["Layout"].clone()).map_err(|_| invalid())?;
    let maps = data["Maps"].as_array().ok_or_else(invalid)?;
    let observations = catalog["RoomObservations"].as_array().ok_or_else(invalid)?;
    let actual = catalog["Placements"].as_array().ok_or_else(invalid)?;
    if maps.len() != 6 || observations.len() != 6 || layout.rooms.len() != 6 || actual.len() != 25 {
        return Err(invalid());
    }
    let expected = actual
        .iter()
        .map(|p| {
            Ok((
                number(&p["Map"])?,
                number(&p["Actor"])?,
                number(&p["Monster"])?,
                number(&p["Level"])?,
                number(&p["Kind"])?,
            ))
        })
        .collect::<Result<BTreeSet<Placement>, StoreError>>()?;
    if expected.len() != 25 {
        return Err(invalid());
    }
    let mut actual_set = BTreeSet::new();
    let mut passive_first = 0;
    let mut room_bosses = 0;
    for ((map, room), observed) in maps.iter().zip(&layout.rooms).zip(observations) {
        if map["Map"] != room.id || observed["Map"] != room.id {
            return Err(invalid());
        }
        let body = STANDARD
            .decode(map["Body29"].as_str().ok_or_else(invalid)?)
            .map_err(|_| invalid())?;
        let actors = map["Actors"].as_array().ok_or_else(invalid)?;
        let boss_room = map["BossRoom"].as_bool().ok_or_else(invalid)?;
        room_bosses += usize::from(boss_room);
        if body.len() < 23
            || body.len() != 23 + 22 * actors.len()
            || observed["SerializedRoomBytes"] != json!(body.len())
            || observed["SerializedActorRows"] != json!(actors.len())
            || observed["SourceActorRows"] != json!(actors.len())
            || observed["SerializedRoomSha256"] != format!("{:x}", Sha256::digest(&body))
            || observed["EnemyCount"] != map["RoomMonsterCount"]
        {
            return Err(invalid());
        }
        let mut unique = BTreeSet::new();
        let mut enemies = 0usize;
        for actor in actors {
            let id: u16 = number(&actor["Id"])?;
            let code: u32 = number(&actor["Code"])?;
            let level: u8 = number(&actor["Level"])?;
            let kind: u8 = number(&actor["Kind"])?;
            let special: u8 = number(&actor["Special"])?;
            let friend = actor["Friend"].as_bool().ok_or_else(invalid)?;
            let boss = actor["Boss"].as_bool().ok_or_else(invalid)?;
            if id == 0 || code == 0 || !unique.insert(id) {
                return Err(invalid());
            }
            // Original first room: one ordinary friendly placement, not an
            // enemy, completed task, or synthetic object-report authority.
            if room.id == layout.first {
                if actors.len() != 1 || !friend || special != 0 || boss {
                    return Err(invalid());
                }
                passive_first += 1;
            }
            if special != 1 && !friend {
                if !actual_set.insert((room.id, id, code, level, kind)) {
                    return Err(invalid());
                }
                enemies += 1;
            } else if room.id != layout.first {
                return Err(invalid());
            }
        }
        let body_ids = body[19..body.len() - 4]
            .chunks_exact(22)
            .map(|actor| u16::from_le_bytes([actor[6], actor[7]]))
            .collect::<BTreeSet<_>>();
        if body[13] != 1
            || usize::from(body[18]) != actors.len()
            || u32::from_le_bytes(body[14..18].try_into().map_err(|_| invalid())?) != room.id
            || body_ids.len() != actors.len()
            || body_ids != unique
            || map["RoomMonsterCount"] != json!(enemies)
        {
            return Err(invalid());
        }
    }
    if actual_set != expected || passive_first != 1 || room_bosses != 2 {
        return Err(invalid());
    }
    Ok(())
}

fn verify(bytes: &[u8]) -> Result<(), StoreError> {
    story3148_catalog::validate_story3148_source_catalog()?;
    if bytes.len() != 4086 || format!("{:x}", Sha256::digest(bytes)) != SOURCE_HASH {
        return Err(invalid());
    }
    let data = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let catalog = serde_json::from_slice(CATALOG).map_err(|_| invalid())?;
    shape(&data, &catalog)
}

struct VerifiedRoom {
    map: u32,
    body: Vec<u8>,
    enemies: BTreeSet<u32>,
    neighbors: BTreeSet<u32>,
}

struct VerifiedSource {
    layout: crate::ordinary3_entry::Ordinary3Layout,
    rooms: Vec<VerifiedRoom>,
}

fn source() -> Result<&'static VerifiedSource, StoreError> {
    static CACHE: OnceLock<Result<VerifiedSource, StoreError>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            verify(SOURCE)?;
            let data: Value = serde_json::from_slice(SOURCE).map_err(|_| invalid())?;
            let catalog: Value = serde_json::from_slice(CATALOG).map_err(|_| invalid())?;
            let layout = serde_json::from_value(data["Layout"].clone()).map_err(|_| invalid())?;
            let mut rooms = Vec::new();
            for (map, observation) in data["Maps"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .zip(catalog["RoomObservations"].as_array().ok_or_else(invalid)?)
            {
                let mut enemies = BTreeSet::new();
                for actor in map["Actors"].as_array().ok_or_else(invalid)? {
                    if actor["Special"] != 1 && actor["Friend"] == false {
                        enemies.insert(number(&actor["Id"])?);
                    }
                }
                rooms.push(VerifiedRoom {
                    map: number(&map["Map"])?,
                    body: STANDARD
                        .decode(map["Body29"].as_str().ok_or_else(invalid)?)
                        .map_err(|_| invalid())?,
                    enemies,
                    neighbors: serde_json::from_value(observation["Neighbors"].clone())
                        .map_err(|_| invalid())?,
                });
            }
            Ok(VerifiedSource { layout, rooms })
        })
        .as_ref()
        .map_err(|error| *error)
}

pub(crate) fn layout() -> Result<&'static crate::ordinary3_entry::Ordinary3Layout, StoreError> {
    Ok(&source()?.layout)
}

fn room(map: u32) -> Result<&'static VerifiedRoom, StoreError> {
    source()?
        .rooms
        .iter()
        .find(|room| room.map == map)
        .ok_or_else(invalid)
}

pub(crate) fn enemy_ids(map: u32) -> Result<&'static BTreeSet<u32>, StoreError> {
    Ok(&room(map)?.enemies)
}

pub(crate) fn source_linked(from: u32, to: u32) -> Result<bool, StoreError> {
    Ok(room(from)?.neighbors.contains(&to))
}

/// Only used by a real admitted runtime path after its own explicit
/// owner/entry/loaded/kill checks. Static metadata is not that proof.
/// The original passive friendly row is never filtered as an enemy.
pub(crate) fn room_body(map: u32, killed: Option<&BTreeSet<u32>>) -> Result<Vec<u8>, StoreError> {
    let room = room(map)?;
    if killed.is_some_and(|ids| !ids.is_subset(&room.enemies)) {
        return Err(invalid());
    }
    let mut result = room.body[..19].to_vec();
    let mut count = 0u8;
    for actor in room.body[19..room.body.len() - 4].chunks_exact(22) {
        let id = u32::from(u16::from_le_bytes([actor[6], actor[7]]));
        if !killed.is_some_and(|ids| ids.contains(&id)) {
            result.extend(actor);
            count = count.checked_add(1).ok_or_else(invalid)?;
        }
    }
    result[18] = count;
    result.extend(&room.body[room.body.len() - 4..]);
    Ok(result)
}

/// Validate only static source-derived room resources and source observations.
pub fn validate_story3148_room_resource() -> Result<(), StoreError> {
    source().map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_room_filter_preserves_passive_row_and_rejects_foreign_ids() {
        let source = source().unwrap();
        let first = room(source.layout.first).unwrap();
        assert!(first.enemies.is_empty());
        assert_eq!(
            room_body(first.map, Some(&BTreeSet::new())).unwrap(),
            first.body
        );
        let id = u32::from(u16::from_le_bytes([first.body[25], first.body[26]]));
        assert!(room_body(first.map, Some(&BTreeSet::from([id]))).is_err());
        let enemy_room = source
            .rooms
            .iter()
            .find(|room| !room.enemies.is_empty())
            .unwrap();
        let enemy = *enemy_room.enemies.iter().next().unwrap();
        let filtered = room_body(enemy_room.map, Some(&BTreeSet::from([enemy]))).unwrap();
        assert_eq!(filtered.len() + 22, enemy_room.body.len());
        assert!(room_body(first.map, Some(&BTreeSet::from([enemy]))).is_err());
    }

    #[test]
    fn exact_static_room_resource_matches_actual_pinned_source() {
        assert!(validate_story3148_room_resource().is_ok());
        let mut wrong = SOURCE.to_vec();
        wrong[0] = b' ';
        assert!(verify(&wrong).is_err());
        let data: Value = serde_json::from_slice(SOURCE).unwrap();
        let catalog: Value = serde_json::from_slice(CATALOG).unwrap();
        let mut wrong = data.clone();
        wrong["Maps"][0]["Actors"][0]["Friend"] = json!(false);
        assert!(shape(&wrong, &catalog).is_err());
        let mut wrong = data.clone();
        wrong["Maps"][0]["RoomMonsterCount"] = json!(1);
        assert!(shape(&wrong, &catalog).is_err());
        let mut wrong = data;
        wrong["Maps"][0]["Body29"] = json!("");
        assert!(shape(&wrong, &catalog).is_err());
    }
}
