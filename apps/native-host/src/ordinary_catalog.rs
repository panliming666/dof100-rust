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
pub const DUNGEON190: &[u8] =
    include_bytes!("../resources/native-entry/ordinary190-source-catalog.json");
pub const DUNGEON191: &[u8] =
    include_bytes!("../resources/native-entry/ordinary191-source-catalog.json");
pub const DUNGEON192: &[u8] =
    include_bytes!("../resources/native-entry/ordinary192-source-catalog.json");
pub const DUNGEON193: &[u8] =
    include_bytes!("../resources/native-entry/ordinary193-source-catalog.json");
pub const DUNGEON194: &[u8] =
    include_bytes!("../resources/native-entry/ordinary194-source-catalog.json");
pub const DIRECTORY: &[u8] =
    include_bytes!("../resources/native-entry/ordinary-source-directory.json");

/// One independently validated source base route per registration. Catalog
/// directory presence never activates a gameplay route by itself.
pub struct AdditionalBase {
    pub dungeon: u32,
    pub monster_level: u8,
    pub metadata: &'static [u8],
}
pub const ADDITIONAL_COUNT: usize = 31;
pub(crate) const SKY_SOURCE_COMMIT: &str = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
pub(crate) fn sky_castle(dungeon: u32) -> bool {
    matches!(dungeon, 10 | 12..=15 | 17)
}
/// Gate 28 uses ordinary monster placements. It is independent of team raid state.
pub(crate) fn anton_hunt(dungeon: u32) -> bool {
    matches!(dungeon, 9595 | 9597 | 9599..=9606)
}
pub(crate) fn hunt_layout(
    dungeon: u32,
) -> Option<&'static dof100_domain::native_ordinary_hunt_route_metadata::LayoutMetadata> {
    if !anton_hunt(dungeon) || !crate::campaign86::k_profile() {
        return None;
    }
    dof100_domain::native_ordinary_hunt_route_metadata::layout(dungeon, 0)
}
const ADDITIONAL: [AdditionalBase; ADDITIONAL_COUNT] = [
    AdditionalBase {
        dungeon: 9595,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9595-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9597,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9597-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9599,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9599-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9600,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9600-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9601,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9601-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9602,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9602-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9603,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9603-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9604,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9604-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9605,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9605-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 9606,
        monster_level: 115,
        metadata: include_bytes!("../resources/native-entry/ordinary9606-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 10,
        monster_level: 20,
        metadata: include_bytes!("../resources/native-entry/ordinary10-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 12,
        monster_level: 21,
        metadata: include_bytes!("../resources/native-entry/ordinary12-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 13,
        monster_level: 22,
        metadata: include_bytes!("../resources/native-entry/ordinary13-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 14,
        monster_level: 23,
        metadata: include_bytes!("../resources/native-entry/ordinary14-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 15,
        monster_level: 25,
        metadata: include_bytes!("../resources/native-entry/ordinary15-source-catalog.json"),
    },
    AdditionalBase {
        dungeon: 17,
        monster_level: 24,
        metadata: include_bytes!("../resources/native-entry/ordinary17-source-catalog.json"),
    },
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
    AdditionalBase {
        dungeon: 190,
        monster_level: 88,
        metadata: DUNGEON190,
    },
    AdditionalBase {
        dungeon: 191,
        monster_level: 88,
        metadata: DUNGEON191,
    },
    AdditionalBase {
        dungeon: 192,
        monster_level: 88,
        metadata: DUNGEON192,
    },
    AdditionalBase {
        dungeon: 193,
        monster_level: 89,
        metadata: DUNGEON193,
    },
    AdditionalBase {
        dungeon: 194,
        monster_level: 89,
        metadata: DUNGEON194,
    },
];
pub fn additional(dungeon: u32) -> Option<(usize, &'static AdditionalBase)> {
    if (sky_castle(dungeon) || anton_hunt(dungeon)) && !crate::campaign86::k_profile() {
        return None;
    }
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
/// Source-proven ordinary district metadata. This does not admit any
/// unregistered circulation, quest route, or additional map in a district.
pub(crate) struct OrdinaryDistrict {
    pub town: u32,
    pub gate: u32,
    pub minimum: u8,
    pub finished: u32,
    pub finished_name: &'static str,
    pub auto_quest: u32,
    pub power_item: i64,
    pub power_weight: i64,
}

pub(crate) fn district(dungeon: u32) -> Option<OrdinaryDistrict> {
    match dungeon {
        101..=104 => Some(OrdinaryDistrict {
            town: 14,
            gate: 19,
            minimum: 81,
            finished: 3697,
            finished_name: "再次前往天界",
            auto_quest: 13050,
            power_item: 3341,
            power_weight: 1500,
        }),
        190..=194 => Some(OrdinaryDistrict {
            town: 22,
            gate: 32,
            minimum: 85,
            finished: 3779,
            finished_name: "胜利之后",
            auto_quest: 13053,
            power_item: 10099829,
            power_weight: 2600,
        }),
        _ => None,
    }
}

/// Only the locations with explicitly registered ordinary base routes are
/// admitted to the native ordinary gate selector synchronization.
pub(crate) fn native_gate_location(town: u32, area: u32) -> bool {
    matches!((town, area), (38, 2) | (14, 2) | (22, 2))
        || ((town, area) == (54, 4) && crate::campaign86::j_profile())
        || (matches!((town, area), (40, 7) | (20, 2)) && crate::campaign86::k_profile())
}

pub fn base_map(dungeon: u32, map: u32) -> Result<bool, StoreError> {
    if let Some(layout) = hunt_layout(dungeon) {
        return Ok(layout.rooms.iter().any(|room| room.map == map));
    }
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
    if let Some(layout) = hunt_layout(dungeon) {
        return Ok(layout.boss_map == map);
    }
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
