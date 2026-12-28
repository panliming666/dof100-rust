//! Candidate for the original 3054 map-step save, exclusively downstream
//! of the private current 3146 combat-clear authority. No event parser,
//! independent completion request, store call, settlement or reward here.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    story3146_combat::VerifiedStory3146Clear,
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const PARENT: u32 = 3146;
const CHILD: u32 = 3054;
const PROGRESS_MAPS: [&str; 6] = [
    "npc_quest_ready",
    "epic_hunt_counts",
    "quest_hunt_ready",
    "wisdom_map_ready",
    "quest_clear_counts",
    "quest_last_clear_day",
];

fn raw_list(state: &Value, key: &str) -> Option<Vec<u16>> {
    state
        .get(key)?
        .as_array()?
        .iter()
        .map(|id| u16::try_from(id.as_u64()?).ok())
        .collect()
}

fn observed_progress(
    state: &Value,
) -> BTreeMap<String, BTreeMap<String, Value>> {
    PROGRESS_MAPS
        .iter()
        .filter_map(|key| {
            state
                .get(*key)
                .and_then(Value::as_object)
                .map(|map| {
                    (
                        (*key).to_owned(),
                        map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                    )
                })
        })
        .collect()
}

/// The private combat token revalidates the current physical row, owner,
/// admitted entry and original actual clear before it can return its domain
/// projection. This adapter cannot manufacture the token or an event.
/// The caller must perform its existing fresh-revision CAS and adopt the
/// saved row before publishing these ordered ordinary notices.
pub(crate) fn plan_3054(
    proof: &VerifiedStory3146Clear,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
) -> Result<Option<(CharacterRecord, Vec<EntryPacket>)>, StoreError> {
    if !current_owner
        || row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|saved| saved == row)
        || !runtime.accepted_quests.contains(&PARENT)
        || !runtime.accepted_quests.contains(&CHILD)
        || !proof.matches_current(snapshot, row, runtime, current_owner)?
    {
        return Ok(None);
    }
    // This narrow ordinary path has no implementation of other activity or
    // pass credit. Keep their existing states outside the candidate.
    if snapshot
        .globals
        .get("BattlePass")
        .and_then(|v| v.get(&row.account_id))
        .is_some_and(|v| !v.is_null())
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    if state.get("blade_song").is_some_and(|v| !v.is_null()) {
        return Ok(None);
    }
    let (Some(active), Some(done)) = (
        raw_list(&state, "accepted_quests"),
        raw_list(&state, "completed_quests"),
    ) else {
        return Ok(None);
    };
    let Some(projection) = proof.domain_projection(
        snapshot,
        row,
        runtime,
        current_owner,
        &active,
        &done,
    )? else {
        return Ok(None);
    };
    if projection.expected_active() != active.as_slice()
        || projection.expected_completed() != done.as_slice() {
        return Ok(None);
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let active_ids: Vec<u32> = active.iter().copied().map(u32::from).collect();
    let raw_done: BTreeSet<u32> = done.iter().copied().map(u32::from).collect();
    let effective_done = catalog.effective_completed(row)?.into_iter().collect();
    if !catalog.requirements_state(PARENT, &effective_done)
        || !catalog.character_eligible_state(row, &state, PARENT, &active_ids, &effective_done)?
        || !catalog.character_eligible_state(row, &state, CHILD, &active_ids, &effective_done)?
        || !catalog.finish_step_allowed(CHILD, &active_ids.iter().copied().collect(), &raw_done)
        || !catalog.effective_accepted(row, false)?.contains(&CHILD)
    {
        return Ok(None);
    }
    let progress = NativeQuestProgressCatalog::pinned()?;
    let logical = crate::inventory::runtime_row(snapshot, row, now)?;
    let before = NativeQuestProgressView::new(&logical, catalog, progress, now)?;
    if before.remaining(PARENT)? != 1 {
        return Ok(None);
    }

    // The original map step has no ordinary quest reward. Preserve every
    // other raw field. Reuse the detached original progress cleanup and
    // remove only its key from the existing JSON objects, preserving their
    // relative key order and every malformed/non-object field untouched.
    let expected_progress = projection.project_progress_sections(
        &active,
        &done,
        &observed_progress(&state),
    ).ok_or(StoreError::InvalidRecord)?;
    state["accepted_quests"] = json!(projection.next_active());
    state["completed_quests"] = json!(projection.next_completed());
    for key in PROGRESS_MAPS {
        if let Some(map) = state.get_mut(key).and_then(Value::as_object_mut) {
            map.shift_remove("3054");
        }
    }
    if observed_progress(&state) != expected_progress {
        return Err(StoreError::InvalidRecord);
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    let next = crate::selection_switch::commit_projection(snapshot, row, &next, now)?;
    let logical = crate::inventory::runtime_row(snapshot, &next, now)?;
    let after = NativeQuestProgressView::new(&logical, catalog, progress, now)?;
    if after.remaining(PARENT)? != 0
        || !catalog.effective_accepted(&logical, false)?.contains(&PARENT)
    {
        return Ok(None);
    }

    let events = BTreeSet::new();
    let environment = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    // Source RecordStoryRoomAsync publishes these only after the independent
    // successful FinishMapStep save. This is not an acknowledgement or
    // clearance response, and cannot mark the parent complete.
    let packets = vec![
            EntryPacket {
                class: 0,
                opcode: 342,
                body: catalog.completed342_body(&next)?,
                compressed: true,
            },
            EntryPacket {
                class: 0,
                opcode: 21,
                body: catalog
                    .entry_view(&logical, &environment)?
                    .available_quest21()
                    .to_vec(),
                compressed: false,
            },
            EntryPacket {
                class: 0,
                opcode: 561,
                body: after.active561()?,
                compressed: false,
            },
    ];
    Ok(Some((next, packets)))
}
