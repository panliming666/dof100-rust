//! Finite fixed-Source directories only; no default category for unknown IDs.
use crate::store::StoreError;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    source_sha256: String,
    directories: BTreeMap<String, usize>,
    entries: Vec<[i64; 3]>,
}
static CATALOG: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();

fn load() -> Result<Catalog, StoreError> {
    let data: Catalog = serde_json::from_str(include_str!(
        "../../resources/native-entry/protection-category-catalog.json"
    ))
    .map_err(|_| StoreError::InvalidRecord)?;
    if data.schema != 1
        || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
        || data.source_sha256.len() != 64
        || !data.source_sha256.bytes().all(|b| b.is_ascii_hexdigit())
        || data.directories
            != BTreeMap::from([
                ("EnchantCards.Items".into(), 1239),
                ("FatiguePotions.Available".into(), 33),
                ("PremiumContracts.Rules".into(), 55),
            ])
        || data.entries.len() != 1327
        || data.entries.iter().any(|row| {
            row[0] <= 0
                || row[0] >= i64::from(u32::MAX)
                || !matches!((row[1], row[2]), (65, 120) | (233, 288))
        })
        || data.entries.windows(2).any(|rows| rows[0][0] >= rows[1][0])
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(data)
}
pub(super) fn lookup(item: i64) -> Result<Option<(i32, i32)>, StoreError> {
    let catalog = CATALOG
        .get_or_init(load)
        .as_ref()
        .map_err(|_| StoreError::InvalidRecord)?;
    Ok(catalog
        .entries
        .binary_search_by_key(&item, |row| row[0])
        .ok()
        .map(|index| {
            let row = catalog.entries[index];
            (row[1] as i32, row[2] as i32)
        }))
}
