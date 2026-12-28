//! Static fixed-source ordinary Sky Castle room metadata only. No route
//! dispatch, entry eligibility, live actor, movement, or reward is implemented.
use crate::store::StoreError;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, VecDeque},
    sync::OnceLock,
};

const PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const HASH: &str = "7dd5e451dd517336eb2cab7a3ad1d34d7f09a08af42171879c3ab5bf045f6836";
const SOURCE: &[u8] = include_bytes!("../resources/native-entry/sky-castle-base10-resource.json");
const DIRECTORY: &[u8] = include_bytes!("../resources/native-entry/ordinary-source-directory.json");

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
    boss: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Cell {
    map: u32,
    index: usize,
    x: u8,
    y: u8,
    enemy_count: usize,
    boss_room: bool,
    actors: Vec<Actor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Room {
    cell: Cell,
    neighbors: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Source {
    schema: u32,
    source_commit: String,
    dungeon: u32,
    entry_kind: String,
    gate: Value,
    first_map: u32,
    experience_level: u16,
    clear_experience: Vec<u32>,
    rooms: Vec<Room>,
}

/// Static low-volume observation; never an entry or combat witness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyCastleBaseObservation {
    pub rooms: usize,
    pub actors: usize,
    pub directed_links: usize,
    pub experience_level: u16,
}

fn validate_structure(source: &Source) -> Result<(), StoreError> {
    let directory: Value = serde_json::from_slice(DIRECTORY).map_err(|_| invalid())?;
    if source.schema != 1
        || source.source_commit != PIN
        || source.dungeon != 10
        || source.entry_kind != "SkyCastleDedicatedOrdinary"
        || source.gate != serde_json::json!({"Id":185,"Level":17,"Finished":3161,"Alternative":0})
        || source.first_map != 58597
        || source.experience_level != 20
        || source.clear_experience != [16864, 25946, 32432, 38919, 51892]
        || source.rooms.len() != 8
        || directory["Schema"] != 1
        || directory["SourceCommit"] != PIN
    {
        return Err(invalid());
    }
    let mut gates = directory["Gates"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter(|gate| gate["Town"] == 40 && gate["Area"] == 7);
    if gates.next().ok_or_else(invalid)?["Gate"] != source.gate || gates.next().is_some() {
        return Err(invalid());
    }
    let entries = directory["Entries"].as_array().ok_or_else(invalid)?;
    let mut original = entries.iter().filter(|entry| entry["Dungeon"] == 10);
    let original_entry = original
        .next()
        .filter(|entry| entry["Door"].is_null())
        .ok_or_else(invalid)?;
    if original.next().is_some() {
        return Err(invalid());
    }
    let original = original_entry;
    if original["FirstMap"] != source.first_map
        || original["ExperienceLevel"] != source.experience_level
        || original["ClearExperience"] != serde_json::json!(source.clear_experience)
        || ![
            "Special",
            "Tutorial",
            "FreeEntry",
            "NoCombatExp",
            "NoResultCard",
        ]
        .iter()
        .all(|name| original[*name] == false)
    {
        return Err(invalid());
    }
    let base = original["BaseCells"].as_array().ok_or_else(invalid)?;
    if base.len() != source.rooms.len() {
        return Err(invalid());
    }
    let mut seen = BTreeSet::new();
    let mut coords = BTreeSet::new();
    let expected_enemies = [4, 7, 11, 8, 6, 12, 20, 10];
    for (index, ((room, expected), enemy_count)) in source
        .rooms
        .iter()
        .zip(base)
        .zip(expected_enemies)
        .enumerate()
    {
        let cell = &room.cell;
        if cell.index != index
            || !seen.insert(cell.map)
            || !coords.insert((cell.x, cell.y))
            || expected["Id"] != cell.map
            || expected["ResolvedMap"] != cell.map
            || expected["Index"] != index
            || expected["ResolvedIndex"] != index
            || expected["KnownCoordinates"] != true
            || expected["X"] != cell.x
            || expected["Y"] != cell.y
            || expected["MonsterCount"] != enemy_count
            || cell.enemy_count != enemy_count
            || cell.actors.len() != enemy_count
            || expected["Boss"] != cell.boss_room
            || cell.boss_room != (index == 7)
        {
            return Err(invalid());
        }
        let expected_neighbors: Vec<_> = source
            .rooms
            .iter()
            .filter(|next| {
                (i16::from(next.cell.x) - i16::from(cell.x)).abs()
                    + (i16::from(next.cell.y) - i16::from(cell.y)).abs()
                    == 1
            })
            .map(|next| next.cell.map)
            .collect();
        if room.neighbors != expected_neighbors {
            return Err(invalid());
        }
        let mut actors = BTreeSet::new();
        for actor in &cell.actors {
            if actor.id == 0
                || actor.code == 0
                || !actors.insert(actor.id)
                || actor.level != 20
                || actor.friend
                || actor.special != 0
                || actor.kind != if actor.boss { 3 } else { 0 }
                || actor.boss && !cell.boss_room
            {
                return Err(invalid());
            }
        }
        if cell.actors.iter().filter(|actor| actor.boss).count()
            != if cell.boss_room { 1 } else { 0 }
        {
            return Err(invalid());
        }
    }
    // Exclude the distinct secondary layout and both dungeon-11 story
    // layouts independently using the original public-source directory.
    for id in [10, 11] {
        let entry = entries
            .iter()
            .find(|entry| entry["Dungeon"] == id)
            .ok_or_else(invalid)?;
        for layout in entry["Layouts"].as_array().ok_or_else(invalid)? {
            for cell in layout["Rooms"].as_array().ok_or_else(invalid)? {
                let map = cell["Id"]
                    .as_u64()
                    .and_then(|id| u32::try_from(id).ok())
                    .ok_or_else(invalid)?;
                if seen.contains(&map) {
                    return Err(invalid());
                }
            }
        }
    }
    let mut visited = BTreeSet::new();
    let mut pending = VecDeque::from([source.first_map]);
    while let Some(map) = pending.pop_front() {
        if visited.insert(map) {
            let room = source
                .rooms
                .iter()
                .find(|room| room.cell.map == map)
                .ok_or_else(invalid)?;
            pending.extend(room.neighbors.iter().copied());
        }
    }
    if visited != seen
        || source
            .rooms
            .iter()
            .map(|room| room.neighbors.len())
            .sum::<usize>()
            != 14
    {
        return Err(invalid());
    }
    Ok(())
}

fn load() -> Result<&'static Source, StoreError> {
    static CACHE: OnceLock<Result<Source, StoreError>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            if SOURCE.len() != 7503 || format!("{:x}", Sha256::digest(SOURCE)) != HASH {
                return Err(invalid());
            }
            let source: Source = serde_json::from_slice(SOURCE).map_err(|_| invalid())?;
            validate_structure(&source)?;
            Ok(source)
        })
        .as_ref()
        .map_err(|_| invalid())
}

pub fn validate_sky_castle_base_source() -> Result<(), StoreError> {
    load().map(|_| ())
}

pub fn observe_sky_castle_base(
    dungeon: u32,
) -> Result<Option<SkyCastleBaseObservation>, StoreError> {
    let source = load()?;
    if dungeon != source.dungeon {
        return Ok(None);
    }
    Ok(Some(SkyCastleBaseObservation {
        rooms: source.rooms.len(),
        actors: source.rooms.iter().map(|room| room.cell.actors.len()).sum(),
        directed_links: source.rooms.iter().map(|room| room.neighbors.len()).sum(),
        experience_level: source.experience_level,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_fixed_ordinary_base_resource_is_not_a_story() {
        validate_sky_castle_base_source().unwrap();
        assert_eq!(
            observe_sky_castle_base(10).unwrap(),
            Some(SkyCastleBaseObservation {
                rooms: 8,
                actors: 78,
                directed_links: 14,
                experience_level: 20,
            })
        );
        assert_eq!(observe_sky_castle_base(11).unwrap(), None);
    }

    #[test]
    fn detached_resource_corruption_cannot_be_recognized_as_source() {
        let original: Value = serde_json::from_slice(SOURCE).unwrap();
        fn rejected(value: Value) {
            if let Ok(source) = serde_json::from_value::<Source>(value) {
                assert!(validate_structure(&source).is_err());
            }
        }
        let mut wrong = original.clone();
        wrong["Dungeon"] = 11.into();
        rejected(wrong);
        let mut wrong = original.clone();
        wrong["Rooms"][0]["Neighbors"] = serde_json::json!([]);
        rejected(wrong);
        let mut wrong = original.clone();
        wrong["Rooms"][0]["Cell"]["Actors"][0]["Level"] = 19.into();
        rejected(wrong);
        let mut wrong = original;
        wrong["Gate"]["Finished"] = 0.into();
        rejected(wrong);
    }
}
