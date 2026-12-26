//! Pure synthetic pet-slot display preview, not a storage or movement plan.
//! C# fc0bf97d: CharStore.PetInventorySort.cs 1c0ab26a, PetInventory.cs
//! 5351c2bd and NativePetSortPlanRegression/Program.cs d5f359dc.
//! No role, JSON, BUFF registration, real inventory or external reference
//! is accepted; source-form lookups do not confer gameplay permission.

use crate::{
    native_pet_artifact_metadata::original_pet_artifact_metadata,
    native_pet_form_metadata::{is_original_pet_food_template, original_pet_form_raw_metadata},
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewEvidence {
    CompleteWithoutExternalReferences,
    UnknownOrReferenced,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowEvidence {
    Plain,
    Anchored,
    Unknown,
}

/// Synthetic input labels; never an owned or persisted pet record.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviewRow {
    pub slot: u16,
    pub template: u32,
    pub serial_label: u32,
    pub evidence: RowEvidence,
}

/// A display-only row position. Output keeps original input order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DisplayPosition {
    pub row_ordinal: usize,
    pub original_slot: u16,
    pub preview_slot: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewError {
    UnsupportedEvidence,
    InvalidSlot,
    InvalidIdentity,
    UnknownTemplate,
    DuplicateSlot,
    DuplicateCreatureSerial,
    TooManyRows,
}

fn creature_slot(slot: u16) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}

fn known_template(row: &PreviewRow) -> Result<bool, PreviewError> {
    match row.slot {
        0..=159 | 1000 | 1001 => Ok(original_pet_form_raw_metadata(row.template).is_some()),
        160..=215 | 1027..=1029 => Ok(original_pet_artifact_metadata(row.template).is_some()),
        216..=271 => Ok(is_original_pet_food_template(row.template)),
        _ => Err(PreviewError::InvalidSlot),
    }
}

/// Preview independent placements from a complete closed synthetic observation.
/// Unknown or referenced input is refused rather than rewriting any reference.
/// Only source creature/egg slots 0..=159 may receive new display positions.
pub fn preview_pet_positions(
    evidence: PreviewEvidence,
    rows: &[PreviewRow],
) -> Result<Vec<DisplayPosition>, PreviewError> {
    if evidence != PreviewEvidence::CompleteWithoutExternalReferences {
        return Err(PreviewError::UnsupportedEvidence);
    }
    if rows.len() > 277 {
        return Err(PreviewError::TooManyRows);
    }
    let mut occupied = BTreeSet::new();
    let mut creature_serials = BTreeSet::new();
    let mut pinned = BTreeSet::new();
    let mut plain = Vec::new();
    let mut result = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        if row.evidence == RowEvidence::Unknown {
            return Err(PreviewError::UnsupportedEvidence);
        }
        if row.template == 0 || row.serial_label == 0 {
            return Err(PreviewError::InvalidIdentity);
        }
        if !known_template(row)? {
            return Err(PreviewError::UnknownTemplate);
        }
        if !occupied.insert(row.slot) {
            return Err(PreviewError::DuplicateSlot);
        }
        if creature_slot(row.slot) && !creature_serials.insert(row.serial_label) {
            return Err(PreviewError::DuplicateCreatureSerial);
        }
        result.push(DisplayPosition {
            row_ordinal: index,
            original_slot: row.slot,
            preview_slot: row.slot,
        });
        if row.slot <= 159 {
            match row.evidence {
                RowEvidence::Anchored => {
                    pinned.insert(row.slot);
                }
                RowEvidence::Plain => plain.push((row.slot, index)),
                RowEvidence::Unknown => return Err(PreviewError::UnsupportedEvidence),
            }
        }
    }
    plain.sort_unstable_by_key(|entry| entry.0);
    let free = (0..160).filter(|slot| !pinned.contains(slot));
    for ((_, index), slot) in plain.into_iter().zip(free) {
        result[index].preview_slot = slot;
    }
    Ok(result)
}
