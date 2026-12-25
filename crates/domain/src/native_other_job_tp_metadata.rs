//! Exact source TP metadata for the fourteen other original careers.
//! Pure static classification and rank-index arithmetic only. No skill
//! state, training, eligibility, point balance, actual reward, or write.

use crate::native_other_job_tp_metadata_data::source_rows;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeOtherJobTpError {
    UnsupportedCareer,
    UnknownSkill,
    InvalidRank,
    InvalidSourceData,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeOtherJobTpClassification {
    /// Original TP vector is empty.
    NonTp,
    /// Exact nonempty original vector. Even [0] is a TP skill.
    Tp(&'static [u8]),
}

/// Source metadata only, not learned skill state or a training criterion.
/// Job9/10 have independently verified original TP modules and are not
/// duplicated in this table. Every other accepted ID is exact source.
pub fn original_other_job_tp_classification(
    job: u8,
    skill: u16,
) -> Result<NativeOtherJobTpClassification, NativeOtherJobTpError> {
    use NativeOtherJobTpClassification as C;
    use NativeOtherJobTpError as E;
    let rows = source_rows(job).ok_or(E::UnsupportedCareer)?;
    let index = rows
        .binary_search_by_key(&skill, |row| *row >> 4)
        .map_err(|_| E::UnknownSkill)?;
    let classification = match rows[index] & 15 {
        0 => C::NonTp,
        1 => C::Tp(&[0]),
        2 => C::Tp(&[1]),
        3 => C::Tp(&[2]),
        4 => C::Tp(&[3]),
        5 => C::Tp(&[4]),
        6 => C::Tp(&[5]),
        7 => C::Tp(&[2, 1]),
        8 => C::Tp(&[3, 2]),
        9 => C::Tp(&[4, 2]),
        10 => C::Tp(&[2, 2]),
        _ => return Err(E::InvalidSourceData),
    };
    Ok(classification)
}

/// Original SkillCatalog.Cost for an explicit positive numeric rank:
/// Costs[min(rank - 1, Costs.length - 1)]. No cap, prerequisite or skill
/// acquisition inference; None means the actual source vector is empty.
pub fn original_other_job_tp_rank_cost(
    job: u8,
    skill: u16,
    rank: u16,
) -> Result<Option<u8>, NativeOtherJobTpError> {
    use NativeOtherJobTpClassification as C;
    if rank == 0 {
        return Err(NativeOtherJobTpError::InvalidRank);
    }
    match original_other_job_tp_classification(job, skill)? {
        C::NonTp => Ok(None),
        C::Tp(costs) => {
            let index = usize::from(rank - 1).min(costs.len() - 1);
            Ok(Some(costs[index]))
        }
    }
}
