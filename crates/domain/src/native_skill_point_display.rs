//! Original read-only SP display arithmetic, not a point balance authority.
//! CharStore.GmPanelRole.cs 32b845b8 PanelSp and CharStore.cs 471481ee
//! GetSpSpent / AvailableSp; no role state or skill training.

use crate::native_level_progression::natural_points_for_level;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedSpFacts {
    pub level: u8,
    /// Actual observed signed source SP bonus, not an implied zero.
    pub raw_bonus: Option<i32>,
    /// Actual observed signed recorded SP spent; no unknown fallback.
    pub raw_spent: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SkillPointDisplay {
    pub natural_sp: u16,
    pub panel_sp: u16,
    pub normalized_spent: u64,
    pub available_sp: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkillPointDisplayError {
    InvalidLevel,
    UnknownBonus,
    UnknownSpent,
}

/// Original display formulas over complete explicitly observed numeric
/// fields. The observed raw fields are never changed. Does not establish
/// skill-training eligibility, an account balance, or an authoritative row.
pub fn project_sp_display(
    facts: ObservedSpFacts,
) -> Result<SkillPointDisplay, SkillPointDisplayError> {
    let natural_sp = natural_points_for_level(facts.level)
        .map_err(|_| SkillPointDisplayError::InvalidLevel)?
        .sp;
    let bonus = facts
        .raw_bonus
        .ok_or(SkillPointDisplayError::UnknownBonus)?;
    let spent = facts
        .raw_spent
        .ok_or(SkillPointDisplayError::UnknownSpent)?;
    let panel_sp = (i64::from(natural_sp) + i64::from(bonus)).clamp(0, i64::from(u16::MAX)) as u16;
    let normalized_spent = spent.max(0) as u64;
    let available_sp = u64::from(panel_sp).saturating_sub(normalized_spent) as u16;
    Ok(SkillPointDisplay {
        natural_sp,
        panel_sp,
        normalized_spent,
        available_sp,
    })
}
