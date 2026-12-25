//! Current CN100 FIX-0001 title-book history declarations only.
//! No quest state, completion, eligibility, rewards or legacy repair.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TitleHistorySourceMetadata {
    pub title_quest: u32,
    pub prior_quest: u32,
    /// Raw Minimum field of the source row, not a complete acceptance rule.
    pub source_minimum_level: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TitleHistorySourceDeclaration {
    Prior(TitleHistorySourceMetadata),
    RemovedSlot,
}

const fn row(
    title_quest: u32,
    prior_quest: u32,
    source_minimum_level: u8,
) -> TitleHistorySourceMetadata {
    TitleHistorySourceMetadata {
        title_quest,
        prior_quest,
        source_minimum_level,
    }
}

static ROWS: [TitleHistorySourceMetadata; 68] = [
    row(6501, 4303, 10),
    row(6502, 3, 10),
    row(6503, 1028, 10),
    row(6504, 4, 10),
    row(6505, 5, 10),
    row(6506, 6, 10),
    row(6507, 59, 10),
    row(6508, 2, 10),
    row(6509, 4423, 10),
    row(6510, 60, 10),
    row(6512, 1, 10),
    row(6513, 446, 10),
    row(6515, 10, 10),
    row(6516, 11, 10),
    row(6517, 12, 10),
    row(6518, 13, 10),
    row(6519, 14, 10),
    row(6520, 15, 10),
    row(6521, 21, 10),
    row(6522, 24, 10),
    row(6523, 4572, 10),
    row(6524, 25, 10),
    row(6525, 26, 10),
    row(6526, 58, 10),
    row(6527, 93, 10),
    row(6528, 5850, 10),
    row(6529, 5851, 10),
    row(6530, 5852, 10),
    row(6545, 3606, 10),
    row(6549, 399, 10),
    row(6550, 403, 10),
    row(6551, 400, 10),
    row(6552, 401, 10),
    row(6553, 402, 10),
    row(6554, 1332, 10),
    row(6652, 4392, 10),
    row(6653, 4393, 10),
    row(6654, 4394, 10),
    row(6655, 4395, 10),
    row(6656, 4396, 10),
    row(6657, 4397, 10),
    row(6658, 4541, 10),
    row(6659, 4550, 10),
    row(6660, 4551, 10),
    row(6661, 4552, 10),
    row(6662, 4553, 10),
    row(6698, 10001, 10),
    row(6726, 10002, 10),
    row(6727, 10003, 10),
    row(6728, 10004, 10),
    row(6729, 10005, 10),
    row(6730, 10006, 10),
    row(6731, 10007, 10),
    row(6732, 10008, 10),
    row(6733, 10009, 10),
    row(6734, 10010, 10),
    row(6735, 3058, 85),
    row(6736, 3059, 85),
    row(6737, 3060, 85),
    row(6738, 3061, 85),
    row(6739, 3062, 85),
    row(6740, 3063, 85),
    row(6771, 2882, 86),
    row(6772, 2883, 86),
    row(6773, 2884, 87),
    row(6774, 2885, 87),
    row(6775, 2886, 87),
    row(6776, 2887, 88),
];

const REMOVED: [u32; 3] = [6511, 6514, 6538];

pub fn title_history_source_rows() -> &'static [TitleHistorySourceMetadata] {
    &ROWS
}

pub fn title_history_source_declaration(title_quest: u32) -> Option<TitleHistorySourceDeclaration> {
    if REMOVED.binary_search(&title_quest).is_ok() {
        return Some(TitleHistorySourceDeclaration::RemovedSlot);
    }
    let index = ROWS
        .binary_search_by_key(&title_quest, |entry| entry.title_quest)
        .ok()?;
    Some(TitleHistorySourceDeclaration::Prior(ROWS[index]))
}
