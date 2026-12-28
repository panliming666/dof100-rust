//! Source story/circulation directory is evidence and lookup metadata, not
//! permission to open a map. Only separately implemented routes are admitted.
use crate::store::StoreError;
use serde_json::Value;
use std::sync::OnceLock;

pub const SOURCE_COMMIT: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
pub const DUNGEON5: &[u8] =
    include_bytes!("../resources/native-entry/ordinary5-source-catalog.json");
pub const DUNGEON6: &[u8] =
    include_bytes!("../resources/native-entry/ordinary6-source-catalog.json");
pub const DUNGEON7: &[u8] =
    include_bytes!("../resources/native-entry/ordinary7-source-catalog.json");
pub const DUNGEON8: &[u8] =
    include_bytes!("../resources/native-entry/ordinary8-source-catalog.json");
pub const DUNGEON9: &[u8] =
    include_bytes!("../resources/native-entry/ordinary9-source-catalog.json");
pub const DUNGEON1000: &[u8] =
    include_bytes!("../resources/native-entry/ordinary1000-source-catalog.json");
pub const DUNGEON101: &[u8] =
    include_bytes!("../resources/native-entry/ordinary101-source-catalog.json");
pub const DUNGEON102: &[u8] =
    include_bytes!("../resources/native-entry/ordinary102-source-catalog.json");
pub const DUNGEON103: &[u8] =
    include_bytes!("../resources/native-entry/ordinary103-source-catalog.json");
pub const DUNGEON104: &[u8] =
    include_bytes!("../resources/native-entry/ordinary104-source-catalog.json");
pub const DIRECTORY: &[u8] =
    include_bytes!("../resources/native-entry/ordinary-source-directory.json");

/// One independently validated source base route per registration. Catalog
/// directory presence never activates a gameplay route by itself.
pub struct AdditionalBase {
    pub dungeon: u32,
    pub monster_level: u8,
    pub metadata: &'static [u8],
}
pub const ADDITIONAL_COUNT: usize = 10;
const ADDITIONAL: [AdditionalBase; ADDITIONAL_COUNT] = [
    AdditionalBase {
        dungeon: 5,
        monster_level: 6,
        metadata: DUNGEON5,
    },
    AdditionalBase {
        dungeon: 6,
        monster_level: 8,
        metadata: DUNGEON6,
    },
    AdditionalBase {
        dungeon: 7,
        monster_level: 13,
        metadata: DUNGEON7,
    },
    AdditionalBase {
        dungeon: 8,
        monster_level: 15,
        metadata: DUNGEON8,
    },
    AdditionalBase {
        dungeon: 9,
        monster_level: 11,
        metadata: DUNGEON9,
    },
    AdditionalBase {
        dungeon: 1000,
        monster_level: 16,
        metadata: DUNGEON1000,
    },
    AdditionalBase {
        dungeon: 101,
        monster_level: 82,
        metadata: DUNGEON101,
    },
    AdditionalBase {
        dungeon: 102,
        monster_level: 82,
        metadata: DUNGEON102,
    },
    AdditionalBase {
        dungeon: 103,
        monster_level: 83,
        metadata: DUNGEON103,
    },
    AdditionalBase {
        dungeon: 104,
        monster_level: 84,
        metadata: DUNGEON104,
    },
];
pub fn additional(dungeon: u32) -> Option<(usize, &'static AdditionalBase)> {
    ADDITIONAL
        .iter()
        .enumerate()
        .find(|(_, route)| route.dungeon == dungeon)
}
pub fn monster_level(dungeon: u32) -> Option<u8> {
    if dungeon == 3 {
        Some(5)
    } else {
        additional(dungeon).map(|(_, route)| route.monster_level)
    }
}
pub fn source_directory() -> Result<&'static Value, StoreError> {
    static DATA: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let value: Value =
            serde_json::from_slice(DIRECTORY).map_err(|_| StoreError::InvalidRecord)?;
        if value["Schema"] != 1 || value["SourceCommit"] != SOURCE_COMMIT {
            return Err(StoreError::InvalidRecord);
        }
        Ok(value)
    })
    .as_ref()
    .map_err(|error| *error)
}
/// Product support is explicitly narrower than directory membership. These
/// IDs each have their own checked source metadata and real network coverage.
pub fn native_ordinary(dungeon: u32) -> bool {
    dungeon == 3 || additional(dungeon).is_some()
}
/// Only the locations with explicitly registered ordinary base routes are
/// admitted to the native ordinary gate selector synchronization.
pub(crate) fn native_gate_location(town: u32, area: u32) -> bool {
    matches!((town, area), (38, 2) | (14, 2))
}

pub fn base_map(dungeon: u32, map: u32) -> Result<bool, StoreError> {
    if dungeon == 3 {
        return Ok((58548..=58553).contains(&map));
    }
    if additional(dungeon).is_none() {
        return Ok(false);
    }
    let entry = source_directory()?["Entries"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["Dungeon"] == dungeon))
        .ok_or(StoreError::InvalidRecord)?;
    Ok(entry["BaseCells"]
        .as_array()
        .is_some_and(|rooms| rooms.iter().any(|room| room["Id"] == map)))
}
pub fn base_boss(dungeon: u32, map: u32) -> Result<bool, StoreError> {
    if dungeon == 3 {
        return Ok(map == 58553);
    }
    if additional(dungeon).is_none() {
        return Ok(false);
    }
    let entry = source_directory()?["Entries"]
        .as_array()
        .and_then(|rows| rows.iter().find(|row| row["Dungeon"] == dungeon))
        .ok_or(StoreError::InvalidRecord)?;
    Ok(entry["BaseCells"].as_array().is_some_and(|rooms| {
        rooms
            .iter()
            .any(|room| room["Id"] == map && room["Boss"] == true)
    }))
}
