//! Read-only archive and reservation observations for the original 3148
//! visit. Live callers must independently own its real entry/terminal
//! witness, successful storage revision and actual frozen draw. These
//! functions do not authorize a visit, grant a reward or construct proof.
use crate::ordinary3_settlement::CardDraw;
use dof100_domain::native_ordinary_pickup_receipt::{
    ReceiptVisit, fourth_visit::observe_closed_fourth_archive,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn no_pending(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()))
}

fn task_shape(state: &Value, handed_in: bool) -> bool {
    state["accepted_quests"] == (if handed_in { json!([]) } else { json!([3148]) })
        && state["completed_quests"]
            == (if handed_in {
                json!([3145, 4873, 3157, 3054, 3146, 3147, 3148])
            } else {
                json!([3145, 4873, 3157, 3054, 3146, 3147])
            })
        && state["wisdom_map_ready"]
            == (if handed_in {
                json!({})
            } else {
                json!({"3148":true})
            })
        && state["npc_quest_ready"] == json!({})
}

/// Structural pre-readiness task shape in the actual admitted third visit.
/// A live entry witness must independently validate its complete retained
/// baseline and current confirmed pickup set.
pub(super) fn pre_ready_shape(state: &Value, previous: i64) -> bool {
    previous > 0
        && state["story_clear_entry"].as_i64() == Some(previous)
        && state["accepted_quests"] == json!([3148])
        && state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146, 3147])
        && state["wisdom_map_ready"] == json!({})
        && state["npc_quest_ready"] == json!({})
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
}

fn key(ticks: i64) -> String {
    format!("card:{ticks}")
}

/// Structural observation before the actual third clear save. The caller
/// must also compare the complete current receipt map to the retained live
/// baseline and actual confirmed current pickups; no marker proves a run.
pub(super) fn before_clear_save(state: &Value, previous: i64, current: i64) -> bool {
    previous > 0
        && current > previous
        && task_shape(state, false)
        && state["story_clear_entry"].as_i64() == Some(previous)
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
}

fn exact_pending(state: &Value, current: i64, actual_draw: Option<&CardDraw>) -> bool {
    let Some(draw) = actual_draw else {
        return false;
    };
    draw.free > 0
        && (170..=23000).contains(&draw.gold)
        && state
            .get("pending_story_cards")
            .and_then(Value::as_object)
            .is_some_and(|m| {
                m.len() == 1
                    && m.get(&key(current))
                        .and_then(Value::as_object)
                        .is_some_and(|r| {
                            r.len() == 2
                                && r["item"].as_u64() == Some(u64::from(draw.free))
                                && r["gold"].as_u64() == Some(u64::from(draw.gold))
                        })
            })
}

/// Only the actual current frozen draw may match the durable reservation.
pub(super) fn pending_current_card_observed(
    state: &Value,
    current: i64,
    actual_draw: Option<&CardDraw>,
) -> bool {
    current > 0
        && task_shape(state, false)
        && state["story_clear_entry"].as_i64() == Some(current)
        && exact_pending(state, current, actual_draw)
        && no_pending(state, "pending_story_card_mail")
}

/// The independent real clear save must not add, remove or replace any
/// historical or confirmed current pickup receipt.
pub(super) fn after_clear_save(
    before: &Value,
    after: &Value,
    previous: i64,
    current: i64,
    actual_draw: Option<&CardDraw>,
) -> bool {
    before_clear_save(before, previous, current)
        && pending_current_card_observed(after, current, actual_draw)
        && before.get("dungeon_reward_receipts") == after.get("dungeon_reward_receipts")
}

/// Read-only shape after the actual original current card claim. The live
/// post-save owner/entry witness must separately attest the complete receipts.
pub(super) fn return_archive_observed(state: &Value, current: i64) -> bool {
    current > 0
        && task_shape(state, false)
        && state["story_clear_entry"].as_i64() == Some(current)
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
}

/// The current free claim adds exactly one new current card receipt. The
/// actual live entry/claim witness validates the full baseline before and
/// after; this comparison cannot create an item, receipt or store command.
pub(super) fn after_card_claim(
    before: &Value,
    after: &Value,
    current: i64,
    actual_draw: Option<&CardDraw>,
) -> bool {
    if !pending_current_card_observed(before, current, actual_draw)
        || !return_archive_observed(after, current)
    {
        return false;
    }
    let Some(mut expected) = before
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
        .cloned()
    else {
        return false;
    };
    expected.insert(key(current), Value::Bool(true)).is_none()
        && after
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
            == Some(&expected)
}

/// Historical comparison only. The domain observer checks all three
/// canonical card visits and the two supported visits' pickup records, and
/// returns only a count; no live baseline or ground keys are reconstructed.
pub(super) fn closed_four_receipts_observed(state: &Value, current: i64) -> bool {
    let Some(receipts) = state
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
    else {
        return false;
    };
    let mut cards = BTreeSet::new();
    for name in receipts.keys().filter(|name| name.starts_with("card:")) {
        let Some(ticks) = name
            .strip_prefix("card:")
            .and_then(|s| s.parse::<i64>().ok())
        else {
            return false;
        };
        if ticks <= 0 || key(ticks).as_str() != name.as_str() || !cards.insert(ticks) {
            return false;
        }
    }
    if cards.len() != 4 || cards.last().copied() != Some(current) {
        return false;
    }
    let mut cards = cards.into_iter();
    let (Some(first), Some(second), Some(third), Some(fourth)) = (
        cards.next().and_then(ReceiptVisit::from_ticks),
        cards.next().and_then(ReceiptVisit::from_ticks),
        cards.next().and_then(ReceiptVisit::from_ticks),
        ReceiptVisit::from_ticks(current),
    ) else {
        return false;
    };
    observe_closed_fourth_archive(
        first,
        second,
        third,
        fourth,
        receipts
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bool())),
    )
}

/// A future read-only re-selection guard; do not attach this to admission
/// until the real third-visit C42 and ordinary independent C34 are connected.
/// Selection never performs or recovers a pending claim.
/// The immediate ordinary village meeting after an actually closed fourth
/// visit. Only original task facts and already committed card history are
/// observed: this does not record a meeting, issue rewards, or accept 3149.
pub(super) fn meeting_shape_observed(
    state: &Value,
    job: u8,
    level: u8,
    require_ready: bool,
) -> bool {
    job == 9
        && (8..70).contains(&level)
        && state["tutorial_finished"].as_bool() == Some(true)
        && state["accepted_quests"] == json!([4875])
        && state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148])
        && state["wisdom_map_ready"] == json!({})
        && (state["npc_quest_ready"] == json!({"4875":true})
            || (!require_ready && state["npc_quest_ready"] == json!({})))
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
        && state["story_clear_entry"]
            .as_i64()
            .is_some_and(|current| closed_four_receipts_observed(state, current))
}

/// Live meeting/hand-in callers have the original current selected
/// physical row. If an earlier ordinary exit recorded abandonment, use
/// that exact durable historical observation for the source shape only.
pub(super) fn meeting_current(
    snapshot: Option<&crate::store::NativeAccountSnapshot>,
    row: &crate::store::CharacterRecord,
    require_ready: bool,
) -> Result<bool, crate::store::StoreError> {
    let state = row.state()?;
    if state.get("story3147_abandoned_visits").is_none() {
        return Ok(meeting_shape_observed(
            &state,
            row.job,
            row.level,
            require_ready,
        ));
    }
    let Some(snapshot) = snapshot else {
        return Ok(false);
    };
    let Some(history) = crate::story3147_abandoned::read_current(snapshot, row)? else {
        return Ok(false);
    };
    Ok(meeting_shape_observed(
        history.source_shape(),
        row.job,
        row.level,
        require_ready,
    ))
}

fn meeting_handed_in_observed(state: &Value, level: u8) -> bool {
    // The direct original successor 3149 requires Lv11; the existing
    // ordinary C34 catch-up owns this floor. No level is edited here.
    level >= 11
        && state["accepted_quests"] == json!([])
        && state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875])
        && state["wisdom_map_ready"] == json!({})
        && state["npc_quest_ready"] == json!({})
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
}

pub(super) fn reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    if job != 9 || !(8..70).contains(&level) || state["tutorial_finished"].as_bool() != Some(true) {
        return false;
    }
    let Some(current) = state["story_clear_entry"].as_i64() else {
        return false;
    };
    closed_four_receipts_observed(state, current)
        && (return_archive_observed(state, current)
            || level >= 8
                && task_shape(state, true)
                && no_pending(state, "pending_story_cards")
                && no_pending(state, "pending_story_card_mail")
            || meeting_shape_observed(state, job, level, false)
            || meeting_handed_in_observed(state, level))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detached_fourth_closed_shape_retains_three_original_visits() {
        let ready = json!({
            "tutorial_finished":true,"accepted_quests":[3148],
            "completed_quests":[3145,4873,3157,3054,3146,3147],
            "wisdom_map_ready":{"3148":true},"npc_quest_ready":{},
            "story_clear_entry":40,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,"card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:1":true}
        });
        assert!(reselect_archive_observed(&ready, 9, 8));
        let mut invalid = ready.clone();
        invalid["dungeon_reward_receipts"]["card:30"] = json!(false);
        assert!(!reselect_archive_observed(&invalid, 9, 8));
        let mut done = ready.clone();
        done["accepted_quests"] = json!([]);
        done["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147, 3148]);
        done["wisdom_map_ready"] = json!({});
        assert!(reselect_archive_observed(&done, 9, 8));
        assert!(!return_archive_observed(&done, 40));
    }
    #[test]
    fn detached_original_next_meeting_requires_closed_prior_and_actual_ready_for_hand_in() {
        // Read-only structural observations. No runtime, owner, quest
        // command, new receipt, or eligible character is manufactured.
        let state = json!({
            "tutorial_finished":true,"accepted_quests":[4875],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148],
            "wisdom_map_ready":{},"npc_quest_ready":{},
            "story_clear_entry":40,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,"card:30":true,"card:40":true}
        });
        assert!(meeting_shape_observed(&state, 9, 8, false));
        assert!(!meeting_shape_observed(&state, 9, 8, true));
        assert!(reselect_archive_observed(&state, 9, 8));
        let mut ready = state.clone();
        ready["npc_quest_ready"]["4875"] = json!(true);
        assert!(meeting_shape_observed(&ready, 9, 8, true));
        let mut wrong = ready.clone();
        wrong["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147]);
        assert!(!meeting_shape_observed(&wrong, 9, 8, true));
        wrong = ready.clone();
        wrong["dungeon_reward_receipts"]["card:40"] = json!(false);
        assert!(!meeting_shape_observed(&wrong, 9, 8, true));
        let mut done = ready;
        done["accepted_quests"] = json!([]);
        done["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875]);
        done["npc_quest_ready"] = json!({});
        assert!(reselect_archive_observed(&done, 9, 11));
        assert!(!reselect_archive_observed(&done, 9, 10));
        assert!(!meeting_shape_observed(&done, 9, 11, true));
        done["accepted_quests"] = json!([3149]);
        assert!(!reselect_archive_observed(&done, 9, 11));
    }
}
