//! Current CN100 FIX-0011 title-book positive Count declarations.
//! No live counters, action recognition, quest condition, or rewards.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TitleCountSourceMetadata {
    pub title_quest: u32,
    pub source_minimum_level: u8,
    pub source_goal_count: u32,
}

const fn row(
    title_quest: u32,
    source_minimum_level: u8,
    source_goal_count: u32,
) -> TitleCountSourceMetadata {
    TitleCountSourceMetadata {
        title_quest,
        source_minimum_level,
        source_goal_count,
    }
}

static ROWS: [TitleCountSourceMetadata; 72] = [
    row(6532, 10, 10000),
    row(6533, 10, 500),
    row(6534, 10, 1),
    row(6535, 10, 1),
    row(6536, 10, 1),
    row(6537, 10, 100),
    row(6539, 10, 1),
    row(6540, 10, 50),
    row(6541, 10, 10),
    row(6542, 10, 100),
    row(6543, 10, 100),
    row(6544, 10, 100),
    row(6569, 10, 100),
    row(6570, 10, 300),
    row(6571, 10, 300),
    row(6572, 10, 300),
    row(6573, 10, 150),
    row(6574, 10, 100),
    row(6575, 10, 1000),
    row(6576, 10, 1000),
    row(6577, 10, 5),
    row(6578, 10, 500),
    row(6579, 10, 500),
    row(6584, 10, 10),
    row(6589, 10, 20),
    row(6590, 10, 30),
    row(6591, 10, 1),
    row(6592, 35, 5),
    row(6593, 35, 30),
    row(6594, 35, 30),
    row(6595, 10, 1),
    row(6597, 10, 500),
    row(6598, 10, 100),
    row(7003, 95, 30),
    row(7004, 95, 5),
    row(7005, 95, 10),
    row(7006, 95, 100),
    row(7007, 95, 100),
    row(7008, 95, 1),
    row(7012, 10, 1),
    row(7013, 10, 1),
    row(7014, 10, 1),
    row(7015, 10, 1),
    row(7016, 10, 1),
    row(7017, 10, 1),
    row(7018, 10, 1),
    row(7019, 10, 1),
    row(7020, 10, 1),
    row(7021, 10, 1),
    row(7022, 10, 1),
    row(7023, 10, 1),
    row(7024, 10, 1),
    row(7025, 10, 1),
    row(7026, 10, 1),
    row(7028, 100, 5),
    row(7029, 100, 5),
    row(7030, 100, 30),
    row(7031, 100, 5),
    row(7032, 100, 100),
    row(7033, 100, 1),
    row(8728, 100, 30),
    row(8729, 100, 15),
    row(8730, 100, 15),
    row(8731, 100, 10),
    row(8732, 100, 10),
    row(8733, 100, 1),
    row(8919, 90, 30),
    row(8920, 95, 30),
    row(8921, 95, 1),
    row(8922, 90, 1),
    row(8923, 95, 10),
    row(8924, 95, 1),
];

pub fn title_count_source_rows() -> &'static [TitleCountSourceMetadata] {
    &ROWS
}

/// Exact positive Count row only; unrelated title, history, and snapshot
/// objectives are not represented, and this is not an action authorization.
pub fn title_count_source_metadata(title_quest: u32) -> Option<&'static TitleCountSourceMetadata> {
    let index = ROWS
        .binary_search_by_key(&title_quest, |entry| entry.title_quest)
        .ok()?;
    ROWS.get(index)
}

/// Explicit hypothetical observation of one original recorded integer field.
/// UnknownSource is not the same as a known absence or invalid scalar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyntheticTitleCountObservation {
    KnownAbsentOrNonInt,
    Value(i32),
    UnknownSource,
}

/// Numeric display difference for the original positive-Count metadata only.
/// This does not evaluate a title objective, eligibility, or completion.
pub fn synthetic_title_count_remaining(
    title_quest: u32,
    observation: SyntheticTitleCountObservation,
) -> Option<u32> {
    let goal = title_count_source_metadata(title_quest)?.source_goal_count;
    let observed = match observation {
        SyntheticTitleCountObservation::KnownAbsentOrNonInt => 0,
        SyntheticTitleCountObservation::Value(value) => value.max(0) as u32,
        SyntheticTitleCountObservation::UnknownSource => return None,
    };
    Some(goal.saturating_sub(observed))
}
