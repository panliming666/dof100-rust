//! Original raw awakening metadata. Does not select an awakening,
//! interpret caps or requirements, grant skills, or execute quest routes.

use crate::native_awakening_source_metadata_data::{CAP_VECTORS, PROFILES, cap_rows};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeAwakeningSourceError {
    UnknownCareer,
    UnknownRawProfile,
    UnknownSkillVector,
    InvalidSourceData,
}

/// Exact original profile fields. These describe raw source records only:
/// an existing key or a recorded value is not actual role eligibility.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RawAwakeningProfile {
    pub job: u8,
    pub branch: u8,
    pub stage: u8,
    /// Original skill triples in source order, including values distinct
    /// from the profile's own MinLevel. No grant is produced.
    pub skills: &'static [[u16; 3]],
    pub selectable: &'static [u16],
    pub quests: &'static [u32],
    pub raw_min_level: u8,
    /// None records a genuinely absent Routes source field, not an empty
    /// route or a route guessed from the Quests array. Never executed here.
    pub routes: Option<&'static [&'static [u32]]>,
}

/// Exact raw-key lookup, including original isolated source records.
/// No normalization, validation of a playable career, or stage gating.
pub fn raw_awakening_profile(
    job: u8,
    branch: u8,
    stage: u8,
) -> Result<&'static RawAwakeningProfile, NativeAwakeningSourceError> {
    use NativeAwakeningSourceError as E;
    if job >= 16 {
        return Err(E::UnknownCareer);
    }
    let index = PROFILES
        .binary_search_by_key(&(job, branch, stage), |row| {
            (row.job, row.branch, row.stage)
        })
        .map_err(|_| E::UnknownRawProfile)?;
    Ok(&PROFILES[index])
}

/// Returns all 18 exact raw source numbers in original order. No
/// indexing by actual awakening, computed skill maximum, or interpretation
/// of zero values as permissions, grants or denial.
pub fn raw_awakening_skill_vector(
    job: u8,
    skill: u16,
) -> Result<&'static [u8; 18], NativeAwakeningSourceError> {
    use NativeAwakeningSourceError as E;
    let rows = cap_rows(job).ok_or(E::UnknownCareer)?;
    let index = rows
        .binary_search_by_key(&skill, |row| *row >> 6)
        .map_err(|_| E::UnknownSkillVector)?;
    CAP_VECTORS
        .get(usize::from(rows[index] & 63))
        .ok_or(E::InvalidSourceData)
}
