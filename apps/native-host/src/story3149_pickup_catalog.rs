//! Actual fixed source 3149 pickup rule observation only.
//! The artifact describes placement/period metadata, never live ground,
//! current ownership, receipt authority, or a grant.
use crate::{ordinary_catalog::SOURCE_COMMIT, store::StoreError};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const ARTIFACT: &[u8] = include_bytes!("../resources/native-entry/story3149-pickup-catalog.json");
const COMBAT: &[u8] = include_bytes!("../resources/native-entry/story3149-combat-catalog.json");
const HASH: &str = "70806cba94951522a457f16b39066ac6e6243411b718c83a9f3ff951a5788956";
const COMBAT_HASH: &str = "74b428e4dd4c4e9aa97231ff51c25aacd25532331c3e09efdf97b61f54b11cf1";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn shape(data: &Value, combat: &Value) -> Result<(), StoreError> {
    if data["Schema"] != 1
        || data["SourceCommit"] != SOURCE_COMMIT
        || data["Dungeon"] != 7
        || data["Quest"] != 3149
        || data["Level"] != 13
        || data["CombatCatalogSha256"] != COMBAT_HASH
    {
        return Err(invalid());
    }
    let rows = data["Items"].as_array().ok_or_else(invalid)?;
    let originals = combat["Levels"][0]["Items"]
        .as_array()
        .ok_or_else(invalid)?;
    if rows.len() != 379 || originals.len() != 379 {
        return Err(invalid());
    }
    let mut ids = BTreeSet::new();
    let mut ranges = BTreeMap::new();
    let (mut timed, mut equipment, mut separate) = (0, 0, 0);
    for row in rows {
        let item = row["Item"]
            .as_i64()
            .filter(|id| *id > 0)
            .ok_or_else(invalid)?;
        let start = row["Start"].as_u64().ok_or_else(invalid)?;
        let end = row["End"].as_u64().ok_or_else(invalid)?;
        let days = row["VoucherDays"].as_i64().ok_or_else(invalid)?;
        let copy = row["SeparateCopies"].as_bool().ok_or_else(invalid)?;
        if !ids.insert(item)
            || !matches!((start, end), (9, 64) | (65, 120) | (121, 176) | (233, 288))
            || !matches!(days, 0 | 14)
            || days != i64::from(crate::period_inventory::voucher_days(item))
            || (days == 14 && (!copy || (start, end) != (65, 120)))
            || row["SharedStone"] != false
            || row["Rarity"] == 7
            || row["StackCapacity"].as_i64().is_none_or(|n| n <= 0)
            || !originals.iter().any(|original| {
                original["Item"] == item && original["Durability"] == row["Durability"]
            })
        {
            return Err(invalid());
        }
        *ranges.entry((start, end)).or_insert(0usize) += 1;
        timed += usize::from(days == 14);
        equipment += usize::from(row["Equipment"].as_bool().ok_or_else(invalid)?);
        separate += usize::from(copy);
    }
    if ranges
        != BTreeMap::from([
            ((9, 64), 357),
            ((65, 120), 14),
            ((121, 176), 6),
            ((233, 288), 2),
        ])
        || (timed, equipment, separate) != (8, 157, 365)
    {
        return Err(invalid());
    }
    Ok(())
}
fn verify(bytes: &[u8]) -> Result<(), StoreError> {
    crate::story3149_catalog::validate_story3149_source_catalog()?;
    if bytes.len() != 68552 || format!("{:x}", Sha256::digest(bytes)) != HASH {
        return Err(invalid());
    }
    let data = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let combat = serde_json::from_slice(COMBAT).map_err(|_| invalid())?;
    shape(&data, &combat)
}
pub fn validate_story3149_pickup_catalog() -> Result<(), StoreError> {
    verify(ARTIFACT)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_source_item_period_and_group_shape() {
        assert!(validate_story3149_pickup_catalog().is_ok());
        let data: Value = serde_json::from_slice(ARTIFACT).unwrap();
        let combat: Value = serde_json::from_slice(COMBAT).unwrap();
        let mut wrong = data.clone();
        wrong["Items"][0]["StackCapacity"] = serde_json::json!(0);
        assert!(shape(&wrong, &combat).is_err());
        let mut wrong = data;
        wrong["Items"][0]["SharedStone"] = serde_json::json!(true);
        assert!(shape(&wrong, &combat).is_err());
    }
}
