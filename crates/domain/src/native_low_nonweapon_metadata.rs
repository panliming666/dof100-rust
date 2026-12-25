//! Read-only source nonweapon item metadata, raw levels 0..69.
//! Raw level zero is an observed source number, not a wear requirement.
//! No equipment eligibility, stage availability, prices, or role state.

#[path = "native_low_nonweapon_metadata_1.rs"]
mod part1;
#[path = "native_low_nonweapon_metadata_2.rs"]
mod part2;
#[path = "native_low_nonweapon_metadata_3.rs"]
mod part3;
#[path = "native_low_nonweapon_metadata_4.rs"]
mod part4;
#[path = "native_low_nonweapon_metadata_5.rs"]
mod part5;
#[path = "native_low_nonweapon_metadata_6.rs"]
mod part6;
#[path = "native_low_nonweapon_metadata_7.rs"]
mod part7;
#[path = "native_low_nonweapon_metadata_8.rs"]
mod part8;

pub const SOURCE_ROW_COUNT: usize = 19_639;

type RawRow = (u8, u32, u8, u8);
const PARTS: [&[RawRow]; 8] = [
    part1::ROWS,
    part2::ROWS,
    part3::ROWS,
    part4::ROWS,
    part5::ROWS,
    part6::ROWS,
    part7::ROWS,
    part8::ROWS,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LowEquipmentMetadata {
    pub source_level: u8,
    pub item_template: u32,
    pub source_slot: u8,
    pub raw_rarity: u8,
}

fn describe(
    (source_level, item_template, source_slot, raw_rarity): RawRow,
) -> LowEquipmentMetadata {
    LowEquipmentMetadata {
        source_level,
        item_template,
        source_slot,
        raw_rarity,
    }
}

fn source_slices(source_level: u8) -> Option<impl Iterator<Item = &'static [RawRow]>> {
    if source_level > 69 {
        return None;
    }
    Some(PARTS.into_iter().map(move |part| {
        let start = part.partition_point(|r| r.0 < source_level);
        let end = part.partition_point(|r| r.0 <= source_level);
        &part[start..end]
    }))
}

/// Exact source count for every raw level 0..69. Within this audited
/// range a zero count is known; outside it returns None.
pub fn source_count(source_level: u8) -> Option<usize> {
    Some(source_slices(source_level)?.map(|part| part.len()).sum())
}

/// Original rows sorted by template ID within an exact observed level.
pub fn entries(source_level: u8) -> Option<impl Iterator<Item = LowEquipmentMetadata>> {
    Some(
        source_slices(source_level)?
            .flatten()
            .copied()
            .map(describe),
    )
}

/// Only a matching source level and known template ID can produce a row.
pub fn metadata(source_level: u8, item_template: u32) -> Option<LowEquipmentMetadata> {
    for part in source_slices(source_level)? {
        if let Ok(index) = part.binary_search_by_key(&item_template, |row| row.1) {
            return Some(describe(part[index]));
        }
    }
    None
}
