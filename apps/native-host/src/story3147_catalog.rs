//! Read-only verification of the independently generated ordinary 3147
//! source directory. This module never admits a character, creates a room,
//! chooses a reward, or issues any gameplay authority.
use crate::{ordinary_catalog::SOURCE_COMMIT, store::StoreError};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const ARTIFACT: &[u8] = include_bytes!("../resources/native-entry/story3147-combat-catalog.json");
const DIRECTORY: &[u8] = include_bytes!("../resources/native-entry/ordinary6-source-catalog.json");
const HASH: &str = "cb82a2138d8ba1885fc6952329947cb4b7a81daf97ef7549ddb6d553816f1ee7";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Placement {
    map: u32,
    actor: u16,
    monster: u32,
    level: u8,
    kind: u8,
}

fn array(value: &Value, count: usize) -> Result<&[Value], StoreError> {
    let rows = value.as_array().ok_or_else(invalid)?;
    if rows.len() != count {
        return Err(invalid());
    }
    Ok(rows)
}

fn positive(value: &Value) -> Result<i64, StoreError> {
    value
        .as_i64()
        .filter(|&n| n > 0 && n <= i64::from(i32::MAX))
        .ok_or_else(invalid)
}

fn numeric_row(value: &Value, width: usize) -> Result<(), StoreError> {
    if array(value, width)?
        .iter()
        .any(|n| n.as_f64().is_none_or(|v| !v.is_finite()))
    {
        return Err(invalid());
    }
    Ok(())
}

fn validate_shape(data: &Value, directory: &Value) -> Result<(), StoreError> {
    if data["Schema"] != 1
        || data["SourceCommit"] != SOURCE_COMMIT
        || data["Dungeon"] != 6
        || data["Quest"] != 3147
        || data["StoryDropsAllowed"] != true
        || directory["Schema"] != 1
        || directory["SourceCommit"] != SOURCE_COMMIT
        || directory["Dungeon"] != 6
        || directory["Gate"]["Id"] != 2
        || directory["Gate"]["Level"] != 1
        || directory["Gate"]["Finished"] != 0
        || directory["Gate"]["Alternative"] != 0
        || directory["Door"]["Gate"] != 2
        || directory["Door"]["Level"] != 5
        || directory["Door"]["StartCost"] != 1
        || directory["Door"]["Party"] != 0
        || directory["Door"]["Fatigue"] != 0
        || directory["Door"]["DifficultyMask"] != 31
        || directory["Door"]["FixedDifficulty"] != 0
        || directory["Door"]["Active"]
            .as_array()
            .is_none_or(|rows| !rows.is_empty())
        || directory["Door"]["Finished"]
            .as_array()
            .is_none_or(|rows| !rows.is_empty())
        || directory["Door"]["LockQuest"] != 0
        || !directory["EntryRule"].is_null()
    {
        return Err(invalid());
    }
    let mut routes = directory["Layouts"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|route| route["Quest"] == 3147);
    let route = routes.next().ok_or_else(invalid)?;
    let layout: crate::ordinary3_entry::Ordinary3Layout =
        serde_json::from_value(route.clone()).map_err(|_| invalid())?;
    let maps = layout.rooms.iter().map(|r| r.id).collect::<BTreeSet<_>>();
    if routes.next().is_some()
        || layout.quest != 3147
        || layout.dungeon != 6
        || layout.maze != 1
        || layout.secondary
        || layout.rooms.len() != 6
        || maps.len() != 6
        || layout.rooms.iter().any(|r| r.layer)
        || layout.rooms.first().map(|r| r.id) != Some(layout.first)
        || !maps.contains(&layout.boss)
        || layout.target != layout.boss
    {
        return Err(invalid());
    }
    // The base dungeon 6 directory has no actor tables for this distinct
    // storyline. Only the explicit original source placement export supplies
    // actors and levels for this metadata verification.
    if directory["Maps"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .any(|m| {
            m["Map"]
                .as_u64()
                .and_then(|id| u32::try_from(id).ok())
                .is_some_and(|id| maps.contains(&id))
        })
    {
        return Err(invalid());
    }

    let placements: Vec<Placement> =
        serde_json::from_value(data["Placements"].clone()).map_err(|_| invalid())?;
    let mut actor_ids = BTreeSet::new();
    let mut counts = BTreeMap::new();
    let mut monsters = BTreeSet::new();
    let mut bosses = 0usize;
    if placements.len() != 39 {
        return Err(invalid());
    }
    for p in placements {
        if !maps.contains(&p.map)
            || p.actor == 0
            || !actor_ids.insert(p.actor)
            || p.monster == 0
            || p.level != 8
            || !matches!(p.kind, 0 | 3)
        {
            return Err(invalid());
        }
        if p.kind == 3 {
            if p.map != layout.boss {
                return Err(invalid());
            }
            bosses += 1;
        }
        monsters.insert(i64::from(p.monster));
        *counts.entry(p.map).or_insert(0usize) += 1;
    }
    let mut room_counts = counts.values().copied().collect::<Vec<_>>();
    room_counts.sort_unstable();
    if bosses != 1
        || monsters.len() != 5
        || counts.keys().copied().collect::<BTreeSet<_>>() != maps
        || room_counts != [3, 6, 6, 7, 7, 10]
    {
        return Err(invalid());
    }

    let level = &array(&data["Levels"], 1)?[0];
    if level["Schema"] != 1
        || level["SourceCommit"] != SOURCE_COMMIT
        || level["Dungeon"] != 6
        || level["Level"] != 8
        || level["StoryDropWithoutAccepted"] != false
    {
        return Err(invalid());
    }
    let level_monsters = array(&level["Monsters"], 5)?
        .iter()
        .map(positive)
        .collect::<Result<BTreeSet<_>, _>>()?;
    if level_monsters != monsters {
        return Err(invalid());
    }
    let rules = &level["Rules"];
    for (key, width) in [
        ("Rates", 7),
        ("Rarity", 8),
        ("Type", 20),
        ("Difficulty", 25),
        ("Party", 20),
        ("Gold", 3),
        ("Range", 3),
    ] {
        numeric_row(&rules[key], width)?;
    }
    if rules["Gold"][0] != 8 || rules["Range"][0] != 8 {
        return Err(invalid());
    }
    let mut listed_items = BTreeSet::new();
    for item in array(&level["Items"], 279)? {
        let id = positive(&item["Item"])?;
        if !listed_items.insert(id)
            || item["Durability"]
                .as_u64()
                .is_none_or(|n| n > u64::from(u16::MAX))
        {
            return Err(invalid());
        }
    }
    let mut used_items = BTreeSet::new();
    for row in array(&rules["Gear"], 261)? {
        numeric_row(row, 5)?;
        used_items.insert(positive(&row[0])?);
    }
    let mut stack_ids = BTreeSet::new();
    for row in array(&rules["Stacks"], 3)? {
        numeric_row(row, 3)?;
        stack_ids.insert(positive(&row[0])?);
    }
    let mut weight_ids = BTreeSet::new();
    for row in array(&level["StackWeights"], 3)? {
        if !weight_ids.insert(positive(&row["Item"])?) || positive(&row["Weight"]).is_err() {
            return Err(invalid());
        }
    }
    if stack_ids.len() != 3 || stack_ids != weight_ids {
        return Err(invalid());
    }
    used_items.extend(stack_ids);
    for entry in array(&level["WorldMaterials"], 6)? {
        if entry["Min"].as_i64().is_none_or(|n| n > 8)
            || entry["Max"].as_i64().is_none_or(|n| n < 8)
            || positive(&entry["Rate"]).is_err()
        {
            return Err(invalid());
        }
        used_items.insert(positive(&entry["Item"])?);
    }
    let independent = &array(&level["Independent"], 1)?[0];
    if !monsters.contains(&positive(&independent["Monster"])?) || level.get("StoryStones").is_some()
    {
        return Err(invalid());
    }
    for row in array(&independent["Rows"], 1)? {
        used_items.insert(positive(&row["Id"])?);
        for key in ["R0", "R1", "R2", "R3", "R4"] {
            if row[key].as_f64().is_none_or(|v| !v.is_finite()) {
                return Err(invalid());
            }
        }
    }
    let book_source = &array(&level["Books"]["Sources"], 1)?[0];
    let book_pool = &array(&level["Books"]["Pools"], 1)?[0];
    let book_row = &array(&book_source["Rows"], 1)?[0];
    if !monsters.contains(&positive(&book_source["Monster"])?)
        || book_row["Pool"].as_u64().is_none()
        || book_row["Pool"] != book_pool["Id"]
        || positive(&book_row["Rate"]).is_err()
    {
        return Err(invalid());
    }
    let mut weight_sum = 0i64;
    for choice in array(&book_pool["Choices"], 8)? {
        used_items.insert(positive(&choice["Item"])?);
        weight_sum = weight_sum
            .checked_add(positive(&choice["Weight"])?)
            .ok_or_else(invalid)?;
    }
    if positive(&book_pool["Total"])? != weight_sum || used_items != listed_items {
        return Err(invalid());
    }
    Ok(())
}

fn validate_bytes(artifact: &[u8], directory: &[u8]) -> Result<(), StoreError> {
    if artifact.len() != 19133 || format!("{:x}", Sha256::digest(artifact)) != HASH {
        return Err(invalid());
    }
    let data: Value = serde_json::from_slice(artifact).map_err(|_| invalid())?;
    let directory: Value = serde_json::from_slice(directory).map_err(|_| invalid())?;
    validate_shape(&data, &directory)
}

/// Check the exact pinned metadata without exposing an actor, loot planner,
/// route admission, simulated gameplay state, or any current-owner authority.
pub fn validate_story3147_source_catalog() -> Result<(), StoreError> {
    validate_bytes(ARTIFACT, DIRECTORY)
}

/// Compare a source-room observation's shape against the independently
/// pinned ordinary story catalog. This does not authenticate the file;
/// a production caller would also require the original artifact digest.
/// No room body, runtime actor, movement or admission is produced.
fn validate_story3147_room_observation_shape(bytes: &[u8]) -> Result<(), StoreError> {
    let observation: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let source = verified_directory()?;
    if observation["Schema"] != 1
        || observation["SourceCommit"] != SOURCE_COMMIT
        || observation["Quest"] != 3147
        || observation["Dungeon"] != 6
        || observation["Maze"] != 1
        || observation["First"] != source.layout.first
        || observation["Target"] != source.layout.target
        || observation["Grid"] != serde_json::json!(["BFFFFE"])
    {
        return Err(invalid());
    }
    let grid = observation["Grid"].as_array().ok_or_else(invalid)?;
    let mask = |room: &crate::ordinary3_entry::Ordinary3Cell| -> Option<u8> {
        grid.get(usize::from(room.y))?
            .as_str()?
            .as_bytes()
            .get(usize::from(room.x))?
            .checked_sub(b'A')
    };
    let rows = array(&observation["Rooms"], source.layout.rooms.len())?;
    for (room, observed) in source.layout.rooms.iter().zip(rows) {
        let current_mask = mask(room).ok_or_else(invalid)?;
        let expected_neighbors = source
            .layout
            .rooms
            .iter()
            .filter_map(|candidate| {
                let outgoing = match (
                    i32::from(candidate.x) - i32::from(room.x),
                    i32::from(candidate.y) - i32::from(room.y),
                ) {
                    (1, 0) => 1u8,
                    (0, -1) => 2,
                    (-1, 0) => 4,
                    (0, 1) => 8,
                    _ => 0,
                };
                let incoming = (outgoing >> 2) | ((outgoing & 3) << 2);
                (current_mask & outgoing != 0 && mask(candidate)? & incoming != 0)
                    .then_some(candidate.id)
            })
            .collect::<Vec<_>>();
        let enemies = source
            .placements
            .iter()
            .filter(|actor| actor.map == room.id)
            .count();
        let source_rows = observed["SourceActorRows"].as_u64().ok_or_else(invalid)?;
        let serialized_rows = observed["SerializedActorRows"]
            .as_u64()
            .ok_or_else(invalid)?;
        let body_size = observed["SerializedRoomBytes"]
            .as_u64()
            .ok_or_else(invalid)?;
        let digest = observed["SerializedRoomSha256"]
            .as_str()
            .ok_or_else(invalid)?;
        if observed["Map"] != room.id
            || observed["X"] != room.x
            || observed["Y"] != room.y
            || observed["DoorMask"] != current_mask
            || observed["Neighbors"] != serde_json::json!(expected_neighbors)
            || observed["EnemyCount"].as_u64() != u64::try_from(enemies).ok()
            || source_rows < u64::try_from(enemies).map_err(|_| invalid())?
            || serialized_rows != source_rows
            || serialized_rows > u64::from(u8::MAX)
            || body_size != 23 + 22 * serialized_rows
            || digest.len() != 64
            || !digest
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
        {
            return Err(invalid());
        }
    }
    Ok(())
}

const ROOM_OBSERVATION: &[u8] =
    include_bytes!("../resources/native-entry/story3147-room-observation.json");
const ROOM_OBSERVATION_HASH: &str =
    "d0b14409757a079305d3b1e7c26ed0dc4caccf8ea0ef046ecbf75639c03e9d03";

/// Verify the actual pinned original room-observation artifact. This is
/// read-only metadata: it never returns the original serialized room body.
pub fn validate_story3147_room_observation() -> Result<(), StoreError> {
    if ROOM_OBSERVATION.len() != 1592
        || format!("{:x}", Sha256::digest(ROOM_OBSERVATION)) != ROOM_OBSERVATION_HASH
    {
        return Err(invalid());
    }
    validate_story3147_room_observation_shape(ROOM_OBSERVATION)
}

/// Read-only source room facts. These describe the fixed directory and
/// cannot be used to create a live room or certify a player's admission.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Story3147RoomObservation {
    pub room_index: usize,
    pub actor_count: usize,
    pub boss_count: usize,
    pub first_room: bool,
    pub target_room: bool,
}

/// A placement from the exact original source directory, not a runtime
/// actor, action, reward or combat proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Story3147ActorObservation {
    pub monster: u32,
    pub level: u8,
    pub kind: u8,
}

struct VerifiedDirectory {
    layout: crate::ordinary3_entry::Ordinary3Layout,
    placements: Vec<Placement>,
}

fn verified_directory() -> Result<&'static VerifiedDirectory, StoreError> {
    static CACHE: std::sync::OnceLock<Result<VerifiedDirectory, StoreError>> =
        std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            validate_story3147_source_catalog()?;
            let data: Value = serde_json::from_slice(ARTIFACT).map_err(|_| invalid())?;
            let directory: Value = serde_json::from_slice(DIRECTORY).map_err(|_| invalid())?;
            let route = directory["Layouts"]
                .as_array()
                .ok_or_else(invalid)?
                .iter()
                .find(|layout| layout["Quest"] == 3147)
                .ok_or_else(invalid)?;
            Ok(VerifiedDirectory {
                layout: serde_json::from_value(route.clone()).map_err(|_| invalid())?,
                placements: serde_json::from_value(data["Placements"].clone())
                    .map_err(|_| invalid())?,
            })
        })
        .as_ref()
        .map_err(|error| *error)
}

/// Look up only a room in this independently verified fixed story layout.
pub fn observe_story3147_room(map: u32) -> Result<Option<Story3147RoomObservation>, StoreError> {
    let source = verified_directory()?;
    let Some(room_index) = source.layout.rooms.iter().position(|room| room.id == map) else {
        return Ok(None);
    };
    let actors = source.placements.iter().filter(|actor| actor.map == map);
    Ok(Some(Story3147RoomObservation {
        room_index,
        actor_count: actors.clone().count(),
        boss_count: actors.filter(|actor| actor.kind == 3).count(),
        first_room: map == source.layout.first,
        target_room: map == source.layout.target,
    }))
}

/// Look up one exact placement only in its source room. This does not
/// assert that an actor is loaded, alive, killed, or belongs to a player.
pub fn observe_story3147_actor(
    map: u32,
    actor: u16,
) -> Result<Option<Story3147ActorObservation>, StoreError> {
    let source = verified_directory()?;
    Ok(source
        .placements
        .iter()
        .find(|placement| placement.map == map && placement.actor == actor)
        .map(|placement| Story3147ActorObservation {
            monster: placement.monster,
            level: placement.level,
            kind: placement.kind,
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pinned_room_observation_matches_fixed_source_geometry_and_loading_shape() {
        assert!(validate_story3147_room_observation().is_ok());
        let source: Value = serde_json::from_slice(ROOM_OBSERVATION).unwrap();
        let rooms = source["Rooms"].as_array().unwrap();
        assert_eq!(
            rooms
                .iter()
                .map(|room| room["EnemyCount"].as_u64().unwrap())
                .sum::<u64>(),
            39
        );
        assert_eq!(
            rooms
                .iter()
                .map(|room| room["Neighbors"].as_array().unwrap().len())
                .sum::<usize>(),
            10
        );
        let mut wrong = source.clone();
        wrong["Rooms"][0]["DoorMask"] = serde_json::json!(0);
        assert!(
            validate_story3147_room_observation_shape(&serde_json::to_vec(&wrong).unwrap())
                .is_err()
        );
        let mut wrong = source.clone();
        wrong["Rooms"][0]["SerializedActorRows"] = serde_json::json!(0);
        assert!(
            validate_story3147_room_observation_shape(&serde_json::to_vec(&wrong).unwrap())
                .is_err()
        );
    }

    #[test]
    fn source_lookup_keeps_story_rooms_and_actual_placements_separate() {
        let source = verified_directory().unwrap();
        let directory: Value = serde_json::from_slice(DIRECTORY).unwrap();
        let mut total = 0usize;
        let mut first = 0usize;
        let mut target = 0usize;
        for room in &source.layout.rooms {
            let observed = observe_story3147_room(room.id).unwrap().unwrap();
            let placements = source
                .placements
                .iter()
                .filter(|p| p.map == room.id)
                .collect::<Vec<_>>();
            assert_eq!(observed.actor_count, placements.len());
            total += observed.actor_count;
            first += usize::from(observed.first_room);
            target += usize::from(observed.target_room);
            let wrong_room = source
                .layout
                .rooms
                .iter()
                .find(|other| other.id != room.id)
                .unwrap();
            for placed in placements {
                let found = observe_story3147_actor(room.id, placed.actor)
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    (found.monster, found.level, found.kind),
                    (placed.monster, placed.level, placed.kind)
                );
                assert_eq!(
                    observe_story3147_actor(wrong_room.id, placed.actor).unwrap(),
                    None
                );
            }
        }
        assert_eq!((total, first, target), (39, 1, 1));
        for base in directory["Maps"].as_array().unwrap() {
            let map = u32::try_from(base["Map"].as_u64().unwrap()).unwrap();
            assert_eq!(observe_story3147_room(map).unwrap(), None);
        }
    }

    #[test]
    fn independently_generated_fixed_source_catalog_is_valid() {
        assert!(validate_story3147_source_catalog().is_ok());
        let mut changed = ARTIFACT.to_vec();
        changed[0] = b' ';
        assert!(validate_bytes(&changed, DIRECTORY).is_err());
    }

    #[test]
    fn detached_metadata_rejects_wrong_route_and_provider_scope() {
        let original: Value = serde_json::from_slice(ARTIFACT).unwrap();
        let directory: Value = serde_json::from_slice(DIRECTORY).unwrap();
        for (key, value) in [
            ("Quest", json!(3146)),
            ("Dungeon", json!(3)),
            ("SourceCommit", json!("unverified")),
            ("StoryDropsAllowed", json!(false)),
        ] {
            let mut data = original.clone();
            data[key] = value;
            assert!(validate_shape(&data, &directory).is_err());
        }
        for (key, value) in [
            ("Level", json!(5)),
            ("Monsters", json!([])),
            ("Independent", json!([])),
            ("Items", json!([])),
        ] {
            let mut data = original.clone();
            data["Levels"][0][key] = value;
            assert!(validate_shape(&data, &directory).is_err());
        }
        let mut data = original.clone();
        data["Placements"][0]["Actor"] = data["Placements"][1]["Actor"].clone();
        assert!(validate_shape(&data, &directory).is_err());
        let mut data = original.clone();
        data["Levels"][0]["Books"]["Pools"][0]["Total"] = json!(0);
        assert!(validate_shape(&data, &directory).is_err());
        let mut wrong_directory = directory.clone();
        wrong_directory["Door"]["Level"] = json!(1);
        assert!(validate_shape(&original, &wrong_directory).is_err());
    }
}
