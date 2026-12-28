//! Four original ordinary public NPC meetings. This records only the
//! existing dialogue-readiness fact; no quest is completed or rewarded here.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, accepted_ids, ids},
    room_loading::RoomRuntime,
    selection_session::RequestedRoster,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn target(body: &[u8]) -> Option<(u32, u32)> {
    if !matches!(body.len(), 6 | 7) || body[..2] != [33, 0] {
        return None;
    }
    let id = u32::from(u16::from_le_bytes([body[2], body[3]]));
    let prior = match id {
        4873 => 3145,
        4875 => 3148,
        3153 => 3152,
        3155 => 3154,
        _ => return None,
    };
    Some((id, prior))
}

pub(crate) fn request(body: &[u8]) -> bool {
    target(body).is_some()
}

pub(crate) struct Scope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub authority: Option<&'a RequestedRoster>,
    pub runtime: &'a RoomRuntime,
    pub body: &'a [u8],
    pub now: i64,
}

pub(crate) enum Meeting {
    Rejected,
    Unchanged,
    Saved(Box<PreparedSessionCommand>),
}

// The caller uses the ordinary authenticated selected-role dispatcher.
// A repeat is a read of the already durable fact, not another save.
pub(crate) fn execute(store: &NativeMysqlStore, scope: Scope<'_>) -> Result<Meeting, StoreError> {
    let (Some(row), Some(account), Some(authority), Some((id, prior))) = (
        scope.row,
        scope.account,
        scope.authority,
        target(scope.body),
    ) else {
        return Ok(Meeting::Rejected);
    };
    let runtime = scope.runtime;
    if !scope.current
        || row.account_id != account
        || scope.body.last() != Some(&0)
        || runtime.phase != "Town"
        || runtime.town != 38
        || runtime.area != 0
        || !runtime.accepted_quests.contains(&id)
    {
        return Ok(Meeting::Rejected);
    }
    let logical = &authority.row;
    let state = logical.state()?;
    let active = accepted_ids(&state)?.into_iter().collect::<BTreeSet<_>>();
    let done = ids(&state, "completed_quests")?
        .into_iter()
        .collect::<BTreeSet<_>>();
    let catalog = NativeQuestCatalog::pinned()?;
    let objectives = NativeQuestProgressCatalog::pinned()?;
    if !active.contains(&id)
        || done.contains(&id)
        || !done.contains(&prior)
        || logical.level >= 100
        || !catalog.acceptance_plain_scope(id)
        || !catalog.acceptance_character_eligible(logical, id)?
        || !catalog.requirements_state(id, &done)
        || !catalog.finish_step_allowed(id, &active, &done)
        || !objectives.is_npc_or_collection_objective(id)
        || !objectives.ordinary_finish_costs(id).is_empty()
    {
        return Ok(Meeting::Rejected);
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(account)?;
        if crate::selection_session::fixed_view_revision(&snapshot, account)?
            != authority.fixed_revision
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|r| r.id == row.id && r.account_id == account)
            .ok_or(StoreError::RevisionConflict)?;
        use crate::selection_switch::{commit_projection, source_selected_physical};
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let mut next = before.state()?;
        if next.get("npc_quest_ready").is_none_or(Value::is_null) {
            next["npc_quest_ready"] = json!({});
        }
        let Some(ready) = next["npc_quest_ready"].as_object_mut() else {
            return Ok(Meeting::Rejected);
        };
        if ready.get(&id.to_string()) == Some(&json!(true)) {
            return Ok(Meeting::Unchanged);
        }
        ready.insert(id.to_string(), json!(true));
        let mut candidate = before.clone();
        candidate.state_json = next.to_string();
        let candidate = commit_projection(&snapshot, before, &candidate, scope.now)?;
        // No other physical role field, material, account, or world record changes.
        if candidate.state()? != next {
            return Ok(Meeting::Rejected);
        }
        store
            .save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true)
            .map(|saved| Meeting::Saved(Box::new(saved)))
    })();
    match attempt {
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(Meeting::Rejected),
        other => other,
    }
}

pub(crate) fn ack(row: &CharacterRecord, body: &[u8], now: i64) -> Result<[u8; 7], StoreError> {
    let (id, _) = target(body).ok_or(StoreError::InvalidRecord)?;
    let progress = NativeQuestProgressView::new(
        row,
        NativeQuestCatalog::pinned()?,
        NativeQuestProgressCatalog::pinned()?,
        now,
    )?
    .remaining(id)?;
    let mut ack = [0; 7];
    ack[0] = 1;
    ack[1..3].copy_from_slice(&(id as u16).to_le_bytes());
    ack[3..].copy_from_slice(&progress.to_le_bytes());
    Ok(ack)
}
