//! Read-only original TP display for the source-proven dark knight.
//! No skill grant, learned-rank change, balance authority, quest receipt,
//! actual character training, or state mutation.

use std::collections::BTreeSet;

use crate::native_level_progression::natural_points_for_level;

// Exact job9 rows of the fixed all-job-skills.json. The TP-bearing rows
// each have exactly one cost; original SkillCatalog.Cost repeats the last
// indexed cost for later ranks. Non-TP rows are explicitly known.
const NON_TP: [u16; 91] = [
    2, 4, 5, 8, 9, 12, 13, 14, 15, 20, 24, 31, 33, 44, 46, 50, 57, 58, 60, 64, 65, 68, 72, 73, 74,
    77, 79, 81, 82, 103, 107, 108, 111, 112, 117, 118, 119, 120, 121, 122, 123, 169, 170, 171, 172,
    173, 174, 175, 176, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 190, 191, 192, 193, 194,
    195, 196, 197, 200, 201, 250, 251, 252, 253, 255, 256, 257, 262, 263, 266, 267, 268, 269, 270,
    271, 501, 502, 503, 504, 505, 506, 511,
];
const TP_ONE: [u16; 8] = [140, 141, 142, 155, 157, 159, 161, 215];
const TP_TWO: [u16; 18] = [
    115, 152, 154, 158, 165, 166, 167, 168, 211, 214, 217, 219, 225, 226, 229, 258, 264, 265,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedJob9TpSkill {
    pub id: u16,
    pub learned_rank: u8,
}

/// Explicitly observed value or a proven absent field, not a new receipt.
/// Other recorded values do not satisfy the original exact equality to 2.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedSoloDuelTpValue {
    Absent,
    Recorded(i32),
}

#[derive(Clone, Copy, Debug)]
pub struct ObservedJob9TpFacts<'a> {
    /// Canonical growth only; the original upstream normalization is not
    /// performed in this pure display slice.
    pub canonical_grow: u8,
    pub level: u8,
    /// Observed bounded original panel bonus; no inferred missing value.
    pub raw_bonus: Option<i32>,
    pub completed_2674: Option<bool>,
    pub solo_duel_tp: Option<ObservedSoloDuelTpValue>,
    /// Some means the complete observed GetSkills result, never a partial
    /// subset or an empty stored list before the original fallback.
    pub learned_skills: Option<&'a [ObservedJob9TpSkill]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Job9TpDisplayError {
    InvalidLevel,
    UnsupportedCanonicalGrow,
    UnknownBonus,
    UnknownQuestCompletion,
    UnknownReceiptValue,
    UnknownLearnedSkills,
    UnsupportedBonus,
    InvalidLearnedList,
    DuplicateSkill,
    UnknownSkill,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Job9TpDisplay {
    pub natural_tp: u8,
    pub counted_panel_bonus: u16,
    pub counted_quest_bonus: u8,
    /// Descriptive cost of the complete explicitly observed known rows.
    pub observed_learned_tp_cost: u32,
    pub available_tp: u16,
}

/// Exact classification (and per-rank cost) of an original job9 skill
/// metadata ID. Does not assert the skill is trainable or was acquired.
pub fn original_job9_tp_cost(skill: u16) -> Result<Option<u8>, Job9TpDisplayError> {
    if TP_ONE.binary_search(&skill).is_ok() {
        Ok(Some(1))
    } else if TP_TWO.binary_search(&skill).is_ok() {
        Ok(Some(2))
    } else if skill == 228 {
        Ok(Some(3))
    } else if skill == 139 {
        Ok(Some(4))
    } else if NON_TP.binary_search(&skill).is_ok() {
        Ok(None)
    } else {
        Err(Job9TpDisplayError::UnknownSkill)
    }
}

/// Project the original displayed value from complete observations only.
/// Unknown data fails even before the original short-circuit, rather than
/// making up a complete skill list or missing quest/bonus fields.
pub fn project_job9_tp_display(
    facts: ObservedJob9TpFacts<'_>,
) -> Result<Job9TpDisplay, Job9TpDisplayError> {
    use Job9TpDisplayError as E;
    let natural = natural_points_for_level(facts.level)
        .map_err(|_| E::InvalidLevel)?
        .tp;
    let minimum = match facts.canonical_grow {
        0 => 1,
        0x10 => 50,
        0x20 => 75,
        0x30 => 100,
        _ => return Err(E::UnsupportedCanonicalGrow),
    };
    if facts.level < minimum {
        return Err(E::UnsupportedCanonicalGrow);
    }
    let bonus = facts.raw_bonus.ok_or(E::UnknownBonus)?;
    // Original panel writer accepts 0..200; unknown/legacy signed values
    // outside this closed display scope are not corrected or guessed.
    if !(0..=200).contains(&bonus) {
        return Err(E::UnsupportedBonus);
    }
    let completed = facts.completed_2674.ok_or(E::UnknownQuestCompletion)?;
    let receipt = facts.solo_duel_tp.ok_or(E::UnknownReceiptValue)?;
    let skills = facts.learned_skills.ok_or(E::UnknownLearnedSkills)?;
    if skills.is_empty() || skills.len() > 119 {
        return Err(E::InvalidLearnedList);
    }
    let mut ids = BTreeSet::new();
    let mut spent = 0_u32;
    for skill in skills {
        if !ids.insert(skill.id) {
            return Err(E::DuplicateSkill);
        }
        if let Some(cost) = original_job9_tp_cost(skill.id)? {
            spent += u32::from(cost) * u32::from(skill.learned_rank);
        }
    }
    // Original AvailableTp returns zero below 50 even if bonus exists.
    if facts.level < 50 {
        return Ok(Job9TpDisplay {
            natural_tp: natural,
            counted_panel_bonus: 0,
            counted_quest_bonus: 0,
            observed_learned_tp_cost: spent,
            available_tp: 0,
        });
    }
    let quest_bonus = if completed && receipt == ObservedSoloDuelTpValue::Recorded(2) {
        2
    } else {
        0
    };
    // All known original TP costs in this closed table are nonnegative,
    // so total saturating subtraction is identical to the source loop's
    // early return at <=0. No training or eligibility check is implied.
    let available =
        (u32::from(natural) + bonus as u32 + u32::from(quest_bonus)).saturating_sub(spent);
    Ok(Job9TpDisplay {
        natural_tp: natural,
        counted_panel_bonus: bonus as u16,
        counted_quest_bonus: quest_bonus,
        observed_learned_tp_cost: spent,
        available_tp: available as u16,
    })
}
