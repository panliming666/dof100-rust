//! Ordinary introductory quest room objective. The caller owns the validated
//! current entry and each independent physical save; this planner only
//! prepares its single quest fact and original active-task notification.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, accepted_ids, ids},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

const QUEST: u32 = 3145;

/// Prepare the original independent room-ready fact after real target-room
/// evidence. The caller must commit the physical row with its latest revision
/// and publish the returned notification only after that save succeeds.
/// This does not complete the quest, settle the dungeon, or grant any reward.
pub(crate) fn plan_ready(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
) -> Result<Option<(CharacterRecord, EntryPacket)>, StoreError> {
    if !current_owner
        || snapshot.account.id != row.account_id
        || !snapshot.characters.iter().any(|saved| saved == row)
        || !runtime.accepted_quests.contains(&QUEST)
        || !crate::story3145_combat::target_ready(snapshot, row, runtime, current_owner)?
    {
        return Ok(None);
    }

    let mut state = row.state()?;
    // A legacy inferred initial quest is not an actual accepted task in this
    // route. The ordinary new-character path already stores both lists.
    if !state.get("accepted_quests").is_some_and(Value::is_array)
        || !state.get("completed_quests").is_some_and(Value::is_array)
    {
        return Ok(None);
    }
    let accepted = accepted_ids(&state)?;
    let done = ids(&state, "completed_quests")?;
    let quests = NativeQuestCatalog::pinned()?;
    if !accepted.contains(&QUEST)
        || done.contains(&QUEST)
        || !quests.requirements_state(QUEST, &done.iter().copied().collect())
        || !quests.character_eligible_state(
            row,
            &state,
            QUEST,
            &accepted,
            &done.iter().copied().collect(),
        )?
        || !quests.effective_accepted(row, false)?.contains(&QUEST)
    {
        return Ok(None);
    }
    match state.get("wisdom_map_ready") {
        None | Some(Value::Null) => {}
        Some(Value::Object(flags)) => match flags.get(&QUEST.to_string()) {
            None | Some(Value::Bool(false)) | Some(Value::Null) => {}
            Some(_) => return Ok(None),
        },
        // Do not replace a malformed or unsupported existing document.
        _ => return Ok(None),
    }

    let progress = NativeQuestProgressCatalog::pinned()?;
    let logical = crate::inventory::runtime_row(snapshot, row, now)?;
    let before = NativeQuestProgressView::new(&logical, quests, progress, now)?;
    if before.remaining(QUEST)? != 1 {
        return Ok(None);
    }

    if state.get("wisdom_map_ready").is_none_or(Value::is_null) {
        state["wisdom_map_ready"] = json!({});
    }
    state["wisdom_map_ready"][QUEST.to_string()] = json!(true);
    let mut next = row.clone();
    next.state_json = state.to_string();

    let logical = crate::inventory::runtime_row(snapshot, &next, now)?;
    let after = NativeQuestProgressView::new(&logical, quests, progress, now)?;
    if after.remaining(QUEST)? != 0 {
        return Ok(None);
    }
    Ok(Some((
        next,
        EntryPacket {
            class: 0,
            opcode: 561,
            body: after.active561()?,
            compressed: false,
        },
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use std::collections::BTreeMap;

    #[test]
    fn detached_noncurrent_and_unaccepted_rows_never_prepare_readiness() {
        // Invalid detached inputs only: no real entry, no accepted or completed
        // tasks, no reward, and no physical fixture or server is constructed.
        let owner = AccountRecord {
            id: "synthetic".into(),
            created: 0,
            password_hash: None,
            other: BTreeMap::new(),
        };
        let row = CharacterRecord {
            id: 1,
            account_id: owner.id.clone(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level: 1,
            job: 9,
            state_json: json!({"accepted_quests": [], "completed_quests": []}).to_string(),
            other: BTreeMap::new(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: json!({}),
            account: owner,
            characters: vec![row.clone()],
        };
        let runtime = RoomRuntime::default();
        for current in [false, true] {
            assert!(
                plan_ready(&snapshot, &row, &runtime, current, 0)
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(snapshot.characters[0], row);
    }
}
