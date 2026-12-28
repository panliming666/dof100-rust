//! Fixed ordinary 3148 source observations only: no runtime admission,
//! actor action, drop planning, reward, or quest authority.
use crate::{ordinary_catalog::SOURCE_COMMIT, store::StoreError};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const ARTIFACT: &[u8] = include_bytes!("../resources/native-entry/story3148-combat-catalog.json");
const DIRECTORY: &[u8] = include_bytes!("../resources/native-entry/ordinary9-source-catalog.json");
const HASH: &str = "5ccc4ce1b5843728952c3bd52873721a3d8af4e22eddcc568610e00d105da124";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn rows(value: &Value, count: usize) -> Result<&[Value], StoreError> {
    value
        .as_array()
        .filter(|rows| rows.len() == count)
        .map(Vec::as_slice)
        .ok_or_else(invalid)
}

fn shape(data: &Value, directory: &Value) -> Result<(), StoreError> {
    if data["Schema"] != 1
        || data["SourceCommit"] != SOURCE_COMMIT
        || data["Dungeon"] != 9
        || data["Quest"] != 3148
        || data["StoryDropsAllowed"] != true
        || directory["Schema"] != 1
        || directory["SourceCommit"] != SOURCE_COMMIT
        || directory["Dungeon"] != 9
        || directory["Door"]["Gate"] != 2
        || directory["Door"]["Level"] != 8
        || directory["Door"]["StartCost"] != 1
        || directory["Door"]["Party"] != 0
        || directory["Door"]["Fatigue"] != 0
        || directory["Door"]["DifficultyMask"] != 31
        || directory["Door"]["FixedDifficulty"] != 0
        || data["Grid"] != json!(["JMAA", "DHFE"])
    {
        return Err(invalid());
    }
    let mut routes = directory["Layouts"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|route| route["Quest"] == 3148);
    let route = routes.next().ok_or_else(invalid)?;
    if routes.next().is_some() || route != &data["Layout"] {
        return Err(invalid());
    }
    let layout: crate::ordinary3_entry::Ordinary3Layout =
        serde_json::from_value(route.clone()).map_err(|_| invalid())?;
    let maps = layout
        .rooms
        .iter()
        .map(|room| room.id)
        .collect::<BTreeSet<_>>();
    if layout.quest != 3148
        || layout.dungeon != 9
        || layout.maze != 1
        || layout.secondary
        || maps.len() != 6
        || layout.rooms.len() != 6
        || layout.first != 76151
        || layout.target != 76156
        || layout.boss != layout.target
        || layout.rooms.first().map(|room| room.id) != Some(layout.first)
        || !maps.contains(&layout.target)
        || layout.rooms.iter().any(|room| room.layer)
        || directory["Maps"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .any(|map| {
                map["Map"]
                    .as_u64()
                    .and_then(|id| u32::try_from(id).ok())
                    .is_some_and(|id| maps.contains(&id))
            })
    {
        return Err(invalid());
    }
    let placements = rows(&data["Placements"], 25)?;
    let mut unique = BTreeSet::new();
    let mut monsters = BTreeSet::new();
    let mut bosses = 0;
    let mut target_bosses = 0;
    for actor in placements {
        let map = actor["Map"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(invalid)?;
        let id = actor["Actor"]
            .as_u64()
            .and_then(|id| u16::try_from(id).ok())
            .filter(|id| *id != 0)
            .ok_or_else(invalid)?;
        let monster = actor["Monster"]
            .as_u64()
            .filter(|id| *id != 0)
            .ok_or_else(invalid)?;
        if !maps.contains(&map)
            || map == layout.first
            || !unique.insert((map, id))
            || actor["Level"] != 11
            || !matches!(actor["Kind"].as_u64(), Some(0 | 3))
        {
            return Err(invalid());
        }
        if actor["Kind"] == 3 {
            bosses += 1;
            target_bosses += usize::from(map == layout.target);
        }
        monsters.insert(monster);
    }
    if bosses != 2 || target_bosses != 1 || monsters.len() != 7 {
        return Err(invalid());
    }
    let grid = ["JMAA", "DHFE"];
    let mask = |room: &crate::ordinary3_entry::Ordinary3Cell| -> Option<u8> {
        grid.get(usize::from(room.y))?
            .as_bytes()
            .get(usize::from(room.x))?
            .checked_sub(b'A')
    };
    let observations = rows(&data["RoomObservations"], 6)?;
    let mut links = 0usize;
    let mut counts = Vec::new();
    for (room, observation) in layout.rooms.iter().zip(observations) {
        let current = mask(room).ok_or_else(invalid)?;
        let neighbors = layout
            .rooms
            .iter()
            .filter_map(|other| {
                let outgoing = match (
                    i32::from(other.x) - i32::from(room.x),
                    i32::from(other.y) - i32::from(room.y),
                ) {
                    (1, 0) => 1u8,
                    (0, -1) => 2,
                    (-1, 0) => 4,
                    (0, 1) => 8,
                    _ => 0,
                };
                let incoming = (outgoing >> 2) | ((outgoing & 3) << 2);
                (current & outgoing != 0 && mask(other)? & incoming != 0).then_some(other.id)
            })
            .collect::<Vec<_>>();
        let enemies = placements
            .iter()
            .filter(|actor| actor["Map"] == room.id)
            .count();
        // First source room has a real passive source row, explicitly NOT an enemy.
        let actor_rows = if room.id == layout.first { 1 } else { enemies };
        let digest = observation["SerializedRoomSha256"]
            .as_str()
            .ok_or_else(invalid)?;
        if observation["Map"] != room.id
            || observation["X"] != room.x
            || observation["Y"] != room.y
            || observation["DoorMask"] != current
            || observation["Neighbors"] != json!(neighbors)
            || observation["EnemyCount"] != json!(enemies)
            || observation["SourceActorRows"] != json!(actor_rows)
            || observation["SerializedActorRows"] != json!(actor_rows)
            || observation["SerializedRoomBytes"] != json!(23 + 22 * actor_rows)
            || digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            || (room.id == layout.first && enemies != 0)
            || (room.id != layout.first && enemies == 0)
        {
            return Err(invalid());
        }
        counts.push(enemies);
        links += neighbors.len();
    }
    counts.sort_unstable();
    if counts != [0, 1, 1, 7, 8, 8] || links != 12 {
        return Err(invalid());
    }
    let level = &rows(&data["Levels"], 1)?[0];
    if level["Schema"] != 1
        || level["SourceCommit"] != SOURCE_COMMIT
        || level["Dungeon"] != 9
        || level["Level"] != 11
        || level["StoryDropWithoutAccepted"] != false
        || level.get("StoryStones").is_some()
    {
        return Err(invalid());
    }
    let listed_monsters = rows(&level["Monsters"], 7)?
        .iter()
        .map(|v| v.as_u64().ok_or_else(invalid))
        .collect::<Result<BTreeSet<_>, _>>()?;
    if listed_monsters != monsters {
        return Err(invalid());
    }
    for (key, width) in [
        ("Rates", 7),
        ("Rarity", 8),
        ("Type", 20),
        ("Difficulty", 25),
        ("Party", 20),
        ("Gold", 3),
        ("Range", 3),
    ] {
        if rows(&level["Rules"][key], width)?
            .iter()
            .any(|v| v.as_f64().is_none_or(|n| !n.is_finite()))
        {
            return Err(invalid());
        }
    }
    for (key, count) in [("Gear", 173), ("Stacks", 5)] {
        rows(&level["Rules"][key], count)?;
    }
    for (key, count) in [
        ("StackWeights", 5),
        ("WorldMaterials", 6),
        ("Independent", 2),
        ("Items", 194),
    ] {
        rows(&level[key], count)?;
    }
    rows(&level["Books"]["Sources"], 1)?;
    rows(&level["Books"]["Pools"], 1)?;
    Ok(())
}

fn verify(artifact: &[u8]) -> Result<(), StoreError> {
    if artifact.len() != 15487 || format!("{:x}", Sha256::digest(artifact)) != HASH {
        return Err(invalid());
    }
    let data: Value = serde_json::from_slice(artifact).map_err(|_| invalid())?;
    let directory: Value = serde_json::from_slice(DIRECTORY).map_err(|_| invalid())?;
    shape(&data, &directory)
}

/// Verify pinned static source metadata; not a live player or room proof.
pub fn validate_story3148_source_catalog() -> Result<(), StoreError> {
    verify(ARTIFACT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_source_static_catalog_and_passive_first_room_are_distinct() {
        assert!(validate_story3148_source_catalog().is_ok());
        let mut changed = ARTIFACT.to_vec();
        changed[0] = b' ';
        assert!(verify(&changed).is_err());
        let data: Value = serde_json::from_slice(ARTIFACT).unwrap();
        let directory: Value = serde_json::from_slice(DIRECTORY).unwrap();
        let mut wrong = data.clone();
        wrong["RoomObservations"][0]["EnemyCount"] = json!(1);
        assert!(shape(&wrong, &directory).is_err());
        let mut wrong = data.clone();
        wrong["Quest"] = json!(3147);
        assert!(shape(&wrong, &directory).is_err());
        let mut wrong = data.clone();
        wrong["Levels"][0]["Level"] = json!(8);
        assert!(shape(&wrong, &directory).is_err());
        let mut wrong = data;
        wrong["RoomObservations"][0]["Neighbors"] = json!([]);
        assert!(shape(&wrong, &directory).is_err());
    }
}
