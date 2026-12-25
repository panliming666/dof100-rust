//! Current CN100 FIX-0008/FIX-0011 regular potion source metadata.
//! No effects, timer state, title credit, use permission or consumption.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RegularPotionSourceMetadata {
    pub item: u32,
    pub minimum_level: u32,
    pub delay_ms: u32,
    /// Exact signed key: zero is a real shared group, negative is individual.
    pub timer_key: i32,
    pub keep: bool,
    pub title: u32,
    pub second_title: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PotionSourceDeclaration {
    Regular(RegularPotionSourceMetadata),
    SeparateAction,
}

const fn row(
    item: u32,
    minimum_level: u32,
    delay_ms: u32,
    timer_key: i32,
    keep: bool,
    title: u32,
    second_title: u32,
) -> RegularPotionSourceMetadata {
    RegularPotionSourceMetadata {
        item,
        minimum_level,
        delay_ms,
        timer_key,
        keep,
        title,
        second_title,
    }
}

static REGULAR_ROWS: [RegularPotionSourceMetadata; 83] = [
    row(8, 1, 10000, 2, false, 0, 0),
    row(1000, 1, 10000, 0, false, 6575, 0),
    row(1055, 1, 20000, 2, false, 6575, 0),
    row(1089, 45, 10000, 2, false, 6575, 0),
    row(1107, 6, 10000, 0, false, 0, 0),
    row(1113, 6, 10000, 1, false, 0, 0),
    row(1234, 55, 10000, -1234, false, 6578, 0),
    row(1235, 55, 10000, -1235, false, 6578, 0),
    row(8474, 1, 10000, 0, false, 0, 0),
    row(2600000, 36, 10000, -2600000, false, 6579, 0),
    row(2600001, 36, 10000, -2600001, false, 6579, 0),
    row(2600002, 36, 10000, -2600002, false, 6579, 0),
    row(2600003, 36, 10000, -2600003, false, 6579, 0),
    row(2600004, 46, 10000, -2600004, false, 6579, 0),
    row(2600005, 46, 10000, -2600005, false, 6579, 0),
    row(2600006, 46, 10000, -2600006, false, 6579, 0),
    row(2600007, 46, 10000, -2600007, false, 6579, 0),
    row(2600008, 55, 10000, 0, false, 6579, 0),
    row(2600009, 55, 10000, 1, false, 6579, 0),
    row(2600011, 1, 10000, -2600011, false, 6579, 0),
    row(2600012, 55, 10000, -2600012, false, 6579, 0),
    row(2600013, 55, 10000, -2600013, false, 6579, 0),
    row(2600015, 55, 10000, -2600015, false, 6579, 0),
    row(2600016, 55, 10000, -2600016, false, 6579, 0),
    row(2600018, 1, 1800000, 770, true, 6579, 0),
    row(2600019, 1, 60000, -2600019, false, 6579, 0),
    row(2600020, 1, 1200000, 354, true, 6579, 0),
    row(2600021, 1, 600000, 13, false, 6579, 0),
    row(2600022, 1, 60000, 15, false, 6579, 0),
    row(2600023, 55, 10000, 0, false, 6579, 0),
    row(2600024, 55, 10000, 1, false, 6579, 0),
    row(2600027, 1, 600000, 88, true, 6579, 0),
    row(2600028, 55, 10000, 0, false, 6579, 0),
    row(2600251, 60, 10000, -2600251, false, 6579, 0),
    row(2600252, 60, 10000, -2600252, false, 6579, 0),
    row(2600253, 60, 5000, 0, false, 6579, 0),
    row(2600254, 60, 5000, 1, false, 6579, 0),
    row(2600255, 60, 10000, -2600255, false, 6579, 0),
    row(2600256, 60, 10000, -2600256, false, 6579, 0),
    row(2600257, 50, 10000, 10, false, 6579, 0),
    row(2600551, 70, 10000, -2600551, false, 6579, 0),
    row(2600552, 70, 10000, -2600552, false, 6579, 0),
    row(2600553, 70, 5000, 0, false, 6579, 0),
    row(2600554, 70, 5000, 1, false, 6579, 0),
    row(2600555, 70, 10000, -2600555, false, 6579, 0),
    row(2600556, 70, 10000, -2600556, false, 6579, 0),
    row(2600557, 80, 10000, -2600557, false, 6579, 0),
    row(2600558, 80, 10000, -2600558, false, 6579, 0),
    row(2600559, 80, 5000, 0, false, 6579, 0),
    row(2600560, 80, 5000, 1, false, 6579, 0),
    row(2600561, 80, 10000, -2600561, false, 6579, 0),
    row(2600562, 80, 10000, -2600562, false, 6579, 0),
    row(2600655, 3, 20000, 14, false, 6576, 6579),
    row(2600656, 1, 60000, 14, false, 6579, 0),
    row(2660671, 1, 10000, 2, false, 0, 0),
    row(2682611, 1, 10000, 2, false, 0, 0),
    row(2683251, 1, 10000, 2, false, 0, 0),
    row(10001800, 1, 60000, -10001800, false, 0, 0),
    row(10007420, 1, 10000, 2, false, 0, 0),
    row(10007455, 1, 0, -10007455, false, 0, 0),
    row(10008496, 1, 0, -10008496, false, 0, 0),
    row(10305900, 1, 10000, 10, false, 0, 0),
    row(490008888, 1, 10000, 2, false, 0, 0),
    row(490008889, 1, 60000, -490008889, false, 0, 0),
    row(490008890, 1, 60000, -490008890, false, 0, 0),
    row(490008891, 1, 10000, 2, false, 0, 0),
    row(490008892, 1, 10000, 2, false, 0, 0),
    row(490008893, 1, 10000, 2, false, 0, 0),
    row(490008894, 1, 60000, 14, false, 0, 0),
    row(490008895, 1, 60000, -490008895, false, 0, 0),
    row(490008896, 1, 60000, -490008896, false, 0, 0),
    row(490008897, 1, 1800000, 13, false, 0, 0),
    row(490008898, 1, 60000, -490008898, false, 0, 0),
    row(490008899, 1, 60000, 11, true, 0, 0),
    row(490008901, 20, 10000, -490008901, false, 0, 0),
    row(490008902, 1, 600000, 99, true, 0, 0),
    row(490008903, 1, 600000, 251, true, 0, 0),
    row(490008904, 1, 60000, 10, false, 0, 0),
    row(490025813, 1, 10000, 2, false, 0, 0),
    row(490026252, 1, 10000, 2, false, 0, 0),
    row(490026352, 1, 10000, 2, false, 0, 0),
    row(490703929, 1, 30000, 60, false, 0, 0),
    row(490703931, 1, 300000, 62, false, 0, 0),
];

static SEPARATE_ACTION: [u32; 93] = [
    2600010, 2600014, 2600017, 2600025, 2600026, 2680443, 2680728, 2680784, 2749064, 10092741,
    10092764, 10163817, 10163818, 10309616, 490011361, 490011504, 490011798, 490013278, 490013809,
    490013820, 490013941, 490014062, 490014205, 490014268, 490014287, 490014317, 490014342,
    490014500, 490014571, 490014581, 490014582, 490014636, 490014807, 490015910, 490015962,
    490016112, 490016136, 490016170, 490016240, 490016328, 490016515, 490016555, 490016556,
    490016579, 490016689, 490016721, 490017099, 490017171, 490017304, 490017756, 490018525,
    490018526, 490018680, 490018925, 490018935, 490019054, 490019587, 490020134, 490020212,
    490021308, 490021569, 490022572, 490022703, 490022735, 490023261, 490023373, 490023734,
    490024382, 490024766, 490024870, 490024876, 490024957, 490025103, 490025160, 490025336,
    490025383, 490025472, 490025606, 490025772, 490025798, 490025854, 490026084, 490026085,
    490026086, 490026294, 490700370, 490701707, 490708152, 490709559, 490709686, 490709690,
    490709751, 490710356,
];

pub fn regular_potion_source_rows() -> &'static [RegularPotionSourceMetadata] {
    &REGULAR_ROWS
}

pub fn potion_source_separate_action_rows() -> &'static [u32] {
    &SEPARATE_ACTION
}

/// Read only the exact pinned declaration. Unknown is None, not a generic
/// potion, usable item, or an authorization to choose a destination.
pub fn potion_source_declaration(item: u32) -> Option<PotionSourceDeclaration> {
    if let Ok(index) = REGULAR_ROWS.binary_search_by_key(&item, |entry| entry.item) {
        return Some(PotionSourceDeclaration::Regular(REGULAR_ROWS[index]));
    }
    if SEPARATE_ACTION.binary_search(&item).is_ok() {
        return Some(PotionSourceDeclaration::SeparateAction);
    }
    None
}
