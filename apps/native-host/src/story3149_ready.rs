//! Original ordinary 3149 target-room readiness. This prepares only the
//! independently saved quest fact; the host must already possess its real
//! terminal source-enemy proof and perform the actual owner/revision CAS.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::NativeQuestCatalog,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    story3149_combat::VerifiedStory3149Clear,
    town_entry::EntryPacket,
};
use serde_json::json;

const QUEST: u32 = 3149;

/// A structural observation of the original single readiness write. This
/// is not a terminal token, owner credential, C34 hand-in, or reward.
pub(crate) fn ready_transition_observed(
    before: &CharacterRecord,
    after: &CharacterRecord,
) -> Result<bool, StoreError> {
    let mut expected_state = before.state()?;
    if expected_state["accepted_quests"] != json!([QUEST])
        || expected_state["completed_quests"]
            != json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875])
        || expected_state["wisdom_map_ready"] != json!({})
        || !expected_state["story_clear_entry"]
            .as_i64()
            .is_some_and(|previous| {
                crate::story3149_archive::pre_ready_shape(&expected_state, previous)
            })
    {
        return Ok(false);
    }
    expected_state["wisdom_map_ready"] = json!({"3149":true});
    let mut expected = before.clone();
    expected.state_json = after.state_json.clone();
    Ok(expected == *after && after.state()? == expected_state)
}

/// Return the original readiness candidate and active-task notification
/// only from the independently verified actual source terminal. The caller
/// must commit this candidate first, then adopt the physical result and
/// publish N561; no automatic C34, loot or settlement is performed here.
pub(crate) fn plan_ready(
    proof: &VerifiedStory3149Clear,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
) -> Result<Option<(CharacterRecord, EntryPacket)>, StoreError> {
    if !crate::story3149_entry::room_scope(snapshot, row, runtime, current_owner)?
        || !proof.matches_current(snapshot, row, runtime, current_owner)?
        || runtime.phase != "Dungeon"
        || runtime.pending_room.is_some()
        || runtime.room_load
        || runtime.settlement_started
        || runtime.settlement_published
    {
        return Ok(None);
    }
    let layout = crate::story3149_room::layout()?;
    if runtime.map_id != layout.target || layout.target != layout.boss {
        return Ok(None);
    }
    let state = row.state()?;
    let quests = NativeQuestCatalog::pinned()?;
    let done = quests.effective_completed(row)?.into_iter().collect();
    if state["accepted_quests"] != json!([QUEST])
        || state["wisdom_map_ready"] != json!({})
        || !quests.acceptance_character_eligible(row, QUEST)?
        || !quests.requirements_state(QUEST, &done)
        || !quests.effective_accepted(row, false)?.contains(&QUEST)
    {
        return Ok(None);
    }
    let progress = NativeQuestProgressCatalog::pinned()?;
    let logical = crate::inventory::runtime_row(snapshot, row, now)?;
    let before = NativeQuestProgressView::new(&logical, quests, progress, now)?;
    if before.remaining(QUEST)? != 1 {
        return Ok(None);
    }
    let mut next_state = state;
    next_state["wisdom_map_ready"] = json!({"3149":true});
    let mut candidate = row.clone();
    candidate.state_json = next_state.to_string();
    if !ready_transition_observed(row, &candidate)? {
        return Ok(None);
    }
    let logical = crate::inventory::runtime_row(snapshot, &candidate, now)?;
    let after = NativeQuestProgressView::new(&logical, quests, progress, now)?;
    if after.remaining(QUEST)? != 0 {
        return Ok(None);
    }
    Ok(Some((
        candidate,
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

    #[test]
    fn detached_unaccepted_state_is_not_a_ready_transition() {
        let row = CharacterRecord {
            id: 1,
            account_id: "detached".into(),
            slot: 0,
            name: "detached".into(),
            job: 9,
            level: 1,
            favorite_slot: 0,
            state_json: "{}".into(),
            other: Default::default(),
        };
        assert!(!ready_transition_observed(&row, &row).unwrap());
    }
}
