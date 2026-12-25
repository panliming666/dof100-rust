//! Static source-derived display rank conversion, not skill training.
//! C# FixedSkillLevels.cs 115a7fbc and FixedSkillLevels.Pvf.cs 95936480.
//! No creation of missing rows, no learned-rank mutation or message output.

pub const BASIC_ATTACK: u16 = 174;

const BRANCH_COUNTS: [u8; 16] = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
const FIRST_AWAKENING: [[u16; 6]; 16] = [
    [0, 86, 87, 85, 88, 297],
    [0, 67, 71, 64, 63, 0],
    [0, 64, 54, 67, 70, 374],
    [0, 74, 82, 305, 109, 343],
    [0, 84, 90, 93, 119, 0],
    [0, 233, 97, 96, 98, 0],
    [0, 57, 59, 97, 114, 0],
    [0, 67, 41, 105, 63, 0],
    [0, 49, 48, 127, 82, 108],
    [0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0],
    [0, 54, 74, 19, 73, 291],
    [0, 51, 76, 121, 144, 0],
    [0, 52, 24, 86, 103, 0],
    [0, 33, 51, 64, 77, 0],
    [0, 72, 12, 34, 94, 0],
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedLearnedSkillRow {
    pub skill: u16,
    pub learned_rank: u8,
    pub slot: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DisplaySkillRow {
    pub skill: u16,
    pub display_rank: u8,
    pub slot: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixedDisplayError {
    UnsupportedCareer,
    InvalidLevel,
    InvalidRow,
    UnknownContract,
}

/// Original first-awakening ID lookup for a known career and raw growth
/// representation. A zero ID is source metadata for no fixed first skill,
/// not a grant or proof that the character has awakened.
pub fn first_awakening_skill(job: u8, raw_grow: u8) -> Result<Option<u16>, FixedDisplayError> {
    let j = usize::from(job);
    let count = BRANCH_COUNTS
        .get(j)
        .ok_or(FixedDisplayError::UnsupportedCareer)?;
    let stage = raw_grow >> 4;
    let raw_branch = raw_grow & 15;
    let branch = if matches!(job, 9 | 10) && raw_branch == 1 {
        0
    } else {
        raw_branch
    };
    if stage > 3 || branch >= *count {
        return Err(FixedDisplayError::UnsupportedCareer);
    }
    let id = if stage == 0 {
        0
    } else {
        FIRST_AWAKENING[j][usize::from(branch)]
    };
    Ok((id != 0).then_some(id))
}

/// Convert only a caller-supplied learned row's display rank. The input
/// is descriptive data, not authoritative state. Invalid natural levels
/// are rejected rather than corrected. Unknown contract status is only
/// relevant to a positive, fixed first-awakening skill at level >=50.
/// No absent row can be created by this function.
pub fn display_observed_skill(
    job: u8,
    raw_grow: u8,
    level: u8,
    contract_active: Option<bool>,
    row: ObservedLearnedSkillRow,
) -> Result<DisplaySkillRow, FixedDisplayError> {
    let awakening = first_awakening_skill(job, raw_grow)?;
    if !(1..=100).contains(&level) {
        return Err(FixedDisplayError::InvalidLevel);
    }
    // Bound to the existing ordinary skill display row field widths.
    if row.skill == 0 || row.slot == 255 {
        return Err(FixedDisplayError::InvalidRow);
    }
    let rank = if row.learned_rank == 0 {
        0
    } else if row.skill == BASIC_ATTACK {
        level
    } else if awakening == Some(row.skill) && level >= 50 {
        let contract = contract_active.ok_or(FixedDisplayError::UnknownContract)?;
        1 + (level + (if contract { 5 } else { 0 }) - 50) / 5
    } else {
        row.learned_rank
    };
    Ok(DisplaySkillRow {
        skill: row.skill,
        display_rank: rank,
        slot: row.slot,
    })
}
