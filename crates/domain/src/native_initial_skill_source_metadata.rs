//! Complete original initial skill source groups, including later level
//! values. Raw source data only: no startup role, skill grant, learning,
//! cancellation, point, eligibility or branch-state calculation.

use crate::native_initial_skill_source_metadata_data::SOURCE_GROUPS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeInitialSkillSourceError {
    UnknownCareer,
    UnknownRawGroup,
}

/// Original group key and unmodified ordered three-value source rows.
/// The values are descriptive; even a present group or positive rank
/// does not establish a valid career or actual skill acquired by a role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RawInitialSkillSourceGroup {
    pub job: u8,
    pub branch: u8,
    pub triples: &'static [[u16; 3]],
}

/// Exact raw source key. A known empty group returns an empty slice;
/// an absent key rejects. No canonicalization, grant or effective rank
/// calculation is performed.
pub fn raw_initial_skill_source_group(
    job: u8,
    branch: u8,
) -> Result<&'static RawInitialSkillSourceGroup, NativeInitialSkillSourceError> {
    use NativeInitialSkillSourceError as E;
    if job >= 16 {
        return Err(E::UnknownCareer);
    }
    let index = SOURCE_GROUPS
        .binary_search_by_key(&(job, branch), |row| (row.job, row.branch))
        .map_err(|_| E::UnknownRawGroup)?;
    Ok(&SOURCE_GROUPS[index])
}
