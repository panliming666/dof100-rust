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
/// Reproduce the raw FileDb role returned after a save. A positive fixed pool
/// is inserted without filtering old/expired ordinary rows. With no positive
/// pool the exact StateJson, including literal-key presence, stays untouched.
pub fn source_selected_runtime(
    snapshot: &NativeAccountSnapshot,
    physical: &CharacterRecord,
) -> Result<CharacterRecord, StoreError> {
    if snapshot
        .globals
        .get("AccountFixedMaterialBlocks")
        .and_then(|v| v.get(&physical.account_id))
        .is_some()
    {
        return Ok(physical.clone());
    }
    let positive = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&physical.account_id))
        .and_then(|v| v.get("Counts"))
        .and_then(Value::as_array)
        .is_some_and(|v| v.iter().any(|v| v.as_i64().is_some_and(|v| v > 0)));
    let mut row = physical.clone();
    if positive {
        row.state_json = crate::source_state_json::state(&commit_view(snapshot, physical)?)?;
    }
    Ok(row)
}
/// Inverse of the raw source view at a physical CAS boundary. Zero pools do
/// not serialize the state at all: equal JSON values with different strings
/// can still be a genuinely stale Source Selected row. A verified positive
/// view reuses its cached physical bytes when its complete role value matches.
pub fn source_selected_physical(
    snapshot: &NativeAccountSnapshot,
    runtime: &CharacterRecord,
) -> Result<CharacterRecord, StoreError> {
    let blocked = snapshot
        .globals
        .get("AccountFixedMaterialBlocks")
        .and_then(|v| v.get(&runtime.account_id))
        .is_some();
    let positive = !blocked
        && snapshot
            .globals
            .get("AccountFixedMaterials")
            .and_then(|v| v.get(&runtime.account_id))
            .and_then(|v| v.get("Counts"))
            .and_then(Value::as_array)
            .is_some_and(|v| v.iter().any(|v| v.as_i64().is_some_and(|v| v > 0)));
    if !positive {
        return Ok(runtime.clone());
    }
    let mut state = runtime.state()?;
    crate::selection_story_hunt::physical(&mut state, snapshot, &runtime.account_id)?;
    if let Some(cached) = snapshot
        .characters
        .iter()
        .find(|row| row.id == runtime.id && row.account_id == runtime.account_id)
    {
        let mut metadata = runtime.clone();
        metadata.state_json = cached.state_json.clone();
        // Positive projection replaces absent/null physical inventory as well
        // as an empty bag. Match the complete forward view before reusing its
        // original bytes; comparing the stripped bag would lose that shape.
        if metadata == *cached
            && runtime.state()? == source_selected_runtime(snapshot, cached)?.state()?
        {
            return Ok(cached.clone());
        }
    }
    let mut row = runtime.clone();
    row.state_json = state.to_string();
    Ok(row)
}

pub(crate) fn commit_view(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<Value, StoreError> {
    use dof100_domain::native_shared_materials::SharedMaterialKind;
    let mut state = row.state()?;
    if crate::legacy_fixed::eligible_row(snapshot, row)? {
        return Ok(state);
    }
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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionStage {
    Starter,
    LevelDirect,
    Growth,
    Guide,
    AcceptedAppend,
    AcceptedRetain,
    Hunt(u32),
    Perks,
    Avatar,
    MythLight,
    DailyFatigue,
    LegacyFragments,
    DenseOre,
    Medals,
    SharedQuests,
    MailMarker,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionSaveKind {
    CommitCharacterState,
    DirectRoster,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionSaveFailure {
    KeepSelected,
    ReloadAndKeepSelected,
    RestoreAcceptedAndContinue,
    AbortIo,
    StopHuntAndContinue,
    Propagate,
}
pub struct SelectionStagePlan {
    pub stage: SelectionStage,
    pub before: CharacterRecord,
    pub next: CharacterRecord,
    pub attempted: bool,
    pub kind: SelectionSaveKind,
    pub failure: SelectionSaveFailure,
    /// A refused earned hunt stops only its retry loop, before Perks/C4 ACK.
    pub stop_hunts: bool,
}
pub const C4_BEFORE_HUNTS: [SelectionStage; 6] = [
    SelectionStage::Starter,
    SelectionStage::LevelDirect,
    SelectionStage::Growth,
    SelectionStage::Guide,
    SelectionStage::AcceptedAppend,
    SelectionStage::AcceptedRetain,
];
/// The select ACK precedes these two writes and the select burst notifications.
pub const C4_SELECT_BURST_WRITES: [SelectionStage; 2] =
    [SelectionStage::Avatar, SelectionStage::DailyFatigue];
/// These precede town area23, summary N2 and account/adventure publications.
pub const C4_TOWN_BURST_WRITES: [SelectionStage; 4] = [
    SelectionStage::LegacyFragments,
    SelectionStage::DenseOre,
    SelectionStage::Medals,
    SelectionStage::SharedQuests,
];
/// Prepare exactly one original save from the current selected/world outcome.
/// The caller executes it with the stated policy, then recomputes the next
/// stage. MailMarker is eligible only after its separate document save/proof.
pub fn plan_stage(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    stage: SelectionStage,
    now: i64,
) -> Result<SelectionStagePlan, StoreError> {
    plan_stage_with_perks(snapshot, row, stage, now, true, false)
}
pub fn plan_stage_with_perks(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    stage: SelectionStage,
    now: i64,
    has_room: bool,
    black_diamond: bool,
) -> Result<SelectionStagePlan, StoreError> {
    use SelectionSaveFailure as Failure;
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let failure = match stage {
        SelectionStage::Starter | SelectionStage::MailMarker => Failure::ReloadAndKeepSelected,
        SelectionStage::LevelDirect => Failure::Propagate,
        SelectionStage::AcceptedAppend => Failure::RestoreAcceptedAndContinue,
        SelectionStage::AcceptedRetain | SelectionStage::Perks => Failure::AbortIo,
        SelectionStage::Hunt(_) => Failure::StopHuntAndContinue,
        _ => Failure::KeepSelected,
    };
    let kind = if stage == SelectionStage::LevelDirect {
        SelectionSaveKind::DirectRoster
    } else {
        SelectionSaveKind::CommitCharacterState
    };
    let mut stop_hunts = false;
    let (mut next, attempted, projected) = match stage {
        SelectionStage::Starter => {
            let attempted = row.state()?.get("equipment").is_none();
            (
                restore_starter_equipment(snapshot, row, now)?,
                attempted,
                true,
            )
        }
        SelectionStage::LevelDirect => {
            let next = reconcile_level_direct(row)?;
            let attempted = next != *row;
            (next, attempted, true)
        }
        SelectionStage::Growth => {
            let premium = PremiumView::read(&snapshot.globals, &row.account_id)?;
            let next = reconcile_growth(row, &premium, now)?;
            let attempted = next != *row;
            (next, attempted, false)
        }
        SelectionStage::Guide => {
            let (next, attempted) = repair_guide_reward(snapshot, row, now)?;
            (next, attempted, true)
        }
        SelectionStage::AcceptedAppend => {
            let (next, attempted) = crate::selection_accepted::plan_append(snapshot, row, now)?;
            (next, attempted, true)
        }
        SelectionStage::AcceptedRetain => {
            let (next, attempted) = crate::selection_accepted::plan_retention(snapshot, row, now)?;
            (next, attempted, true)
        }
        SelectionStage::Hunt(parent) => {
            let step = crate::selection_story_hunt::pending_hunt(row, parent)?;
            if step == 0 {
                (row.clone(), false, true)
            } else if let Some(next) =
                crate::selection_story_hunt::finish(snapshot, row, step, now)?
            {
                (next, true, true)
            } else {
                stop_hunts = true;
                (row.clone(), false, true)
            }
        }
        SelectionStage::Perks => {
            let (next, attempted) = crate::selection_allowance::apply_room_and_diamond(
                snapshot,
                row,
                now,
                has_room,
                black_diamond,
            )?;
            (next, attempted, true)
        }
        SelectionStage::Avatar => {
            let next = AvatarOptionCatalog::pinned()?.normalize(row)?;
            let attempted = next != *row;
            (next, attempted, false)
        }
        SelectionStage::MythLight => {
            if let Some(next) = crate::myth_light_fd72::plan_repair(snapshot, row, now)? {
                (next, true, true)
            } else {
                (row.clone(), false, true)
            }
        }
        SelectionStage::DailyFatigue => {
            let before = row.state()?;
            let after = normalize_fatigue(&before, now)?;
            let attempted = after != before;
            let mut next = row.clone();
            if attempted {
                next.state_json = after.to_string();
            }
            (next, attempted, false)
        }
        SelectionStage::LegacyFragments => {
            if crate::period_inventory::effective_inventory(&row.state()?, now)
                .iter()
                .any(|i| (490017334..=490017337).contains(&i.1))
            {
                return Err(invalid());
            }
            (row.clone(), false, true)
        }
        SelectionStage::DenseOre => {
            let (next, attempted) = normalize_dense_ore(snapshot, row, now)?;
            (next, attempted, true)
        }
        SelectionStage::Medals => {
            let next = migrate_medals(row, now)?;
            let next = crate::selection_emblems::migrate(&next, now)?;
            let next = crate::growth_points::migrate(next)?;
            let attempted = next != *row;
            (next, attempted, false)
        }
        SelectionStage::SharedQuests => {
            let (next, attempted) =
                crate::selection_sync::synchronize_account_quests(snapshot, row, now)?;
            (next, attempted, true)
        }
        SelectionStage::MailMarker => {
            let mut state = row.state()?;
            let attempted = row.level >= 100
                && state
                    .get("level100_highest_mail_sent")
                    .and_then(Value::as_bool)
                    != Some(true);
            let mut next = row.clone();
            if attempted {
                state["level100_highest_mail_sent"] = Value::Bool(true);
                // MarkLevel100HighestMailSent commits JsonNode.ToJsonString.
                // Preserve its default escaping even when no switch pruning
                // changes the candidate before the physical save.
                next.state_json = crate::source_state_json::state(&state)?;
            }
            (next, attempted, false)
        }
    };
    if attempted && !projected {
        next = commit_projection(snapshot, row, &next, now)?;
    }
    Ok(SelectionStagePlan {
        stage,
        before: row.clone(),
        next,
        attempted,
        kind,
        failure,
        stop_hunts,
    })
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
    // The account-wallet transfer has a separate world plan. Preserve that
    // admission boundary until its original source operation is implemented.
    plan_stage(snapshot, &row, SelectionStage::LegacyFragments, now)?;
    let (after, attempted) = normalize_dense_ore(snapshot, &row, now)?;
    if attempted {
        row = after;
        commits.push("DenseOre");
    }
    let after = migrate_medals(&row, now)?;
    let after = crate::selection_emblems::migrate(&after, now)?;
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
