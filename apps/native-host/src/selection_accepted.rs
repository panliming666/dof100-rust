//! Preserve C4's append and retention as two actual CommitQuestList calls.
use crate::{
    quest_progress::NativeQuestProgressCatalog,
    quests::{NativeQuestCatalog, accepted_ids, ids},
    selection_switch::commit_projection,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Clear {
    quest: u32,
    sub_type: i32,
    required: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Chains {
    commit: String,
    clears: Vec<Clear>,
}
fn chains() -> Result<&'static Chains, StoreError> {
    static DATA: OnceLock<Result<Chains, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let value: Chains =
            serde_json::from_str(include_str!("../resources/native-entry/quest-catalog.json"))
                .map_err(|_| invalid())?;
        if value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f" {
            return Err(invalid());
        }
        Ok(value)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub(crate) fn required_subs(quest: u32) -> Result<&'static [u32], StoreError> {
    Ok(chains()?
        .clears
        .iter()
        .find(|c| c.quest == quest)
        .map(|c| c.required.as_slice())
        .unwrap_or(&[]))
}
pub fn automatic_subquests() -> Result<BTreeSet<u32>, StoreError> {
    Ok(chains()?
        .clears
        .iter()
        .filter(|c| c.sub_type == 2 || c.quest == 8736)
        .flat_map(|c| c.required.iter().copied())
        .collect())
}
pub(crate) fn append_steps(active: &mut Vec<u32>, completed: &[u32]) -> Result<(), StoreError> {
    if active.contains(&8736) && !completed.contains(&8736) {
        for id in required_subs(8736)? {
            if !active.contains(id) && !completed.contains(id) {
                active.push(*id)
            }
        }
    }
    for parent in active.clone() {
        if completed.contains(&parent) {
            continue;
        }
        if let Some(rule) = chains()?
            .clears
            .iter()
            .find(|c| c.quest == parent && c.sub_type == 2)
            && let Some(next) = rule.required.iter().find(|q| !completed.contains(q))
            && *next != 0
            && !active.contains(next)
        {
            active.push(*next)
        }
    }
    Ok(())
}
fn commit_list(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    active: &[u32],
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let mut state = row.state()?;
    let previous = accepted_ids(&state)?;
    // C4 can only add one of its fixed automatic subquests. The separate C31
    // mutator also binds pets, selects a faction, or lends the chalice; it has
    // a different contract and must not be represented by this entry point.
    for id in active.iter().filter(|id| !previous.contains(id)) {
        if !automatic_subquests()?.contains(id)
            || *id == 5654
            || matches!(*id, 3870..=3874)
            || NativeQuestProgressCatalog::pinned()?.is_pet_step(*id)
        {
            return Err(invalid());
        }
    }
    state["accepted_quests"] = json!(active);
    let mut next = row.clone();
    next.state_json = state.to_string();
    commit_projection(snapshot, row, &next, now)
}
pub struct AcceptedSelectionPlan {
    pub appended: CharacterRecord,
    pub character: CharacterRecord,
    pub committed: [bool; 2],
}
/// Recompute from the selected row after the preceding save's actual outcome.
pub fn plan_append(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<(CharacterRecord, bool), StoreError> {
    let state = row.state()?;
    let previous = accepted_ids(&state)?;
    let mut active = previous.clone();
    append_steps(&mut active, &ids(&state, "completed_quests")?)?;
    if active == previous {
        return Ok((row.clone(), false));
    }
    commit_list(snapshot, row, &active, now).map(|next| (next, true))
}
pub fn plan_retention(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<(CharacterRecord, bool), StoreError> {
    let active = accepted_ids(&row.state()?)?;
    let retained = NativeQuestCatalog::pinned()?.effective_accepted(row, true)?;
    if retained == active {
        return Ok((row.clone(), false));
    }
    commit_list(snapshot, row, &retained, now).map(|next| (next, true))
}
pub fn reconcile_accepted(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<AcceptedSelectionPlan, StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let (appended, first) = plan_append(snapshot, row, now)?;
    let (character, second) = plan_retention(snapshot, &appended, now)?;
    Ok(AcceptedSelectionPlan {
        appended,
        character,
        committed: [first, second],
    })
}
