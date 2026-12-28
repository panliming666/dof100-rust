//! Narrow original 3145 return after the real current-entry card has been
//! claimed. No card creation, claim, delivery recovery or new owner transition.
use crate::{
    ordinary3_exit::{self, Ordinary3ExitContext},
    ordinary3_exit_session::{self, OrdinaryExitStep},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_rest::TownRestCache,
};
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn same_account(left: &AccountRecord, right: &AccountRecord) -> bool {
    left.id == right.id
        && left.created == right.created
        && left.password_hash == right.password_hash
        && left.other == right.other
}

fn empty_pending(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|value| value.is_null() || value.as_object().is_some_and(|v| v.is_empty()))
}

fn receipt_is_current(state: &Value, ticks: i64) -> bool {
    if ticks <= 0 || state.get("story_clear_entry").and_then(Value::as_i64) != Some(ticks) {
        return false;
    }
    let key = format!("card:{ticks}");
    state
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
        .and_then(|receipts| receipts.get(&key))
        .and_then(Value::as_bool)
        == Some(true)
        && empty_pending(state, "pending_story_cards")
        && empty_pending(state, "pending_story_card_mail")
}

/// A read-only exception for the exact completed settlement receipt of the
/// supported early story. Selection does not finish a quest or deliver a card.
pub(crate) fn validate_reselect_archive(row: &CharacterRecord) -> Result<(), StoreError> {
    let state = row.state()?;
    let ticks = state
        .get("story_clear_entry")
        .and_then(Value::as_i64)
        .ok_or_else(invalid)?;
    if row.job != 9
        || !(2..70).contains(&row.level)
        || state.get("tutorial_finished").and_then(Value::as_bool) != Some(true)
        || !receipt_is_current(&state, ticks)
    {
        return Err(invalid());
    }
    // Preserve the original supported ready-but-not-handed-in archive.
    let story_ready = state.get("accepted_quests") == Some(&serde_json::json!([3145]))
        && state.get("completed_quests").is_some_and(Value::is_array)
        && !crate::quests::ids(&state, "completed_quests")?.contains(&3145)
        && state.get("wisdom_map_ready") == Some(&serde_json::json!({"3145": true}));
    // The pinned source's actual C34 removes the readiness key, retains the
    // consumed card receipt, and permits an ordinary re-selection. The
    // following observed archives stop at the completed 4873 hand-in before
    // a new story is accepted. Active 3146 and later branches remain closed.
    let handed_in = state.get("completed_quests") == Some(&serde_json::json!([3145]))
        && state.get("wisdom_map_ready") == Some(&serde_json::json!({}));
    let no_active_quest = state.get("accepted_quests") == Some(&serde_json::json!([]))
        && empty_pending(&state, "npc_quest_ready");
    let next_meeting_ready = state.get("accepted_quests") == Some(&serde_json::json!([4873]))
        && state.get("npc_quest_ready") == Some(&serde_json::json!({"4873": true}));
    let meeting_handed_in = state.get("accepted_quests") == Some(&serde_json::json!([]))
        && state.get("completed_quests") == Some(&serde_json::json!([3145, 4873]))
        && state.get("wisdom_map_ready") == Some(&serde_json::json!({}))
        && state.get("npc_quest_ready") == Some(&serde_json::json!({}));
    if !(story_ready || handed_in && (no_active_quest || next_meeting_ready) || meeting_handed_in) {
        return Err(invalid());
    }
    Ok(())
}

fn current_solo_claim(row: &CharacterRecord, runtime: &RoomRuntime) -> bool {
    let cards = &runtime.cards;
    let Some(round) = cards.round.as_ref() else {
        return false;
    };
    cards.free_card_claimed
        && cards.card_layout_ready
        && (0..4).contains(&cards.free_card_index)
        && cards.paid_card_index == -1
        && !cards.paid_card_revealed
        && cards.auto_card_due_ticks == 0
        && cards.card_equipment != 0
        && round.members.as_slice() == [row.id]
        && round.rewards.len() == 1
        && round.rewards.get(&0) == Some(&cards.card_equipment)
        && round.gold.len() == 1
        && round
            .gold
            .get(&0)
            .is_some_and(|gold| (170..=23000).contains(gold))
        && round.free_owners.len() == 1
        && round.free_owners.get(&cards.free_card_index) == Some(&0)
        && round.paid_owners.is_empty()
        && round.field_card_mail.is_empty()
        && round.daybreak_counts.is_empty()
        && round.hope_counts.is_empty()
}

/// The original gate is shared by the two supported early stories.
pub(super) fn ordinary_story_return_location(row: &CharacterRecord, runtime: &RoomRuntime) -> bool {
    row.job == 9
        && (3..70).contains(&row.level)
        && runtime.phase == "Dungeon"
        && !runtime.in_login_room
        && !runtime.player_dead
        && runtime.settlement_started
        && runtime.settlement_published
        && runtime.pre_dungeon_town == 38
        && runtime.pre_dungeon_area == 2
        && runtime.pre_dungeon_x > 0
        && runtime.pre_dungeon_y > 0
        && runtime.pre_dungeon_dir <= 7
}

/// Return only the actual source-proven first story entry. The caller has
/// already completed the real current-entry card claim, and retains the
/// normal connection's current-owner command guard across this operation.
/// This location is the original gate, not a new public-street resume entry.
pub(crate) fn prepare_exit_after_card(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    prepare_exit_after_card_core(
        store, snapshot, row, body, context, cache, monotonic, false, false, false, false,
    )
}

pub(crate) fn prepare_exit_after_card_story3146(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    prepare_exit_after_card_core(
        store, snapshot, row, body, context, cache, monotonic, true, false, false, false,
    )
}

pub(crate) fn prepare_exit_after_card_story3147(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    prepare_exit_after_card_core(
        store, snapshot, row, body, context, cache, monotonic, false, true, false, false,
    )
}

pub(crate) fn prepare_exit_after_card_story3148(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    prepare_exit_after_card_core(
        store, snapshot, row, body, context, cache, monotonic, false, false, true, false,
    )
}

pub(crate) fn prepare_exit_after_card_story3149(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    prepare_exit_after_card_core(
        store, snapshot, row, body, context, cache, monotonic, false, false, false, true,
    )
}

#[allow(clippy::too_many_arguments)]
fn prepare_exit_after_card_core(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
    story3146: bool,
    story3147: bool,
    story3148: bool,
    story3149: bool,
) -> Result<OrdinaryExitStep, StoreError> {
    let runtime = context.runtime;
    if !context.selected
        || !context.current_owner
        || context.pending_clear
        || context.unclaimed_free_card
        || !body.is_empty()
        || row.job != 9
        || !(2..70).contains(&row.level)
        || runtime.phase != "Dungeon"
        || runtime.in_login_room
        || runtime.player_dead
        || !runtime.settlement_started
        || !runtime.settlement_published
        || runtime.pre_dungeon_town != 38
        || runtime.pre_dungeon_area != 2
        || runtime.pre_dungeon_x <= 0
        || runtime.pre_dungeon_y <= 0
        || runtime.pre_dungeon_dir > 7
        || !current_solo_claim(row, runtime)
        || !receipt_is_current(&row.state()?, runtime.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }

    // The ordinary exit may be a zero-write operation. Re-read the actual
    // physical account projection rather than trusting a stale cached role.
    let live = store.account_snapshot(&row.account_id)?;
    if live.account.id != row.account_id
        || live.revision != snapshot.revision
        || !same_account(&live.account, &snapshot.account)
        || live.characters != snapshot.characters
        || live.globals != snapshot.globals
        || live
            .characters
            .iter()
            .filter(|current| current.id == row.id)
            .count()
            != 1
        || !live.characters.iter().any(|current| current == row)
    {
        return Err(StoreError::RevisionConflict);
    }
    if story3149 {
        if story3146
            || story3147
            || story3148
            || !ordinary_story_return_location(row, runtime)
            || runtime
                .story3149_settled
                .as_ref()
                .ok_or_else(invalid)?
                .claimed_entries(&live, row, runtime, context.current_owner)?
                .is_none()
        {
            return Err(invalid());
        }
    } else if story3148 {
        if story3146
            || story3147
            || !ordinary_story_return_location(row, runtime)
            || runtime
                .story3148_settled
                .as_ref()
                .ok_or_else(invalid)?
                .claimed_entries(&live, row, runtime, context.current_owner)?
                .is_none()
        {
            return Err(invalid());
        }
    } else if story3147 {
        if story3146
            || !ordinary_story_return_location(row, runtime)
            || runtime
                .story3147_settled
                .as_ref()
                .ok_or_else(invalid)?
                .claimed_entries(&live, row, runtime, context.current_owner)?
                .is_none()
        {
            return Err(invalid());
        }
    } else if story3146 {
        if !ordinary_story_return_location(row, runtime)
            || runtime
                .story3146_settled
                .as_ref()
                .ok_or_else(invalid)?
                .claimed_entries(&live, row, runtime, context.current_owner)?
                .is_none()
        {
            return Err(invalid());
        }
    } else if !crate::story3145_combat::exit_ready(&live, row, runtime, context.current_owner)? {
        return Err(invalid());
    }

    // A cleared early route does not perform retreat or high-level title
    // accounting. Check the pure existing return planner first; the narrow
    // story exit must not introduce another physical write or asset change.
    let planned = ordinary3_exit::plan_after_card_attempt(
        &live,
        row,
        body,
        &Ordinary3ExitContext {
            rest_store_ok: true,
            title_store_ok: true,
            ..*context
        },
    )?;
    if planned.rest_candidate.is_some()
        || planned.title_candidate.is_some()
        || planned.town_rest_reset.is_some()
        || planned.character != *row
        || planned.runtime.phase != "Town"
        || planned.runtime.town != runtime.pre_dungeon_town
        || planned.runtime.area != runtime.pre_dungeon_area
        || planned.runtime.x != runtime.pre_dungeon_x
        || planned.runtime.y != runtime.pre_dungeon_y
        || planned.runtime.dir != runtime.pre_dungeon_dir
        || planned.runtime.player_dead
        || planned.runtime.accepted_quests != runtime.accepted_quests
    {
        return Err(invalid());
    }

    let step = ordinary3_exit_session::prepare_exit_after_card_attempt(
        store, &live, row, body, context, cache, monotonic,
    )?;
    if step.character != *row
        || step.runtime != planned.runtime
        || step.snapshot.revision != live.revision
        || !same_account(&step.snapshot.account, &live.account)
        || step.snapshot.characters != live.characters
        || step.snapshot.globals != live.globals
        || step.rest_failed.is_some()
        || step.title_failed.is_some()
        || step.reset_tick.is_some()
    {
        return Err(invalid());
    }
    Ok(step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detached_return_location_rejects_incomplete_runtime() {
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            name: "synthetic".into(),
            level: 3,
            job: 9,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: Default::default(),
        };
        // No current role ownership, settlement, card or dungeon proof.
        assert!(!ordinary_story_return_location(
            &row,
            &RoomRuntime::default()
        ));
    }

    #[test]
    fn current_receipt_requires_same_entry_and_no_pending_state() {
        let state = json!({
            "story_clear_entry": 101,
            "dungeon_reward_receipts": {"card:101": true}
        });
        assert!(receipt_is_current(&state, 101));
        assert!(!receipt_is_current(&state, 102));
        assert!(!receipt_is_current(&state, 0));
        for invalid in [
            json!({"story_clear_entry":101}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:101":false}}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:102":true}}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:101":true},
                   "pending_story_cards":{"card:101":{}}}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:101":true},
                   "pending_story_card_mail":[]}),
        ] {
            assert!(!receipt_is_current(&invalid, 101));
        }
    }

    #[test]
    fn archive_reselect_rejects_foreign_or_unfinished_markers() {
        // Synthetic negative parser cases only. No session, entry, card,
        // physical save, reward or gameplay completion is constructed.
        let initial = json!({
            "tutorial_finished": true,
            "accepted_quests": [3145],
            "completed_quests": [],
            "wisdom_map_ready": {"3145": true},
            "story_clear_entry": 101,
            "dungeon_reward_receipts": {"card:101": true}
        });
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            name: "synthetic".into(),
            level: 3,
            job: 9,
            state_json: initial.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        for (field, value) in [
            ("tutorial_finished", json!(false)),
            ("accepted_quests", json!([4873])),
            ("completed_quests", json!([3145])),
            ("wisdom_map_ready", json!({"3145": false})),
            ("wisdom_map_ready", json!({"3146": true})),
            ("story_clear_entry", json!(-1)),
            ("story_clear_entry", json!("101")),
            ("dungeon_reward_receipts", json!({"card:102": true})),
            ("dungeon_reward_receipts", json!({"card:101": false})),
            ("pending_story_cards", json!({"card:101": {}})),
            ("pending_story_card_mail", json!({"card:101": 1})),
        ] {
            let mut altered = row.clone();
            let mut state = initial.clone();
            state[field] = value;
            altered.state_json = state.to_string();
            assert!(validate_reselect_archive(&altered).is_err());
        }
        let foreign_job = CharacterRecord { job: 0, ..row };
        assert!(validate_reselect_archive(&foreign_job).is_err());
    }

    #[test]
    fn later_archive_reselect_rejects_unproven_completed_or_npc_shapes() {
        // Synthetic parser negatives only; no session, earned card, quest or
        // physical save is constructed. Positive paths use the actual source
        // hand-in and meeting, followed by normal native re-selection.
        let handed_in = json!({
            "tutorial_finished": true,
            "accepted_quests": [],
            "completed_quests": [3145],
            "wisdom_map_ready": {},
            "story_clear_entry": 101,
            "dungeon_reward_receipts": {"card:101": true}
        });
        let mut next_ready = handed_in.clone();
        next_ready["accepted_quests"] = json!([4873]);
        next_ready["npc_quest_ready"] = json!({"4873":true});
        let mut row = CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            name: "synthetic".into(),
            level: 3,
            job: 9,
            state_json: String::new(),
            favorite_slot: 0,
            other: Default::default(),
        };
        for baseline in [handed_in, next_ready.clone()] {
            for (field, value) in [
                ("tutorial_finished", json!(false)),
                ("accepted_quests", json!([3146])),
                ("completed_quests", json!([])),
                ("completed_quests", json!([3145, 4873])),
                ("wisdom_map_ready", json!({"3145": true})),
                ("wisdom_map_ready", Value::Null),
                ("npc_quest_ready", json!({"4873": false})),
                ("npc_quest_ready", json!({"4873": true, "4874": true})),
                ("story_clear_entry", json!(-1)),
                ("dungeon_reward_receipts", json!({"card:102": true})),
                ("dungeon_reward_receipts", json!({"card:101": false})),
                ("pending_story_cards", json!({"card:101": {}})),
                ("pending_story_card_mail", json!({"card:101": 1})),
            ] {
                let mut altered = baseline.clone();
                altered[field] = value;
                row.state_json = altered.to_string();
                assert!(validate_reselect_archive(&row).is_err());
            }
        }
        let mut unproven = next_ready;
        unproven.as_object_mut().unwrap().remove("npc_quest_ready");
        row.state_json = unproven.to_string();
        assert!(validate_reselect_archive(&row).is_err());
    }

    #[test]
    fn completed_meeting_archive_rejects_unobserved_shapes() {
        // Negative parser cases only; actual source and native selection
        // provide the positive hand-in evidence.
        let completed = json!({
            "tutorial_finished": true,
            "accepted_quests": [],
            "completed_quests": [3145, 4873],
            "wisdom_map_ready": {},
            "npc_quest_ready": {},
            "story_clear_entry": 101,
            "dungeon_reward_receipts": {"card:101": true}
        });
        let mut row = CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            name: "synthetic".into(),
            level: 3,
            job: 9,
            state_json: String::new(),
            favorite_slot: 0,
            other: Default::default(),
        };
        for (field, value) in [
            ("accepted_quests", json!([3146])),
            ("accepted_quests", json!([3146, 3157])),
            ("accepted_quests", json!([4873])),
            ("completed_quests", json!([4873, 3145])),
            ("completed_quests", json!([3145, 4873, 3146])),
            ("completed_quests", json!([3145, 4873, 4873])),
            ("wisdom_map_ready", json!({"3146": true})),
            ("wisdom_map_ready", Value::Null),
            ("npc_quest_ready", json!({"4873": true})),
            ("npc_quest_ready", Value::Null),
            ("tutorial_finished", json!(false)),
            ("story_clear_entry", json!(0)),
            ("dungeon_reward_receipts", json!({"card:101": false})),
            ("dungeon_reward_receipts", json!({"card:102": true})),
            ("pending_story_cards", json!({"card:101": {}})),
            ("pending_story_card_mail", json!({"card:101": 1})),
        ] {
            let mut altered = completed.clone();
            altered[field] = value;
            row.state_json = altered.to_string();
            assert!(validate_reselect_archive(&row).is_err());
        }
        for field in ["wisdom_map_ready", "npc_quest_ready"] {
            let mut altered = completed.clone();
            altered.as_object_mut().unwrap().remove(field);
            row.state_json = altered.to_string();
            assert!(validate_reselect_archive(&row).is_err());
        }
    }
}
