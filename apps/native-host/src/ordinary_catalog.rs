//! Source story/circulation directory is evidence and lookup metadata, not
//! permission to open a map. Only separately implemented routes are admitted.
use crate::store::StoreError;
use serde_json::Value;
use std::sync::OnceLock;

pub const SOURCE_COMMIT: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
pub const DUNGEON5: &[u8] =
    include_bytes!("../resources/native-entry/ordinary5-source-catalog.json");
pub const DIRECTORY: &[u8] =
    include_bytes!("../resources/native-entry/ordinary-source-directory.json");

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
    matches!(dungeon, 3 | 5)
}
pub fn base_map(dungeon: u32, map: u32) -> Result<bool, StoreError> {
    if dungeon == 3 {
        return Ok((58548..=58553).contains(&map));
    }
    if dungeon != 5 {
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
    if dungeon != 5 {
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
