//! Selection-time character writes with source-specific switch pruning.
//! Fixed-material rows are predicate views and never copied into physical SQL.
use crate::{
    avatar_inventory::AvatarOptionCatalog,
    daily_fatigue::normalize_fatigue,
    inventory::validate_fixed_slot_metadata,
    medal_rune::migrate_medals,
    premium_reconcile::{grant_growth_experience, reconcile_growth},
    premium_state::PremiumView,
    skill_switch_projection::{commit_has_parts, prune_missing_on_commit},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde_json::Value;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

pub(crate) fn commit_view(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<Value, StoreError> {
    use dof100_domain::native_shared_materials::SharedMaterialKind;
    let mut state = row.state()?;
    validate_fixed_slot_metadata(&state)?;
    let pool = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&row.account_id))
        .ok_or_else(invalid)?;
    if pool.get("Version").and_then(Value::as_u64) != Some(1)
        || pool
            .get("Revision")
            .and_then(Value::as_i64)
            .is_none_or(|v| v < 0)
    {
        return Err(invalid());
    }
    let counts = pool
        .get("Counts")
        .and_then(Value::as_array)
        .filter(|v| v.len() == 12)
        .ok_or_else(invalid)?
        .iter()
        .map(|v| {
            v.as_i64()
                .filter(|&v| (0..=i64::from(i32::MAX)).contains(&v))
                .ok_or_else(invalid)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(raw) = state.get("inventory").filter(|v| !v.is_null()) {
        let inventory = raw.as_array().ok_or_else(invalid)?;
        for raw in inventory {
            let Some(cells) = raw.as_array() else {
                continue;
            };
            let slot = cells.first().and_then(Value::as_i64);
            let item = cells.get(1).and_then(Value::as_i64);
            if slot.is_some_and(|v| (363..=374).contains(&v))
                || item.is_some_and(|v| {
                    SharedMaterialKind::ALL
                        .iter()
                        .any(|kind| i64::from(kind.item()) == v)
                })
            {
                return Err(invalid());
            }
        }
    }
    // Preserve ordinary legacy rows verbatim, including rows GetInventory will
    // skip or whose numeric error empties the entire source getter. The fixed
    // authority only owns its own twelve cells, not the ordinary bag schema.
    if counts.iter().any(|&v| v > 0) {
        if state.get("inventory").is_none_or(Value::is_null) {
            state["inventory"] = serde_json::json!([]);
        }
        let inventory = state["inventory"].as_array_mut().ok_or_else(invalid)?;
        for (index, (&count, kind)) in counts
            .iter()
            .zip(SharedMaterialKind::ALL.iter())
            .enumerate()
        {
            if count > 0 {
                inventory.push(serde_json::json!([363 + index, kind.item(), count]));
            }
        }
    }
    Ok(state)
}
/// Call only when the original path actually invokes CommitCharacterState.
/// `before` and `next` are physical rows; `snapshot` supplies unchanged account
/// fixed-material authority visible to this source operation. A caller updating
/// that authority must provide its matching source next-view explicitly.
pub fn commit_projection(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    next: &CharacterRecord,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    if before.id != next.id
        || before.account_id != next.account_id
        || next.account_id != snapshot.account.id
    {
        return Err(invalid());
    }
    let mut normalized = next.clone();
    let mut state = next.state()?;
    // FixedMaterialStorage strips the source's positive runtime pool from every
    // saved row. A formerly absent/null physical bag consequently becomes [].
    let positive = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&before.account_id))
        .and_then(|v| v.get("Counts"))
        .and_then(Value::as_array)
        .is_some_and(|values| values.iter().any(|v| v.as_i64().is_some_and(|n| n > 0)));
    if positive && state.get("inventory").is_none_or(Value::is_null) {
        state["inventory"] = serde_json::json!([]);
        normalized.state_json = state.to_string();
    }
    let next = &normalized;
    let mut gate = before.clone();
    // ReplaceFixedRows serializes only when a nonzero account view is inserted;
    // an all-zero pool retains the source's exact literal-key Has behavior.
    if positive
        && !gate.state_json.contains("\"skill_switch_cn\"")
        && before.state()?.get("skill_switch_cn").is_some()
    {
        gate.state_json = before.state()?.to_string();
    }
    if !commit_has_parts(&gate, &state) {
        return Ok(next.clone());
    }
    let projected_state = commit_view(snapshot, next)?;
    let pruned = prune_missing_on_commit(&gate, &projected_state, now)?;
    if pruned.get("skill_switch_cn") == state.get("skill_switch_cn") {
        return Ok(next.clone());
    }
    let mut physical = state;
    let object = physical.as_object_mut().ok_or_else(invalid)?;
    match pruned.get("skill_switch_cn") {
        Some(value) => {
            object.insert("skill_switch_cn".to_owned(), value.clone());
        }
        None => {
            object.remove("skill_switch_cn");
        }
    }
    let mut row = next.clone();
    row.state_json = physical.to_string();
    Ok(row)
}

/// Only an absent equipment property authorizes the original legacy kit.
/// Explicit null, an empty array or damaged existing data is retained exactly.
pub fn restore_starter_equipment(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let mut state = row.state()?;
    if state.get("equipment").is_some() {
        return Ok(row.clone());
    }
    state["equipment"] = serde_json::to_value(
        crate::skill_switch_projection::legacy_starter_equipment(row.job)?,
    )
    .map_err(|_| invalid())?;
    let mut next = row.clone();
    next.state_json = state.to_string();
    commit_projection(snapshot, row, &next, now)
}
/// Source C4 AddExp(account,id,0) is a direct SaveRosterRow operation. Its
/// WithExpAndLevel growth grants do not run the switch commit hook.
pub fn reconcile_level_direct(row: &CharacterRecord) -> Result<CharacterRecord, StoreError> {
    use dof100_domain::native_level_progression::{experience_for_level, level_for_experience};
    if level_for_experience(row.effective_experience()?) <= row.level {
        return Ok(row.clone());
    }
    // The C4 trigger uses the record level, but AddExpToState separately uses
    // the stored JSON level for its legacy minimum. They can disagree.
    let state = row.state()?;
    let old_level = state
        .get("level")
        .map_or(Some(1), Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(invalid)?;
    let saved = state.get("exp").and_then(Value::as_u64).unwrap_or(0);
    let total =
        saved.max(experience_for_level(old_level.clamp(1, 100) as u8).map_err(|_| invalid())?);
    grant_growth_experience(row, total, level_for_experience(total))
}
/// Preserve the source distinction between an early return and an attempted
/// commit whose WithInventory catches a malformed expiry and returns old JSON.
pub fn normalize_dense_ore(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<(CharacterRecord, bool), StoreError> {
    let state = row.state()?;
    let Some(after) = crate::period_inventory::plan_dense_ore_inventory(&state, now)? else {
        return Ok((row.clone(), false));
    };
    let mut next = row.clone();
    if after != state {
        next.state_json = after.to_string();
    }
    Ok((commit_projection(snapshot, row, &next, now)?, true))
}
pub fn repair_guide_reward(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<(CharacterRecord, bool), StoreError> {
    let Some(after) = crate::period_inventory::plan_guide_reward_inventory(&row.state()?, now)?
    else {
        return Ok((row.clone(), false));
    };
    let mut next = row.clone();
    next.state_json = after.to_string();
    Ok((commit_projection(snapshot, row, &next, now)?, true))
}
pub struct SelectionCharacterPlan {
    pub character: CharacterRecord,
    /// Source RefreshDailyFatigue emitted its immediate N36 before SelectBurst.
    pub reset: bool,
    /// Actual supported mutators that reached CommitCharacterState.
    pub commits: Vec<&'static str>,
}
fn commit_step(
    snapshot: &NativeAccountSnapshot,
    current: &mut CharacterRecord,
    after: CharacterRecord,
    now: i64,
    commits: &mut Vec<&'static str>,
    name: &'static str,
) -> Result<(), StoreError> {
    if after != *current {
        let row = commit_projection(snapshot, current, &after, now)?;
        *current = row;
        commits.push(name);
    }
    Ok(())
}
/// The currently implemented ordinary C4 migration chain, in original source
/// order. The launcher configuration remains Legacy here. Source story hunts
/// include only the three pinned automatic retry paths.
pub fn prepare_character(
    snapshot: &NativeAccountSnapshot,
    expected: &CharacterRecord,
    now: i64,
) -> Result<SelectionCharacterPlan, StoreError> {
    if expected.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let mut row = restore_starter_equipment(snapshot, expected, now)?;
    let mut commits = Vec::new();
    if row != *expected {
        commits.push("Starter");
    }
    row = reconcile_level_direct(&row)?;
    let premium = PremiumView::read(&snapshot.globals, &expected.account_id)?;
    let after = reconcile_growth(&row, &premium, now)?;
    commit_step(snapshot, &mut row, after, now, &mut commits, "Growth")?;
    let (after, attempted) = repair_guide_reward(snapshot, &row, now)?;
    if attempted {
        row = after;
        commits.push("Guide");
    }
    let accepted = crate::selection_accepted::reconcile_accepted(snapshot, &row, now)?;
    row = accepted.character;
    commits.extend(
        accepted
            .committed
            .into_iter()
            .filter(|v| *v)
            .map(|_| "Accepted"),
    );
    let hunts = crate::selection_story_hunt::resume_story_hunts(snapshot, &row, now)?;
    row = hunts.character;
    commits.extend(hunts.completed.iter().map(|_| "Hunt"));
    let (after, attempted) =
        crate::selection_allowance::apply_room_and_diamond(snapshot, &row, now, true, false)?;
    if attempted {
        row = after;
        commits.push("Perks");
    }
    let after = AvatarOptionCatalog::pinned()?.normalize(&row)?;
    commit_step(snapshot, &mut row, after, now, &mut commits, "Avatar")?;
    let before_reset = row.state()?;
    let state = normalize_fatigue(&before_reset, now)?;
    let reset = state != before_reset;
    if reset {
        let mut after = row.clone();
        after.state_json = state.to_string();
        commit_step(snapshot, &mut row, after, now, &mut commits, "DailyFatigue")?;
    }
    let (after, attempted) = normalize_dense_ore(snapshot, &row, now)?;
    if attempted {
        row = after;
        commits.push("DenseOre");
    }
    let after = migrate_medals(&row, now)?;
    commit_step(snapshot, &mut row, after, now, &mut commits, "Medals")?;
    let (after, attempted) =
        crate::selection_sync::synchronize_account_quests(snapshot, &row, now)?;
    if attempted {
        row = after;
        commits.push("SharedQuests");
    }
    Ok(SelectionCharacterPlan {
        character: row,
        reset,
        commits,
    })
}
