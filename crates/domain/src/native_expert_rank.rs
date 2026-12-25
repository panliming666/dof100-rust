//! Original expert-job rank arithmetic. A descriptive view of explicit
//! numeric observations only: never adds EXP, changes a role, learns a
//! recipe, changes a machine or authorizes profession progression.

const EXP_THRESHOLDS: [i32; 11] = [20, 133, 246, 359, 472, 585, 698, 811, 939, 1067, 1195];
const CHARACTER_LEVEL_LIMITS: [u8; 11] = [20, 20, 30, 30, 40, 40, 50, 50, 60, 60, 70];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeExpertRankError {
    UnknownProfession,
    InvalidCharacterLevel,
    InvalidSavedRank,
    InvalidEarnedExperience,
}

/// The original rank comparison in RefreshRank, without any of its
/// persistent machine/recipe side effects. Retain a higher saved rank
/// descriptively; never use this view to repair an inconsistent state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeExpertRankDifference {
    Unchanged,
    HigherComputed,
    SavedAboveComputed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeExpertRankView {
    pub rank_limit: u8,
    pub local_earning_cap: i32,
    pub computed_rank: u8,
    pub retained_rank: u8,
    pub difference: NativeExpertRankDifference,
}

/// Source-exact numeric formula for a known original profession observation.
/// The original RefreshRank only evaluates characters from Lv20; the
/// supported CN100 range ends at 100. EXP already earned above the local
/// earning cap is retained in the input, not treated as a new award.
pub fn observe_native_expert_rank(
    profession: u8,
    character_level: u8,
    saved_rank: u8,
    earned_exp: i32,
) -> Result<NativeExpertRankView, NativeExpertRankError> {
    use NativeExpertRankError as E;
    if !(1..=4).contains(&profession) {
        return Err(E::UnknownProfession);
    }
    if !(20..=100).contains(&character_level) {
        return Err(E::InvalidCharacterLevel);
    }
    if !(1..=11).contains(&saved_rank) {
        return Err(E::InvalidSavedRank);
    }
    if !(0..=EXP_THRESHOLDS[10]).contains(&earned_exp) {
        return Err(E::InvalidEarnedExperience);
    }
    // All arrays are fixed. Count of minima and thresholds is bounded by 11.
    let limit = CHARACTER_LEVEL_LIMITS
        .iter()
        .filter(|&&minimum| character_level >= minimum)
        .count()
        .max(1);
    let computed = (1 + EXP_THRESHOLDS
        .iter()
        .filter(|&&exp| earned_exp >= exp)
        .count())
    .min(limit) as u8;
    let difference = match computed.cmp(&saved_rank) {
        std::cmp::Ordering::Equal => NativeExpertRankDifference::Unchanged,
        std::cmp::Ordering::Greater => NativeExpertRankDifference::HigherComputed,
        std::cmp::Ordering::Less => NativeExpertRankDifference::SavedAboveComputed,
    };
    Ok(NativeExpertRankView {
        rank_limit: limit as u8,
        local_earning_cap: EXP_THRESHOLDS[limit - 1],
        computed_rank: computed,
        retained_rank: computed.max(saved_rank),
        difference,
    })
}
