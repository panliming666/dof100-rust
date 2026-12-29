//! fd72's narrowly defined zero-credit disposal exception. Eligibility never
//! substitutes for the original sale's slot, locks, quantity or transaction.
use crate::{craft::CraftState, store::StoreError};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
#[cfg(test)]
#[path = "temporary_relic_sale/publication_tests.rs"]
mod publication_tests;
#[cfg(test)]
#[path = "temporary_relic_sale/store_tests.rs"]
mod store_tests;

const HASH: &str = "e1243a2b1a79c20499f325fca2490a663f33f1f4611d778df51959020f376c24";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    item: i64,
    price: i32,
    category: i32,
    equipment: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    profile: String,
    items: Vec<Item>,
    excluded: Vec<Item>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Option<Catalog>> = OnceLock::new();
    DATA.get_or_init(|| {
        let bytes = include_bytes!("../resources/native-entry/temporary-relic-sale-fd72.json");
        if format!("{:x}", Sha256::digest(bytes)) != HASH {
            return None;
        }
        let data: Catalog = serde_json::from_slice(bytes).ok()?;
        if data.schema != 1
            || data.source_commit != SOURCE
            || data.profile != "isolated-original-factory-no-mod-overrides"
            || data.items.len() != 69
            || data.excluded.len() != 8
            || data
                .items
                .iter()
                .any(|item| !item.equipment || item.category != 9)
            || data
                .items
                .windows(2)
                .any(|pair| pair[0].item >= pair[1].item)
            || data.items.iter().filter(|item| item.price <= 0).count() != 25
            || data
                .excluded
                .iter()
                .any(|item| item.equipment || item.price != 0 || item.category != 9)
        {
            return None;
        }
        Some(data)
    })
    .as_ref()
    .ok_or(StoreError::InvalidRecord)
}

pub(crate) fn free_relic(
    item: i64,
    gear: bool,
    unit: i32,
    craft: Option<&CraftState>,
    now: i64,
) -> Result<bool, StoreError> {
    if !gear || unit > 0 {
        return Ok(false);
    }
    if !craft.is_some_and(|craft| {
        craft.item == item && craft.growth_until > 0 && craft.growth_until > now
    }) {
        return Ok(false);
    }
    Ok(catalog()?
        .items
        .binary_search_by_key(&item, |item| item.item)
        .is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "actual fd72 GrowingRelic and EquipmentMetadata complete classification"]
    fn actual_fd72_temporary_relic_sale_catalog_matches_source() {
        let bytes =
            std::fs::read(std::env::var("CSHARP_RELIC_SALE_METADATA_JSON").unwrap()).unwrap();
        assert!(bytes.len() < 1_048_576);
        let source: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let native: serde_json::Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/temporary-relic-sale-fd72.json"
        ))
        .unwrap();
        assert_eq!(
            native, source,
            "all actual classification and negative controls"
        );
        assert_eq!(catalog().unwrap().items.len(), 69);
        println!("NATIVE_TEMPORARY_RELIC_CATALOG_PASS relics=69 free=25 excluded=8");
    }
    #[test]
    fn original_fd72_relic_catalog_and_strict_instance_predicate() {
        let data = catalog().unwrap();
        let now = 1_800_000_000;
        let mut free = 0;
        for item in &data.items {
            let craft = CraftState {
                item: item.item,
                growth_until: now + 3600,
                ..CraftState::default()
            };
            assert_eq!(
                free_relic(item.item, true, item.price, Some(&craft), now).unwrap(),
                item.price <= 0
            );
            if item.price > 0 {
                continue;
            }
            free += 1;
            assert!(!free_relic(item.item, false, item.price, Some(&craft), now).unwrap());
            assert!(!free_relic(item.item, true, 1, Some(&craft), now).unwrap());
            assert!(!free_relic(item.item, true, item.price, None, now).unwrap());
            let wrong = CraftState {
                item: item.item + 1,
                ..craft.clone()
            };
            assert!(!free_relic(item.item, true, item.price, Some(&wrong), now).unwrap());
            for end in [-1, 0, now - 1, now] {
                let expired = CraftState {
                    growth_until: end,
                    ..craft.clone()
                };
                assert!(!free_relic(item.item, true, item.price, Some(&expired), now).unwrap());
            }
        }
        for item in &data.excluded {
            let craft = CraftState {
                item: item.item,
                growth_until: now + 3600,
                ..CraftState::default()
            };
            assert!(!free_relic(item.item, true, 0, Some(&craft), now).unwrap());
        }
        assert_eq!(free, 25);
    }
}
