//! Fixed source #785 exact private next 9503 arithmetic. No writer/authority.
//! Only actual verified previous-real-settled and next-paid callers may consume it.
use crate::{
    daily_fatigue::normalize_fatigue,
    premium_reconcile::grant_growth_experience,
    source_state_json,
    store::{CharacterRecord, StoreError},
};
use dof100_domain::native_level_progression::{experience_for_level, level_for_experience};
use serde_json::{Value, json};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn empty_list(s: &Value, key: &str) -> bool {
    s.get(key)
        .is_none_or(|v| v.as_array().is_some_and(Vec::is_empty))
}
fn exact_next_row(row: &CharacterRecord, fatigue: i64) -> Result<bool, StoreError> {
    let s = row.state()?;
    Ok(row.id != 0
        && !row.account_id.is_empty()
        && row.slot == 0
        && row.job == 2
        && row.level == 17
        && s["grow_type"] == 1
        && s["level"] == 17
        && s["exp"] == 521000
        && s["fatigue"] == fatigue
        && s.get("fatigue_limit").is_none_or(|v| v == 156)
        && s.get("sp_spent").is_none_or(|v| v == 0)
        && s["tutorial_finished"] == true
        && empty_list(&s, "accepted_quests")
        && empty_list(&s, "completed_quests")
        && s.get("expert_job").is_none_or(Value::is_null)
        && s["skills"]
            == json!([
                [4, 1, 2],
                [5, 1, 4],
                [7, 1, 7],
                [12, 1, 5],
                [18, 1, 105],
                [27, 1, 6],
                [47, 1, 1],
                [55, 1, 106],
                [169, 1, 0],
                [174, 1, 103],
                [179, 7, 102],
                [190, 1, 3],
                [197, 1, 107],
                [501, 1, 108],
                [511, 1, 104]
            ]))
}
pub(super) fn next_paid_candidate(
    row: &CharacterRecord,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if !exact_next_row(row, 147)? {
        return Ok(None);
    }
    let before = row.state()?;
    let mut next = normalize_fatigue(&before, now)?;
    if next != before {
        return Ok(None);
    }
    next["fatigue"] = json!(144);
    let mut candidate = row.clone();
    candidate.state_json = source_state_json::state(&next)?;
    Ok(Some(candidate))
}
pub(super) fn next_clear_candidate(
    row: &CharacterRecord,
) -> Result<Option<CharacterRecord>, StoreError> {
    if !exact_next_row(row, 144)? {
        return Ok(None);
    }
    let before = row.effective_experience()?;
    let cap = experience_for_level(100).map_err(|_| invalid())?;
    let credited = 698958u64.min(cap.checked_sub(before).ok_or_else(invalid)?);
    let after = before.checked_add(credited).ok_or_else(invalid)?;
    let level = level_for_experience(after);
    if (before, credited, after, level) != (521000, 698958, 1219958, 20) {
        return Ok(None);
    }
    let mut candidate = grant_growth_experience(row, after, level)?;
    let actual = candidate.state()?;
    let mut expected = row.state()?;
    expected["level"] = json!(20);
    expected["exp"] = json!(1219958);
    expected["skills"] = json!([
        [4, 1, 2],
        [5, 1, 4],
        [7, 1, 7],
        [12, 1, 5],
        [18, 1, 105],
        [27, 1, 6],
        [47, 1, 1],
        [55, 1, 106],
        [169, 1, 0],
        [174, 1, 103],
        [179, 7, 102],
        [190, 1, 3],
        [197, 1, 107],
        [501, 1, 108],
        [511, 1, 104]
    ]);
    if actual != expected {
        return Ok(None);
    }
    candidate.state_json = source_state_json::state(&actual)?;
    Ok(Some(candidate))
}
