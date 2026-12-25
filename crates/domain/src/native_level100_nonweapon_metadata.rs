//! Read-only original level-100 non-weapon equipment source metadata.
//! Only the two actual raw source tables' intersection; no MOD fallback,
//! equipment eligibility, prices, asset changes, or role state.

#[path = "native_level100_nonweapon_metadata_data.rs"]
mod data;

pub const SOURCE_LEVEL: u8 = 100;
pub const SOURCE_ROW_COUNT: usize = 3023;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Level100EquipmentMetadata {
    pub item_template: u32,
    pub source_level: u8,
    pub source_slot: u8,
    /// Original rarity number; not an interpreted display category.
    pub raw_rarity: u8,
}

fn describe((item_template, source_slot, raw_rarity): (u32, u8, u8)) -> Level100EquipmentMetadata {
    Level100EquipmentMetadata {
        item_template,
        source_level: SOURCE_LEVEL,
        source_slot,
        raw_rarity,
    }
}

/// Exactly the source rows in ascending item ID order.
pub fn entries() -> impl ExactSizeIterator<Item = Level100EquipmentMetadata> {
    data::ROWS.iter().copied().map(describe)
}

/// Unknown and out-of-scope IDs return None, never a guessed source field.
pub fn metadata(item_template: u32) -> Option<Level100EquipmentMetadata> {
    let index = data::ROWS
        .binary_search_by_key(&item_template, |row| row.0)
        .ok()?;
    Some(describe(data::ROWS[index]))
}
