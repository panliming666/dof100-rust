//! Static current CN100 ItemShop/Santorini.shp observations.
//! Describes source catalog rows only; no cost, award, trade, or eligibility.

/// Original DarkDimensionShops.Pvf.cs (f4e29224) lists these exact
/// templates with an Equipment boolean and explicit job enumeration.
/// The item array is sorted by ID for deterministic reference lookup;
/// this is not original shelf ordering.
pub const SANTORINI_SOURCE_ITEMS: [u32; 17] = [
    10315595, 10315596, 10315717, 100050950, 100050951, 100060815, 100060816, 100070751,
    100070752, 100080777, 100080778, 100090574, 100090575, 100312943, 100390411, 400310401,
    490016969,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SantoriniSourceCategory {
    Equipment,
    NonEquipment,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SantoriniSourceItem {
    pub item: u32,
    /// The source row's Equipment field, not a PVF instance classification.
    pub category: SantoriniSourceCategory,
    source_job_mask: u16,
}

impl SantoriniSourceItem {
    pub const fn source_job_mask(self) -> u16 {
        self.source_job_mask
    }

    /// Whether the current source contains a row for this job. Not a
    /// purchase, runtime role entitlement, or historical stage unlock.
    pub const fn has_source_job(self, job: u8) -> bool {
        job < 16 && self.source_job_mask & (1u16 << job) != 0
    }
}

pub const fn santorini_source_item(item: u32) -> Option<SantoriniSourceItem> {
    use SantoriniSourceCategory::{Equipment, NonEquipment};
    // Normalized masks of the original explicit job lists. Keep only
    // descriptive fields; original currency, cost and execution are excluded.
    let (category, source_job_mask) = match item {
        10315595 | 10315596 | 10315717 | 490016969 => (NonEquipment, u16::MAX),
        100050950 | 100050951 => (Equipment, 50175),
        100060815 | 100060816 => (Equipment, 43373),
        100070751 | 100070752 => (Equipment, 47831),
        100080777 | 100080778 => (Equipment, 31415),
        100090574 | 100090575 => (Equipment, 24089),
        100312943 | 100390411 | 400310401 => (Equipment, u16::MAX),
        _ => return None,
    };
    Some(SantoriniSourceItem {
        item,
        category,
        source_job_mask,
    })
}
