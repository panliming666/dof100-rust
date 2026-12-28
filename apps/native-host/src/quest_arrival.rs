//! Original direct C33 arrival for one already-open ordinary story objective.
//! No quest completion, reward, movement retry, or scenario admission is added.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, accepted_ids, ids},
    room_loading::RoomRuntime,
    selection_session::RequestedRoster,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
};
use serde_json::{Value, json};

const QUEST: u32 = 3218;

/// Preserve other C33 requests and the source outer malformed-length silence.
pub(crate) fn request(body: &[u8]) -> bool {
    matches!(body.len(), 6 | 7)
        && body[..2] == [33, 0]
        && u32::from(u16::from_le_bytes([body[2], body[3]])) == QUEST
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

/// Exact direct arrival only after an ordinary C31 and actual town movement.
/// Unknown pending/retry states retain their existing closed behavior.
pub(crate) fn execute(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    let (Some(row), Some(account), Some(authority)) = (scope.row, scope.account, scope.authority)
    else {
        return Ok(None);
    };
    let runtime = scope.runtime;
    if !scope.current
        || row.account_id != account
        || !request(scope.body)
        || scope.body.len() != 6
        || scope.body[4..] != [0, 0]
        || runtime.phase != "Town"
        || runtime.town != 39
        || runtime.area != 0
        || runtime.pending_story_walk.is_some()
        || !(932..1732).contains(&runtime.x)
        || !(159..459).contains(&runtime.y)
        || !runtime.accepted_quests.contains(&QUEST)
    {
        return Ok(None);
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let logical = &authority.row;
    let state = logical.state()?;
    let completed = ids(&state, "completed_quests")?;
    if !accepted_ids(&state)?.contains(&QUEST)
        || completed.contains(&QUEST)
        || !completed.contains(&3156)
        || !completed.contains(&3217)
        || !catalog.acceptance_character_eligible(logical, QUEST)?
        || !catalog.requirements_state(QUEST, &completed.into_iter().collect())
    {
        return Ok(None);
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
        // Narrow durable fact only. Preserve the physical row and all existing
        // assets, account, and world globals; do not normalize unrelated data.
        let mut next = before.state()?;
        if next.get("wisdom_map_ready").is_none_or(Value::is_null) {
            next["wisdom_map_ready"] = json!({});
        }
        let Some(ready) = next["wisdom_map_ready"].as_object_mut() else {
            return Ok(None);
        };
        ready.insert(QUEST.to_string(), json!(true));
        let mut candidate = before.clone();
        candidate.state_json = next.to_string();
        let candidate = commit_projection(&snapshot, before, &candidate, scope.now)?;
        if candidate.state()? != next {
            return Ok(None);
        }
        store
            .save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true)
            .map(Some)
    })();
    match attempt {
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(None),
        other => other,
    }
}

pub(crate) fn ack() -> [u8; 7] {
    let mut ack = [0; 7];
    ack[0] = 1;
    ack[1..3].copy_from_slice(&(QUEST as u16).to_le_bytes());
    ack
}

pub(crate) fn active(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let logical = crate::inventory::runtime_row(snapshot, row, now)?;
    NativeQuestProgressView::new(
        &logical,
        NativeQuestCatalog::pinned()?,
        NativeQuestProgressCatalog::pinned()?,
        now,
    )?
    .active561()
}
