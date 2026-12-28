//! Fixed public C# source observations for the two separate Sky Castle
//! story layouts. This resource is not connected to a host route, player
//! session, movement, actor event, quest admission, or rewards.
use crate::store::StoreError;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, VecDeque},
    sync::OnceLock,
};

const SOURCE: &[u8] = include_bytes!("../resources/native-entry/sky-castle-story-resource.json");
const DIRECTORY: &[u8] = include_bytes!("../resources/native-entry/ordinary-source-directory.json");
const QUESTS: &[u8] = include_bytes!("../resources/native-entry/quest-catalog.json");
const PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const HASH: &str = "af5f7acb85731414f385276fca6ade68a5f16bdb9feb09be585f94024974c1f1";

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
struct Room {
    map: u32,
    x: u8,
    y: u8,
    door_mask: u8,
    neighbors: Vec<u32>,
    enemy_count: usize,
    boss_room: bool,
    actors: Vec<Actor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Layout {
    quest: u32,
    dungeon: u32,
    minimum_level: u16,
    previous: Vec<u32>,
    maze: u8,
    first: u32,
    boss: u32,
    target: u32,
    maps: Vec<Room>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Source {
    schema: u32,
    source_commit: String,
    dungeon: u32,
    layouts: Vec<Layout>,
}

/// Low-volume static summary only. It is never an entry proof.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyCastleStoryObservation {
    pub quest: u32,
    pub maze: u8,
    pub rooms: usize,
    pub actor_rows: usize,
    pub enemy_rows: usize,
    pub directed_links: usize,
}

const EXPECTED: [SkyCastleStoryObservation; 2] = [
    SkyCastleStoryObservation {
        quest: 3163,
        maze: 2,
        rooms: 9,
        actor_rows: 79,
        enemy_rows: 78,
        directed_links: 18,
    },
    SkyCastleStoryObservation {
        quest: 3164,
        maze: 3,
        rooms: 7,
        actor_rows: 60,
        enemy_rows: 59,
        directed_links: 12,
    },
];

fn linked(a: &Room, b: &Room) -> bool {
    let outgoing = match (
        i16::from(b.x) - i16::from(a.x),
        i16::from(b.y) - i16::from(a.y),
    ) {
        (1, 0) => 1,
        (0, -1) => 2,
        (-1, 0) => 4,
        (0, 1) => 8,
        _ => 0,
    };
    let incoming = (outgoing >> 2) | ((outgoing & 3) << 2);
    a.door_mask & outgoing != 0 && b.door_mask & incoming != 0
}

fn one_row<'a>(rows: &'a [Value], key: &str, id: u32) -> Result<&'a Value, StoreError> {
    let mut matches = rows.iter().filter(|row| row[key] == id);
    let row = matches.next().ok_or_else(invalid)?;
    if matches.next().is_some() {
        return Err(invalid());
    }
    Ok(row)
}

fn validate_structure(source: &Source) -> Result<(), StoreError> {
    let directory: Value = serde_json::from_slice(DIRECTORY).map_err(|_| invalid())?;
    let quests: Value = serde_json::from_slice(QUESTS).map_err(|_| invalid())?;
    if source.schema != 1
        || source.source_commit != PIN
        || source.dungeon != 11
        || source.layouts.len() != EXPECTED.len()
        || directory["Schema"] != 1
        || directory["SourceCommit"] != PIN
        || quests["Schema"] != 1
        || quests["Commit"] != PIN
    {
        return Err(invalid());
    }
    let original_dungeon = one_row(
        directory["Entries"].as_array().ok_or_else(invalid)?,
        "Dungeon",
        11,
    )?;
    let original_layouts = original_dungeon["Layouts"].as_array().ok_or_else(invalid)?;
    if original_layouts.len() != 2 {
        return Err(invalid());
    }
    let mut maps_seen = BTreeSet::new();
    for (layout, expected) in source.layouts.iter().zip(EXPECTED) {
        let prior = expected.quest - 1;
        let original = one_row(original_layouts, "Quest", expected.quest)?;
        let quest = one_row(
            quests["Rows"].as_array().ok_or_else(invalid)?,
            "Id",
            expected.quest,
        )?;
        let first = if expected.quest == 3163 { 57879 } else { 57888 };
        let target = if expected.quest == 3163 { 57887 } else { 57894 };
        if layout.quest != expected.quest
            || layout.dungeon != 11
            || layout.maze != expected.maze
            || layout.minimum_level != 17
            || layout.previous != [prior]
            || layout.first != first
            || layout.boss != target
            || layout.target != target
            || original["Dungeon"] != 11
            || original["Maze"] != layout.maze
            || original["First"] != first
            || original["Boss"] != target
            || original["Target"] != target
            || original["Secondary"] != false
            || quest["Min"] != 17
            || quest["Previous"] != serde_json::json!([prior])
            || quest["Grade"] != "`[epic]`"
            || quest["Event"] != 0
            || quest["EventOnly"] != false
            || quest["AccountWide"] != false
            || layout.maps.len() != expected.rooms
            || layout.maps.first().map(|room| room.map) != Some(first)
        {
            return Err(invalid());
        }
        let cells = original["Rooms"].as_array().ok_or_else(invalid)?;
        if cells.len() != layout.maps.len() {
            return Err(invalid());
        }
        let mut coords = BTreeSet::new();
        let mut masks = Vec::new();
        for (room, cell) in layout.maps.iter().zip(cells) {
            if !maps_seen.insert(room.map)
                || !coords.insert((room.x, room.y))
                || cell["Id"] != room.map
                || cell["X"] != room.x
                || cell["Y"] != room.y
                || cell["Layer"] != false
                || room.door_mask == 0
                || room.door_mask > 15
                || room.boss_room != (room.map == layout.target)
            {
                return Err(invalid());
            }
            masks.push(room.door_mask);
            let expected_neighbors: Vec<_> = layout
                .maps
                .iter()
                .filter(|other| linked(room, other))
                .map(|other| other.map)
                .collect();
            if expected_neighbors != room.neighbors {
                return Err(invalid());
            }
            let mut actors = BTreeSet::new();
            for actor in &room.actors {
                if actor.id == 0
                    || actor.code == 0
                    || !actors.insert(actor.id)
                    || actor.level != 20
                    || !matches!(actor.kind, 0 | 3 | 5)
                    || actor.special != 0
                    || actor.boss && (actor.friend || room.map != layout.target)
                {
                    return Err(invalid());
                }
            }
            if room.enemy_count
                != room
                    .actors
                    .iter()
                    .filter(|actor| !actor.friend && actor.special != 1)
                    .count()
                || (room.map == layout.target
                    && room.actors.iter().filter(|actor| actor.boss).count() != 1)
            {
                return Err(invalid());
            }
        }
        masks.sort_unstable();
        let expected_masks: &[u8] = if layout.quest == 3163 {
            &[3, 4, 4, 5, 5, 5, 7, 9, 13]
        } else {
            &[1, 1, 5, 5, 5, 6, 12]
        };
        if masks != expected_masks {
            return Err(invalid());
        }
        let mut visited = BTreeSet::new();
        let mut pending = VecDeque::from([layout.first]);
        // Real source 3163 has a loop; connectivity, not tree shape, is the rule.
        while let Some(map) = pending.pop_front() {
            if !visited.insert(map) {
                continue;
            }
            let room = layout
                .maps
                .iter()
                .find(|room| room.map == map)
                .ok_or_else(invalid)?;
            pending.extend(room.neighbors.iter().copied());
        }
        if visited.len() != expected.rooms
            || !visited.contains(&layout.target)
            || layout
                .maps
                .iter()
                .map(|room| room.actors.len())
                .sum::<usize>()
                != expected.actor_rows
            || layout
                .maps
                .iter()
                .map(|room| room.enemy_count)
                .sum::<usize>()
                != expected.enemy_rows
            || layout
                .maps
                .iter()
                .map(|room| room.neighbors.len())
                .sum::<usize>()
                != expected.directed_links
        {
            return Err(invalid());
        }
    }
    Ok(())
}

fn load() -> Result<&'static Source, StoreError> {
    static CACHE: OnceLock<Result<Source, StoreError>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            if SOURCE.len() != 13331 || format!("{:x}", Sha256::digest(SOURCE)) != HASH {
                return Err(invalid());
            }
            let source: Source = serde_json::from_slice(SOURCE).map_err(|_| invalid())?;
            validate_structure(&source)?;
            Ok(source)
        })
        .as_ref()
        .map_err(|_| invalid())
}

pub fn validate_sky_castle_story_source() -> Result<(), StoreError> {
    load().map(|_| ())
}

pub fn observe_sky_castle_story(
    quest: u32,
) -> Result<Option<SkyCastleStoryObservation>, StoreError> {
    let source = load()?;
    Ok(source
        .layouts
        .iter()
        .find(|layout| layout.quest == quest)
        .map(|layout| SkyCastleStoryObservation {
            quest: layout.quest,
            maze: layout.maze,
            rooms: layout.maps.len(),
            actor_rows: layout.maps.iter().map(|room| room.actors.len()).sum(),
            enemy_rows: layout.maps.iter().map(|room| room.enemy_count).sum(),
            directed_links: layout.maps.iter().map(|room| room.neighbors.len()).sum(),
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_pinned_source_observes_two_distinct_story_layouts() {
        validate_sky_castle_story_source().unwrap();
        for expected in EXPECTED {
            assert_eq!(
                observe_sky_castle_story(expected.quest).unwrap(),
                Some(expected)
            );
        }
        assert_eq!(observe_sky_castle_story(10).unwrap(), None);
        assert_eq!(observe_sky_castle_story(11).unwrap(), None);
        assert_eq!(observe_sky_castle_story(3162).unwrap(), None);
    }

    #[test]
    fn detached_resource_corruption_cannot_pass_static_validation() {
        let original: Value = serde_json::from_slice(SOURCE).unwrap();
        fn rejected(value: Value) {
            if let Ok(source) = serde_json::from_value::<Source>(value) {
                assert!(validate_structure(&source).is_err());
            }
        }
        let mut wrong = original.clone();
        wrong["Layouts"][0]["Maps"][0]["Neighbors"] = serde_json::json!([]);
        rejected(wrong);
        let mut wrong = original.clone();
        wrong["Layouts"][0]["Maps"][0]["Actors"][0]["Level"] = 19.into();
        rejected(wrong);
        let mut wrong = original.clone();
        wrong["Layouts"][1]["Maps"] = original["Layouts"][0]["Maps"].clone();
        rejected(wrong);
        let mut wrong = original;
        wrong["Layouts"][1]["MinimumLevel"] = 1.into();
        rejected(wrong);
    }
}
