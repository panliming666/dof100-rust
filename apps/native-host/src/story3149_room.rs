//! Fixed public-source ordinary 3149 room resource validation only.
//! This does not admit a character, create a runtime room or authorize an event.
use crate::{ordinary_catalog::SOURCE_COMMIT, store::StoreError, story3149_catalog};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::OnceLock};

const SOURCE: &[u8] = include_bytes!("../resources/native-entry/story3149-room-resource.json");
const CATALOG: &[u8] = include_bytes!("../resources/native-entry/story3149-combat-catalog.json");
const SOURCE_HASH: &str = "ba674bfdae1c787a9d9efda8209d89e1d1cb18960ff6985218912fe5a57f9459";
const COMBAT_HASH: &str = "74b428e4dd4c4e9aa97231ff51c25aacd25532331c3e09efdf97b61f54b11cf1";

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
        || data["Dungeon"] != 7
        || data["Quest"] != 3149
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
    if maps.len() != 6 || observations.len() != 6 || layout.rooms.len() != 6 || actual.len() != 31 {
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
    if expected.len() != 31 {
        return Err(invalid());
    }
    let mut actual_set = BTreeSet::new();
    let mut passive_target = 0;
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
            // The target contains one original friendly display placement;
            // only the eligible source enemy counts toward readiness.
            if friend {
                if room.id != layout.target || special != 0 || boss {
                    return Err(invalid());
                }
                passive_target += 1;
            }
            if special != 1 && !friend {
                if !actual_set.insert((room.id, id, code, level, kind)) {
                    return Err(invalid());
                }
                enemies += 1;
            } else if room.id != layout.target {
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
    if actual_set != expected || passive_target != 1 || room_bosses != 1 {
        return Err(invalid());
    }
    Ok(())
}

fn verify(bytes: &[u8]) -> Result<(), StoreError> {
    story3149_catalog::validate_story3149_source_catalog()?;
    if bytes.len() != 4759 || format!("{:x}", Sha256::digest(bytes)) != SOURCE_HASH {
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
pub fn validate_story3149_room_resource() -> Result<(), StoreError> {
    let route = layout()?;
    let mut count = 0usize;
    for cell in &route.rooms {
        count += enemy_ids(cell.id)?.len();
        let _ = room_body(cell.id, None)?;
        for other in &route.rooms {
            if source_linked(cell.id, other.id)? != source_linked(other.id, cell.id)? {
                return Err(invalid());
            }
        }
    }
    if count != 31 {
        return Err(invalid());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_room_filter_preserves_target_friend_and_rejects_friend_as_enemy() {
        let source = source().unwrap();
        let first = room(source.layout.first).unwrap();
        assert_eq!(first.enemies.len(), 3);
        let target = room(source.layout.target).unwrap();
        assert_eq!(target.enemies.len(), 1);
        let data: Value = serde_json::from_slice(SOURCE).unwrap();
        let target_data = data["Maps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|map| map["Map"] == target.map)
            .unwrap();
        let friend: u32 = number(
            &target_data["Actors"]
                .as_array()
                .unwrap()
                .iter()
                .find(|actor| actor["Friend"] == true)
                .unwrap()["Id"],
        )
        .unwrap();
        assert!(room_body(target.map, Some(&BTreeSet::from([friend]))).is_err());
        let filtered = room_body(target.map, Some(&target.enemies)).unwrap();
        assert_eq!(filtered.len() + 22, target.body.len());
        assert_eq!(filtered[18], 1);
        assert_eq!(room_body(target.map, None).unwrap(), target.body);
    }

    #[test]
    fn exact_static_room_resource_matches_actual_pinned_source() {
        assert!(validate_story3149_room_resource().is_ok());
        let mut wrong = SOURCE.to_vec();
        wrong[0] = b' ';
        assert!(verify(&wrong).is_err());
        let data: Value = serde_json::from_slice(SOURCE).unwrap();
        let catalog: Value = serde_json::from_slice(CATALOG).unwrap();
        let mut wrong = data.clone();
        let maps = wrong["Maps"].as_array_mut().unwrap();
        let target = maps.last_mut().unwrap();
        let actors = target["Actors"].as_array_mut().unwrap();
        actors.iter_mut().find(|a| a["Friend"] == true).unwrap()["Friend"] = json!(false);
        assert!(shape(&wrong, &catalog).is_err());
        let mut wrong = data.clone();
        wrong["Maps"][5]["RoomMonsterCount"] = json!(2);
        assert!(shape(&wrong, &catalog).is_err());
        let mut wrong = data;
        wrong["Maps"][0]["Body29"] = json!("");
        assert!(shape(&wrong, &catalog).is_err());
    }
}
