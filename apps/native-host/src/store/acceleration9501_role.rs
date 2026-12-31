//! Fixed fd72 #743/#746 private persistence candidates.
//! Never a writer: only a future verified-current growth/paid run transaction
//! may call these functions; no confirmation/admission evidence is made here.
use crate::{
    daily_fatigue::normalize_fatigue,
    source_state_json,
    store::{CharacterRecord, StoreError},
};
use serde_json::{Value, json};

fn empty_list(state: &Value, key: &str) -> bool {
    match state.get(key) {
        None => true,
        Some(value) => value.as_array().is_some_and(Vec::is_empty),
    }
}

fn exact_role(row: &CharacterRecord, fatigue: i64) -> Result<bool, StoreError> {
    let state = row.state()?;
    Ok(row.id != 0
        && row.slot == 0
        && row.job == 2
        && row.level == 2
        && !row.account_id.is_empty()
        && state["grow_type"] == 1
        && state["level"] == 2
        && state["exp"] == 1000
        && state["fatigue"] == fatigue
        && state.get("fatigue_limit").is_none_or(|v| v == 156)
        && state.get("sp_spent").is_none_or(|v| v == 0)
        && state["tutorial_finished"] == true
        && empty_list(&state, "accepted_quests")
        && empty_list(&state, "completed_quests"))
}

// Pure calculation after an actual independently verified same-current,
// confirmed growth owner and same-day original source entry state.
pub(super) fn paid_candidate(
    row: &CharacterRecord,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if !exact_role(row, 156)? {
        return Ok(None);
    }
    let before = row.state()?;
    let mut next = normalize_fatigue(&before, now)?;
    // Do not normalize stale physical state into eligibility.
    if next != before {
        return Ok(None);
    }
    next["fatigue"] = json!(153);
    let mut candidate = row.clone();
    candidate.state_json = source_state_json::state(&next)?;
    Ok(Some(candidate))
}
