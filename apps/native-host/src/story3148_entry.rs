//! Narrow original ordinary 3148 entry preflight for the existing native
//! transaction. This observation does not admit a run or create a live
//! witness; the actual successful storage transaction is the only signer.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use dof100_domain::native_ordinary_pickup_receipt::{
    CardReceiptPhase, ReceiptVisit,
    fourth_visit::{ClosedThreeVisitBaseline, observe_baseline, receipts_match},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

/// Keep this special story separate from the existing base dungeon 9 even
/// when the selected cache and physical accepted lists disagree.
pub(super) fn requested(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    dungeon: u32,
) -> Result<bool, StoreError> {
    Ok(dungeon == 9
        && (runtime.accepted_quests.contains(&3148)
            || crate::quests::accepted_ids(&row.state()?)?.contains(&3148)))
}

/// Raw observation only, containing a canonical historical baseline bound
/// to the proposed actual server entry and its normal planned fatigue. It
/// cannot be used as a runtime visit until the original CAS has succeeded.
pub(super) struct EntryObservation {
    pub(super) baseline: ClosedThreeVisitBaseline,
    remaining_fatigue: i32,
    abandoned_history: bool,
}

fn observed_baseline(state: &Value, current: ReceiptVisit) -> Option<ClosedThreeVisitBaseline> {
    let third = state.get("story_clear_entry")?.as_i64()?;
    let third_visit = ReceiptVisit::from_ticks(third)?;
    let receipts = state.get("dungeon_reward_receipts")?.as_object()?;
    let mut cards = BTreeSet::new();
    for name in receipts.keys().filter(|key| key.starts_with("card:")) {
        let ticks = name.strip_prefix("card:")?.parse::<i64>().ok()?;
        if ticks <= 0 || name.as_str() != format!("card:{ticks}") || !cards.insert(ticks) {
            return None;
        }
    }
    if cards.len() != 3 || cards.last().copied() != Some(third) {
        return None;
    }
    let mut cards = cards.into_iter();
    observe_baseline(
        ReceiptVisit::from_ticks(cards.next()?)?,
        ReceiptVisit::from_ticks(cards.next()?)?,
        third_visit,
        current,
        receipts
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_bool())),
    )
}

/// Only the persisted accepted fourth ordinary quest after the original
/// completed third visit. This is a read-only selection shape, not an
/// entry witness or new quest authorization.
pub(super) fn reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    job == 9
        && (8..70).contains(&level)
        && state["tutorial_finished"].as_bool() == Some(true)
        && state["accepted_quests"] == json!([3148])
        && state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146, 3147])
        && state["wisdom_map_ready"] == json!({})
        && state["npc_quest_ready"] == json!({})
        && ["pending_story_cards", "pending_story_card_mail"]
            .iter()
            .all(|field| {
                state.get(*field).is_none_or(|value| {
                    value.is_null() || value.as_object().is_some_and(|m| m.is_empty())
                })
            })
        && state["story_clear_entry"].as_i64().is_some_and(|third| {
            crate::story3147_archive::closed_three_receipts_observed(state, third)
        })
}

/// Check the actual currently selected, physically matching role and
/// source catalog before the original remember/entry side effects. The
/// ordinary active quest, normal gate and new visit are independently
/// rechecked inside the storage command, never inferred from the request.
pub(super) fn preflight(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    difficulty: u8,
    now: i64,
    entered_ticks: i64,
) -> Result<Option<EntryObservation>, StoreError> {
    if !current_owner
        || snapshot.account.id != row.account_id
        || snapshot
            .characters
            .iter()
            .filter(|physical| physical.id == row.id)
            .count()
            != 1
        || !snapshot.characters.iter().any(|physical| physical == row)
        || row.job != 9
        || !(8..70).contains(&row.level)
        || runtime.phase != "Town"
        || runtime.town != 38
        || runtime.area != 2
        || runtime.player_dead
        || runtime.x <= 0
        || runtime.y <= 0
        || runtime.dir > 7
        || runtime.accepted_quests.as_slice() != [3148]
        || difficulty != 0
        || crate::ordinary3_entry::pet_serial(row)? != 0
        || snapshot
            .globals
            .get("DevilServices")
            .and_then(|services| services.get(&row.account_id))
            .is_some_and(|value| !value.is_null())
    {
        return Ok(None);
    }
    let state = row.state()?;
    let abandoned = if state.get("story3147_abandoned_visits").is_some() {
        let Some(history) = crate::story3147_abandoned::read_current(snapshot, row)? else {
            return Ok(None);
        };
        Some(history)
    } else {
        None
    };
    let source_shape = abandoned
        .as_ref()
        .map_or(&state, |history| history.source_shape());
    if state.get("accepted_quests") != Some(&json!([3148]))
        || !reselect_archive_observed(source_shape, row.job, row.level)
    {
        return Ok(None);
    }
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let done = quests.effective_completed(row)?.into_iter().collect();
    if !quests.acceptance_character_eligible(row, 3148)?
        || !quests.requirements_state(3148, &done)
        || !quests.manual_acceptance_scope(3148)
    {
        return Ok(None);
    }
    let Some(current) = ReceiptVisit::from_ticks(entered_ticks) else {
        return Ok(None);
    };
    let Some(baseline) = (if let Some(history) = abandoned.as_ref() {
        history.fourth_baseline(&state, current)
    } else {
        observed_baseline(&state, current)
    }) else {
        return Ok(None);
    };
    // The actual fixed-source story-room loader validates every original
    // room. Never substitute the ordinary dungeon 9's unrelated first map.
    let layout = crate::story3148_room::layout()?;
    let body = crate::story3148_room::room_body(layout.first, None)?;
    if layout.quest != 3148
        || layout.dungeon != 9
        || layout.maze != 1
        || layout.rooms.len() != 6
        || !crate::story3148_room::enemy_ids(layout.first)?.is_empty()
        || body.len() < 23
        || layout
            .rooms
            .iter()
            .find(|room| room.id == layout.first)
            .is_none_or(|room| room.layer || body[0] != room.x || body[1] != room.y)
    {
        return Err(invalid());
    }

    let fatigue = crate::daily_fatigue::normalize_fatigue(&state, now)?;
    let number = |value: Option<&Value>, default: i32| {
        value
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(default)
    };
    let raw_limit = number(fatigue.get("fatigue_limit"), 156);
    let limit = raw_limit.clamp(0, 65535);
    let available = number(fatigue.get("fatigue"), limit).clamp(0, limit);
    let readable = fatigue
        .get("fatigue")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .map_or(156, |v| v.clamp(0, raw_limit.max(0)));
    if available <= 0 || readable != available {
        return Ok(None);
    }
    Ok(Some(EntryObservation {
        baseline,
        remaining_fatigue: available - 1,
        abandoned_history: abandoned.is_some(),
    }))
}

/// Before any physical write verify the existing normal planner's candidate
/// and selected room. No extra item, quest, receipt, or experience
/// transaction is introduced by the narrow story entry.
pub(super) fn candidate_matches(
    observation: &EntryObservation,
    before: &CharacterRecord,
    after: &CharacterRecord,
    runtime: &RoomRuntime,
    entered_ticks: i64,
    now: i64,
) -> Result<bool, StoreError> {
    let old = before.state()?;
    let new = after.state()?;
    let layout = crate::story3148_room::layout()?;
    let Some((first_index, first)) = layout
        .rooms
        .iter()
        .enumerate()
        .find(|(_, room)| room.id == layout.first)
    else {
        return Err(invalid());
    };
    let Some(current) = ReceiptVisit::from_ticks(entered_ticks) else {
        return Ok(false);
    };
    let Some(receipts) = new
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
    else {
        return Ok(false);
    };
    Ok(before.id == after.id
        && before.account_id == after.account_id
        && before.slot == after.slot
        && before.job == after.job
        && before.level == after.level
        && before.name == after.name
        && before.favorite_slot == after.favorite_slot
        && before.other == after.other
        && before.effective_experience()? == after.effective_experience()?
        && crate::tutorial_flags::inventory(&old, now)
            == crate::tutorial_flags::inventory(&new, now)
        && old.get("gold") == new.get("gold")
        && old.get("accepted_quests") == new.get("accepted_quests")
        && old.get("completed_quests") == new.get("completed_quests")
        && old.get("story_clear_entry") == new.get("story_clear_entry")
        && old.get("dungeon_reward_receipts") == new.get("dungeon_reward_receipts")
        && old.get("wisdom_map_ready") == new.get("wisdom_map_ready")
        && old.get("npc_quest_ready") == new.get("npc_quest_ready")
        && old.get("story3147_abandoned_visits") == new.get("story3147_abandoned_visits")
        && (if observation.abandoned_history {
            crate::story3148_archive::pre_ready_shape(
                &new,
                old.get("story_clear_entry")
                    .and_then(Value::as_i64)
                    .unwrap_or(0),
            )
        } else {
            reselect_archive_observed(&new, after.job, after.level)
        })
        && receipts_match(
            &observation.baseline,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            receipts
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
            &BTreeSet::new(),
        )
        && new.get("fatigue").and_then(Value::as_i64)
            == Some(i64::from(observation.remaining_fatigue))
        && runtime.phase == "DungeonSelect"
        && runtime.dungeon_id == 9
        && !runtime.in_login_room
        && runtime.dungeon_difficulty == 0
        && runtime.siroco_chain_quest == 3148
        && runtime.accepted_quests.as_slice() == [3148]
        && runtime.active_dungeon_route.as_ref()
            == Some(&serde_json::to_value(layout).map_err(|_| invalid())?)
        && runtime.map_id == layout.first
        && i32::try_from(first_index).ok() == Some(runtime.room)
        && runtime.pending_room == Some([u32::from(first.x), u32::from(first.y), first.id])
        && runtime.room_load
        && runtime.loaded_rooms.is_empty()
        && runtime.killed_by_map.is_empty()
        && runtime.ground_drops.is_empty()
        && !runtime.settlement_started
        && !runtime.settlement_published
        && runtime.story3148_entry.is_none()
        && runtime.story3148_terminal.is_none()
        && runtime.story3148_settled.is_none()
        && runtime.story3148_pickup_ledger.is_none()
        && runtime.story3147_entry.is_none()
        && runtime.story3147_terminal.is_none()
        && runtime.story3147_settled.is_none()
        && runtime.story3147_pickup_ledger.is_none()
        && runtime.story3146_terminal.is_none()
        && runtime.story3146_settled.is_none()
        && runtime.story3146_pickup_ledger.is_none()
        && runtime.material_run_paid
        && runtime.entry_pet_serial == 0
        && runtime.pet_fatigue_paid == 0
        && runtime.dungeon_entered_at_ticks == entered_ticks
        && runtime.pre_dungeon_town == 38
        && runtime.pre_dungeon_area == 2)
}

/// Read-only live scope for the original C37/C45 handlers. A caller must
/// still validate the actual pending/loaded room and original movement.
/// The private entry witness compares the actual committed current pickup
/// ledger with the complete retained history, not any raw receipt prefix.
pub(super) fn room_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    let Some(witness) = runtime.story3148_entry.as_ref() else {
        return Ok(false);
    };
    witness.matches_room_scope(snapshot, row, runtime, current_owner)
}

/// Actual persisted target readiness can only be used with the private
/// current terminal witness which verified the original source enemies.
pub(super) fn terminal_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    let Some(witness) = runtime.story3148_entry.as_ref() else {
        return Ok(false);
    };
    witness.matches_terminal_scope(snapshot, row, runtime, current_owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_closed_three_baseline_is_bound_to_a_later_visit() {
        // Only raw structural metadata; no role, qualifying quest, owner,
        // entry, pickup or physical store authority is constructed.
        let state = json!({
            "story_clear_entry": 30,
            "dungeon_reward_receipts": {"card:10":true,"card:20":true,"pickup:20:7":true,"card:30":true,"pickup:30:8":true}
        });
        assert!(observed_baseline(&state, ReceiptVisit::from_ticks(40).unwrap()).is_some());
        assert!(observed_baseline(&state, ReceiptVisit::from_ticks(30).unwrap()).is_none());
        let mut wrong = state.clone();
        wrong["dungeon_reward_receipts"]["pickup:40:7"] = json!(true);
        assert!(observed_baseline(&wrong, ReceiptVisit::from_ticks(40).unwrap()).is_none());
    }

    #[test]
    fn external_room_view_cannot_create_a_fourth_entry_witness() {
        let mut value = serde_json::to_value(RoomRuntime::default()).unwrap();
        assert!(value.get("Story3148Entry").is_none());
        value["Story3148Entry"] = json!({"untrusted":true});
        let runtime: RoomRuntime = serde_json::from_value(value).unwrap();
        assert!(runtime.story3148_entry.is_none());
    }
}
