//! Complete original static non-TP skill metadata. Raw vectors only:
//! no names, learned rank, interpreted cap/prerequisite, training, points,
//! role state, eligibility or other mutations.

use crate::native_skill_source_metadata_data::{
    COST, GROWTH, INTERVAL, MAXIMUM, PREREQUISITES, REQUIRED, source_rows,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSkillSourceMetadataError {
    UnknownCareer,
    UnknownSkill,
    InvalidSourceData,
}

/// Original seven raw fields, in their source order and with original
/// lengths. Empty vectors differ from a vector containing a zero. These
/// descriptive values do not establish what is trainable or acquired.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSkillSourceMetadata {
    pub growth: &'static [u16],
    pub maximum: &'static [u16],
    pub cost: &'static [u16],
    pub required: &'static [u16],
    pub interval: &'static [u16],
    pub prerequisites: &'static [u16],
    pub active: bool,
}

fn vector(
    pool: &[&'static [u16]],
    index: usize,
) -> Result<&'static [u16], NativeSkillSourceMetadataError> {
    pool.get(index)
        .copied()
        .ok_or(NativeSkillSourceMetadataError::InvalidSourceData)
}

/// Source row by exact original career and skill ID. Returns only raw
/// fields; there is no branch, level, training or role evaluation here.
pub fn original_skill_source_metadata(
    job: u8,
    skill: u16,
) -> Result<NativeSkillSourceMetadata, NativeSkillSourceMetadataError> {
    use NativeSkillSourceMetadataError as E;
    let rows = source_rows(job).ok_or(E::UnknownCareer)?;
    let index = rows
        .binary_search_by_key(&u64::from(skill), |row| *row >> 36)
        .map_err(|_| E::UnknownSkill)?;
    let row = rows[index];
    Ok(NativeSkillSourceMetadata {
        growth: vector(&GROWTH, (row & 127) as usize)?,
        maximum: vector(&MAXIMUM, ((row >> 7) & 31) as usize)?,
        cost: vector(&COST, ((row >> 12) & 31) as usize)?,
        required: vector(&REQUIRED, ((row >> 17) & 31) as usize)?,
        interval: vector(&INTERVAL, ((row >> 22) & 15) as usize)?,
        prerequisites: vector(&PREREQUISITES, ((row >> 26) & 511) as usize)?,
        active: (row >> 35) & 1 == 1,
    })
}
