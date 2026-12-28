//! Immutable fixed-source Sky Castle story provider observations. These
//! tables are kept separate by quest, and never certify a live actor or
//! authorize a drop. No game dispatch, random draw or reward is implemented.
use crate::{sky_castle_story_resource, store::StoreError};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::OnceLock};

const SOURCE: &[u8] = include_bytes!("../resources/native-entry/sky-castle-story-combat.json");
const ROOMS: &[u8] = include_bytes!("../resources/native-entry/sky-castle-story-resource.json");
const PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const HASH: &str = "b7e6e619816aaeb80c32a5e3904bc2106fbf5fb7f828df8ff19b427fcac84983";
const ROOM_HASH: &str = "af5f7acb85731414f385276fca6ade68a5f16bdb9feb09be585f94024974c1f1";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn keys(row: &Value, expected: &[&str]) -> Result<(), StoreError> {
    let row = row.as_object().ok_or_else(invalid)?;
    if row.len() != expected.len() || !expected.iter().all(|key| row.contains_key(*key)) {
        return Err(invalid());
    }
    Ok(())
}

fn array(value: &Value, len: usize) -> Result<&[Value], StoreError> {
    let rows = value.as_array().ok_or_else(invalid)?;
    if rows.len() != len {
        return Err(invalid());
    }
    Ok(rows)
}

fn uint(value: &Value) -> Result<u64, StoreError> {
    value.as_u64().ok_or_else(invalid)
}

fn positive(value: &Value) -> Result<u64, StoreError> {
    uint(value).and_then(|n| if n != 0 { Ok(n) } else { Err(invalid()) })
}

fn validate_level(level: &Value, codes: &BTreeSet<u64>) -> Result<(), StoreError> {
    keys(
        level,
        &[
            "Schema",
            "SourceCommit",
            "Dungeon",
            "Level",
            "Monsters",
            "StoryDropWithoutAccepted",
            "Rules",
            "StackWeights",
            "WorldMaterials",
            "Independent",
            "Books",
            "Items",
        ],
    )?;
    if level["Schema"] != 1
        || level["SourceCommit"] != PIN
        || level["Dungeon"] != 11
        || level["Level"] != 20
        || level["StoryDropWithoutAccepted"] != false
        || array(&level["Monsters"], 5)?
            .iter()
            .map(positive)
            .collect::<Result<BTreeSet<_>, _>>()?
            != *codes
    {
        return Err(invalid());
    }
    let rules = &level["Rules"];
    keys(
        rules,
        &[
            "Rates",
            "Rarity",
            "Type",
            "Difficulty",
            "Party",
            "Gold",
            "Range",
            "Gear",
            "Stacks",
        ],
    )?;
    for (name, len) in [
        ("Rates", 7),
        ("Rarity", 8),
        ("Type", 20),
        ("Difficulty", 25),
        ("Party", 20),
        ("Gold", 3),
        ("Range", 3),
    ] {
        if !array(&rules[name], len)?
            .iter()
            .all(|value| value.as_f64().is_some_and(|n| n.is_finite() && n >= 0.0))
        {
            return Err(invalid());
        }
    }
    let range = array(&rules["Range"], 3)?;
    let lower = 20_u64
        .checked_sub(uint(&range[1])?)
        .ok_or_else(invalid)?
        .max(1);
    let upper = 20_u64.checked_add(uint(&range[2])?).ok_or_else(invalid)?;
    let mut item_ids = BTreeSet::new();
    let mut stack_ids = BTreeSet::new();
    for (key, len, width) in [("Gear", 525, 5), ("Stacks", 4, 3)] {
        let mut local_ids = BTreeSet::new();
        for row in array(&rules[key], len)? {
            let fields = array(row, width)?;
            let id = positive(&fields[0])?;
            if !local_ids.insert(id)
                || !(lower..upper).contains(&uint(&fields[1])?)
                || !fields.iter().all(|field| field.as_u64().is_some())
            {
                return Err(invalid());
            }
            item_ids.insert(id);
        }
        if key == "Stacks" {
            stack_ids = local_ids;
        }
    }
    let mut weighted = BTreeSet::new();
    for row in array(&level["StackWeights"], 4)? {
        keys(row, &["Item", "Weight"])?;
        positive(&row["Weight"])?;
        if !weighted.insert(positive(&row["Item"])?) {
            return Err(invalid());
        }
    }
    if weighted != stack_ids {
        return Err(invalid());
    }
    for row in array(&level["WorldMaterials"], 12)? {
        keys(row, &["Item", "Min", "Max", "Rate"])?;
        if uint(&row["Min"])? > 20 || uint(&row["Max"])? < 20 {
            return Err(invalid());
        }
        positive(&row["Rate"])?;
        item_ids.insert(positive(&row["Item"])?);
    }
    for row in array(&level["Independent"], 1)? {
        keys(row, &["Monster", "Rows"])?;
        if !codes.contains(&positive(&row["Monster"])?) {
            return Err(invalid());
        }
        for reward in array(&row["Rows"], 1)? {
            keys(reward, &["Id", "R0", "R1", "R2", "R3", "R4"])?;
            for name in ["R0", "R1", "R2", "R3", "R4"] {
                uint(&reward[name])?;
            }
            item_ids.insert(positive(&reward["Id"])?);
        }
    }
    let books = &level["Books"];
    keys(books, &["Sources", "Pools"])?;
    let mut book_monsters = BTreeSet::new();
    let mut referenced = BTreeSet::new();
    for row in array(&books["Sources"], 2)? {
        keys(row, &["Monster", "Rows"])?;
        let monster = positive(&row["Monster"])?;
        if !codes.contains(&monster) || !book_monsters.insert(monster) {
            return Err(invalid());
        }
        for entry in row["Rows"]
            .as_array()
            .filter(|rows| !rows.is_empty())
            .ok_or_else(invalid)?
        {
            keys(entry, &["Rate", "Pool"])?;
            positive(&entry["Rate"])?;
            referenced.insert(uint(&entry["Pool"])?);
        }
    }
    let mut found_pools = BTreeSet::new();
    for pool in array(&books["Pools"], 1)? {
        keys(pool, &["Id", "Total", "Choices"])?;
        found_pools.insert(uint(&pool["Id"])?);
        let mut total = 0_u64;
        for choice in array(&pool["Choices"], 8)? {
            keys(choice, &["Item", "Weight"])?;
            item_ids.insert(positive(&choice["Item"])?);
            total = total
                .checked_add(positive(&choice["Weight"])?)
                .ok_or_else(invalid)?;
        }
        if total != positive(&pool["Total"])? {
            return Err(invalid());
        }
    }
    if referenced != found_pools {
        return Err(invalid());
    }
    let mut actual_items = BTreeSet::new();
    for row in array(&level["Items"], 550)? {
        keys(row, &["Item", "Durability"])?;
        if !actual_items.insert(positive(&row["Item"])?)
            || uint(&row["Durability"])? > u64::from(u16::MAX)
        {
            return Err(invalid());
        }
    }
    if actual_items != item_ids {
        return Err(invalid());
    }
    Ok(())
}

fn validate_structure(data: &Value) -> Result<(), StoreError> {
    sky_castle_story_resource::validate_sky_castle_story_source()?;
    let rooms: Value = serde_json::from_slice(ROOMS).map_err(|_| invalid())?;
    keys(
        data,
        &[
            "Schema",
            "SourceCommit",
            "Dungeon",
            "RoomResourceSha256",
            "Layouts",
        ],
    )?;
    if data["Schema"] != 1
        || data["SourceCommit"] != PIN
        || data["Dungeon"] != 11
        || data["RoomResourceSha256"] != ROOM_HASH
    {
        return Err(invalid());
    }
    let layouts = array(&data["Layouts"], 2)?;
    let room_layouts = array(&rooms["Layouts"], 2)?;
    for ((route, observed), (quest, maze, room_count, actor_count)) in layouts
        .iter()
        .zip(room_layouts)
        .zip([(3163, 2, 9, 78), (3164, 3, 7, 59)])
    {
        keys(
            route,
            &[
                "Quest",
                "Dungeon",
                "Maze",
                "Level",
                "Placements",
                "StoryDropsAllowed",
                "Levels",
            ],
        )?;
        if route["Quest"] != quest
            || observed["Quest"] != quest
            || route["Maze"] != maze
            || route["Dungeon"] != 11
            || route["Level"] != 20
            || route["StoryDropsAllowed"] != true
        {
            return Err(invalid());
        }
        // Independently derived original actor rows are from this exact
        // source layout only; no other quest or base map contributes.
        let placements = array(&route["Placements"], actor_count)?;
        let mut original = Vec::new();
        for room in array(&observed["Maps"], room_count)? {
            for actor in room["Actors"].as_array().ok_or_else(invalid)? {
                if actor["Friend"] == false && actor["Special"] != 1 {
                    original.push((
                        uint(&room["Map"])?,
                        uint(&actor["Id"])?,
                        uint(&actor["Code"])?,
                        uint(&actor["Level"])?,
                        uint(&actor["Kind"])?,
                    ));
                }
            }
        }
        if original.len() != actor_count {
            return Err(invalid());
        }
        let mut codes = BTreeSet::new();
        for (row, expected) in placements.iter().zip(original) {
            keys(row, &["Map", "Actor", "Monster", "Level", "Kind"])?;
            let actual = (
                uint(&row["Map"])?,
                uint(&row["Actor"])?,
                uint(&row["Monster"])?,
                uint(&row["Level"])?,
                uint(&row["Kind"])?,
            );
            if actual != expected || actual.3 != 20 || !matches!(actual.4, 0 | 3) {
                return Err(invalid());
            }
            codes.insert(actual.2);
        }
        if codes.len() != 5 {
            return Err(invalid());
        }
        validate_level(&array(&route["Levels"], 1)?[0], &codes)?;
    }
    Ok(())
}

fn load() -> Result<&'static Value, StoreError> {
    static CACHE: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            if SOURCE.len() != 72976
                || format!("{:x}", Sha256::digest(SOURCE)) != HASH
                || format!("{:x}", Sha256::digest(ROOMS)) != ROOM_HASH
            {
                return Err(invalid());
            }
            let data: Value = serde_json::from_slice(SOURCE).map_err(|_| invalid())?;
            validate_structure(&data)?;
            Ok(data)
        })
        .as_ref()
        .map_err(|_| invalid())
}

/// Static source parity only, not a live drop observation.
pub fn validate_sky_castle_story_combat_source() -> Result<(), StoreError> {
    load().map(|_| ())
}

/// Low-volume observation; none for an unrelated or base route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkyCastleCombatObservation {
    pub quest: u32,
    pub level: u32,
    pub actors: usize,
    pub monster_codes: usize,
    pub item_rows: usize,
}

pub fn observe_sky_castle_combat(
    quest: u32,
) -> Result<Option<SkyCastleCombatObservation>, StoreError> {
    let data = load()?;
    let Some(route) = array(&data["Layouts"], 2)?
        .iter()
        .find(|route| route["Quest"] == quest)
    else {
        return Ok(None);
    };
    let level = &array(&route["Levels"], 1)?[0];
    Ok(Some(SkyCastleCombatObservation {
        quest,
        level: 20,
        actors: route["Placements"].as_array().ok_or_else(invalid)?.len(),
        monster_codes: level["Monsters"].as_array().ok_or_else(invalid)?.len(),
        item_rows: level["Items"].as_array().ok_or_else(invalid)?.len(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_fixed_provider_observations_stay_in_their_own_story() {
        validate_sky_castle_story_combat_source().unwrap();
        for (quest, actors) in [(3163, 78), (3164, 59)] {
            assert_eq!(
                observe_sky_castle_combat(quest).unwrap(),
                Some(SkyCastleCombatObservation {
                    quest,
                    level: 20,
                    actors,
                    monster_codes: 5,
                    item_rows: 550,
                })
            );
        }
        assert_eq!(observe_sky_castle_combat(11).unwrap(), None);
        assert_eq!(observe_sky_castle_combat(10).unwrap(), None);
    }

    #[test]
    fn detached_cross_story_and_provider_corruption_is_rejected() {
        let source: Value = serde_json::from_slice(SOURCE).unwrap();
        let mut wrong = source.clone();
        wrong["Layouts"][0]["Placements"][0] = source["Layouts"][1]["Placements"][0].clone();
        assert!(validate_structure(&wrong).is_err());
        let mut wrong = source.clone();
        wrong["Layouts"][0]["Levels"][0]["Independent"][0]["Monster"] = 0.into();
        assert!(validate_structure(&wrong).is_err());
        let mut wrong = source.clone();
        wrong["Layouts"][1]["Levels"][0]["Books"]["Pools"][0]["Total"] = 0.into();
        assert!(validate_structure(&wrong).is_err());
        let mut wrong = source;
        wrong["Layouts"][1]["Levels"][0]["Items"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(validate_structure(&wrong).is_err());
    }
}
