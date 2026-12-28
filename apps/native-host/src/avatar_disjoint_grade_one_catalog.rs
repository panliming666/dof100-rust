//! Immutable, source-pinned metadata for ordinary grade-one avatar disjoint.
//! No user action, item creation, persistence, or host dispatch is provided here.
use crate::{avatar_c99_catalog, store::StoreError};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, sync::OnceLock};

const POOL_HASH: &str = "2a2e414932d6f88507c980874c7b7b694ae48f38704f866afbaafa8295305aa1";
const SOURCE_BYTES: &[u8] =
    include_bytes!("../resources/native-entry/avatar-disjoint-grade-one.json");
pub const SOURCE_COMMIT: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
pub const DRAW_COUNT: usize = 4;
pub const OUTER_BOOSTER: u32 = 490701272;
pub const CHILD_BOOSTER: u32 = 490701269;
pub const OUTER_WEIGHT: u32 = 100;
pub const POOL_COUNT: usize = 40;
pub const VERIFIED_MATERIAL_COUNT: usize = 5_654;
pub const EMBLEM_BAG_RANGE: std::ops::RangeInclusive<u16> = 289..=344;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub struct EmblemRow {
    pub item: u32,
    pub grade: u8,
    pub draw_weight: u32,
    pub category_start: u16,
    pub category_end: u16,
    pub capacity: i64,
    pub colors: Vec<String>,
    pub name: String,
}

#[derive(Debug)]
pub struct Catalog(Vec<EmblemRow>);

impl Catalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static PINNED: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        PINNED
            .get_or_init(|| Self::from_verified_source(SOURCE_BYTES))
            .as_ref()
            .map_err(|e| *e)
    }

    /// Exact bytes from the original source-only metadata producer. The
    /// original runtime pool ordering is significant. An old insertion
    /// whitelist is not the disjoint recipe and cannot filter this pool.
    pub fn from_verified_source(bytes: &[u8]) -> Result<Self, StoreError> {
        if format!("{:x}", Sha256::digest(bytes)) != POOL_HASH {
            return Err(StoreError::InvalidRecord);
        }
        let rows: Vec<EmblemRow> =
            serde_json::from_slice(bytes).map_err(|_| StoreError::InvalidRecord)?;
        let unique: BTreeSet<_> = rows.iter().map(|row| row.item).collect();
        if rows.len() != POOL_COUNT
            || unique.len() != POOL_COUNT
            || rows.iter().any(|row| {
                row.item == 0
                    || row.item == u32::MAX
                    || row.grade != 2
                    || row.draw_weight != OUTER_WEIGHT
                    || row.capacity != i64::from(i32::MAX)
                    || row.category_start != *EMBLEM_BAG_RANGE.start()
                    || row.category_end != *EMBLEM_BAG_RANGE.end()
                    || row.colors.is_empty()
                    || row.colors.iter().any(|color| color.trim().is_empty())
                    || row.name.trim().is_empty()
            })
        {
            return Err(StoreError::InvalidRecord);
        }
        Ok(Self(rows))
    }

    pub fn ordered_rows(&self) -> &[EmblemRow] {
        &self.0
    }

    /// Original inner pool has uniform, positional selection. The outer
    /// group has exactly one child of weight 100; it is not a per-item
    /// variable weight. This merely observes a row, not a draw or award.
    pub fn row_at(&self, offset: usize) -> Option<&EmblemRow> {
        self.0.get(offset)
    }
}

/// Source-only comparison proved exact agreement for 5654 ordinary
/// grade-one templates across all job masks. Do not extrapolate to higher
/// grades, event materials, equipped rows, or unknown items.
pub fn ordinary_material(job: u8, item: u32) -> Result<Option<u8>, StoreError> {
    Ok(avatar_c99_catalog::Catalog::pinned()?
        .material(job, item)
        .and_then(|(part, grade)| (grade == 1).then_some(part)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_original_pool_bytes_and_order() {
        let catalog = Catalog::pinned().unwrap();
        let rows = catalog.ordered_rows();
        assert_eq!(rows.len(), POOL_COUNT);
        let old: serde_json::Value = serde_json::from_str(include_str!(
            "../resources/native-entry/emblem-ordinary.json"
        ))
        .unwrap();
        let insertion = old["Emblems"].as_object().unwrap();
        assert_eq!(
            rows.iter()
                .filter(|row| !insertion.contains_key(&row.item.to_string()))
                .count(),
            3
        );
        for (offset, row) in rows.iter().enumerate() {
            assert_eq!(catalog.row_at(offset), Some(row));
            assert_eq!(row.grade, 2);
            assert_eq!(row.draw_weight, OUTER_WEIGHT);
        }
        assert!(catalog.row_at(POOL_COUNT).is_none());
        assert!(catalog.row_at(usize::MAX).is_none());
    }

    #[test]
    fn exact_source_bytes_reject_any_change_or_reordering() {
        let mut trailing = SOURCE_BYTES.to_vec();
        trailing.push(b' ');
        assert!(Catalog::from_verified_source(&trailing).is_err());
        assert!(Catalog::from_verified_source(&SOURCE_BYTES[..SOURCE_BYTES.len() - 1]).is_err());
        let mut changed = SOURCE_BYTES.to_vec();
        changed[0] ^= 1;
        assert!(Catalog::from_verified_source(&changed).is_err());
        let mut rows: Vec<serde_json::Value> = serde_json::from_slice(SOURCE_BYTES).unwrap();
        rows.swap(0, POOL_COUNT - 1);
        assert!(Catalog::from_verified_source(&serde_json::to_vec(&rows).unwrap()).is_err());
        rows.pop();
        assert!(Catalog::from_verified_source(&serde_json::to_vec(&rows).unwrap()).is_err());
        rows.push(rows[0].clone());
        assert!(Catalog::from_verified_source(&serde_json::to_vec(&rows).unwrap()).is_err());
    }

    #[test]
    fn rejects_unverified_or_incomplete_bytes() {
        assert!(Catalog::from_verified_source(b"[]").is_err());
        assert!(Catalog::from_verified_source(b"{}").is_err());
    }

    #[test]
    fn exact_source_grade_one_material_observation() {
        assert_eq!(ordinary_material(0, 39000).unwrap(), Some(0));
        assert_eq!(ordinary_material(0, 39020).unwrap(), None);
        assert_eq!(ordinary_material(255, 39000).unwrap(), None);
        assert_eq!(ordinary_material(0, 0).unwrap(), None);
    }
}
