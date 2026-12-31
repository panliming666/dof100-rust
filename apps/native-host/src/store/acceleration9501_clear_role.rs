//! Fixed fd72 #743/#746 private persistence candidates.
//! Never a writer: only a future verified-current growth/paid run transaction
//! may call these functions; no confirmation/admission evidence is made here.
use crate::{
    growth_welcome_first::admission::OwnRead,
    premium_reconcile::grant_growth_experience,
    source_state_json,
    store::{CharacterRecord, StoreError},
};
use dof100_domain::native_level_progression::{experience_for_level, level_for_experience};
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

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

// Exact first source fixed-clear arithmetic after the actual private runtime
// has proved full terminal, genuine current owner, and exact prior paid row.
pub(super) fn fixed_clear_candidate(
    row: &CharacterRecord,
) -> Result<Option<CharacterRecord>, StoreError> {
    if !exact_role(row, 153)? {
        return Ok(None);
    }
    let before = row.effective_experience()?;
    let cap = experience_for_level(100).map_err(|_| invalid())?;
    let credited = 5260u64.min(cap.checked_sub(before).ok_or_else(invalid)?);
    let after = before.checked_add(credited).ok_or_else(invalid)?;
    let level = level_for_experience(after);
    if (before, credited, after, level) != (1000, 5260, 6260, 5) {
        return Ok(None);
    }
    let mut candidate = grant_growth_experience(row, after, level)?;
    candidate.state_json = source_state_json::state(&candidate.state()?)?;
    Ok(Some(candidate))
}

/// Detached after-read comparator only. An observed match never constructs
/// a settled token. The actual locked write + successful commit must establish
/// the canonical row, independently re-read it, then privately issue proof.
pub(super) fn observed_clear_after(paid: &OwnRead, actual: &OwnRead) -> Result<bool, StoreError> {
    let Some(expected) = fixed_clear_candidate(&paid.row)? else {
        return Ok(false);
    };
    let valid_digest = |s: &str| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    if actual.row != expected
        || !valid_digest(&paid.role_digest)
        || !valid_digest(&actual.role_digest)
        || actual.role_digest == paid.role_digest
        || paid.world_revision.checked_add(1) != Some(actual.world_revision)
        || paid.pending_roster_read.is_some()
        || actual.pending_roster_read.is_some()
    {
        return Ok(false);
    }
    let mut observed = paid.clone();
    observed.row = expected;
    observed.role_digest = actual.role_digest.clone();
    observed.world_revision = actual.world_revision;
    // All other independently observed owner, world, document, current
    // source member/initial-level, day and currency fields must be retained.
    Ok(observed == *actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    // Type-only test: never create a character or call a payment/award path.
    #[test]
    fn candidate_signatures_do_not_accept_external_authority() {
        let _: fn(&CharacterRecord) -> Result<Option<CharacterRecord>, StoreError> =
            fixed_clear_candidate;
    }
}
