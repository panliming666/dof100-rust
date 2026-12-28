//! Read-only archive and reservation observations for the original 3147
//! visit. Live callers must independently own its real entry/terminal
//! witness, successful storage revision and actual frozen draw. These
//! functions do not authorize a visit, grant a reward or construct proof.
use crate::ordinary3_settlement::CardDraw;
use dof100_domain::native_ordinary_pickup_receipt::{
    ReceiptVisit, third_visit::observe_closed_third_archive,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn no_pending(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()))
}

fn task_shape(state: &Value, handed_in: bool) -> bool {
    state["accepted_quests"] == (if handed_in { json!([]) } else { json!([3147]) })
        && state["completed_quests"]
            == (if handed_in {
                json!([3145, 4873, 3157, 3054, 3146, 3147])
            } else {
                json!([3145, 4873, 3157, 3054, 3146])
            })
        && state["wisdom_map_ready"]
            == (if handed_in {
                json!({})
            } else {
                json!({"3147":true})
            })
        && state["npc_quest_ready"] == json!({})
}

/// Structural pre-readiness task shape in the actual admitted third visit.
/// A live entry witness must independently validate its complete retained
/// baseline and current confirmed pickup set.
pub(super) fn pre_ready_shape(state: &Value, previous: i64) -> bool {
    previous > 0
        && state["story_clear_entry"].as_i64() == Some(previous)
        && state["accepted_quests"] == json!([3147])
        && state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146])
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
pub(super) fn closed_three_receipts_observed(state: &Value, current: i64) -> bool {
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
    if cards.len() != 3 || cards.last().copied() != Some(current) {
        return false;
    }
    let mut cards = cards.into_iter();
    let (Some(first), Some(second), Some(third)) = (
        cards.next().and_then(ReceiptVisit::from_ticks),
        cards.next().and_then(ReceiptVisit::from_ticks),
        ReceiptVisit::from_ticks(current),
    ) else {
        return false;
    };
    observe_closed_third_archive(
        first,
        second,
        third,
        receipts
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bool())),
    )
    .is_some()
}

/// A future read-only re-selection guard; do not attach this to admission
/// until the real third-visit C42 and ordinary independent C34 are connected.
/// Selection never performs or recovers a pending claim.
pub(super) fn reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    if job != 9 || !(5..70).contains(&level) || state["tutorial_finished"].as_bool() != Some(true) {
        return false;
    }
    let Some(current) = state["story_clear_entry"].as_i64() else {
        return false;
    };
    closed_three_receipts_observed(state, current)
        && (return_archive_observed(state, current)
            || level >= 8
                && task_shape(state, true)
                && no_pending(state, "pending_story_cards")
                && no_pending(state, "pending_story_card_mail"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_closed_archive_preserves_the_old_second_visit_pickup() {
        // Detached shapes only. These neither assert a completed real role
        // nor produce any entry, card, pickup, owner, ready or hand-in proof.
        let ready = json!({
            "tutorial_finished":true, "accepted_quests":[3147],
            "completed_quests":[3145,4873,3157,3054,3146],
            "wisdom_map_ready":{"3147":true}, "npc_quest_ready":{},
            "story_clear_entry":30,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:7":true,"card:30":true}
        });
        assert!(reselect_archive_observed(&ready, 9, 5));
        let mut done = ready.clone();
        done["accepted_quests"] = json!([]);
        done["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147]);
        done["wisdom_map_ready"] = json!({});
        assert!(reselect_archive_observed(&done, 9, 8));
        assert!(!reselect_archive_observed(&done, 9, 7));
        assert!(!return_archive_observed(&done, 30));
        let mut collected = ready.clone();
        collected["dungeon_reward_receipts"]["pickup:30:8"] = json!(true);
        assert!(reselect_archive_observed(&collected, 9, 5));
        for (key, value) in [
            ("pickup:40:8", json!(true)),
            ("pickup:20:07", json!(true)),
            ("pickup:10:7", json!(true)),
            ("card:20", json!(false)),
            ("card:40", json!(true)),
        ] {
            let mut wrong = ready.clone();
            wrong["dungeon_reward_receipts"][key] = value;
            assert!(!reselect_archive_observed(&wrong, 9, 5));
        }
        let mut pending = ready.clone();
        pending["pending_story_cards"] = json!({"card:30":{}});
        assert!(!reselect_archive_observed(&pending, 9, 5));
    }

    #[test]
    fn missing_current_draw_and_task_do_not_observe_a_real_claim() {
        assert!(!before_clear_save(&json!({}), 20, 30));
        assert!(!pending_current_card_observed(&json!({}), 30, None));
        assert!(!after_clear_save(&json!({}), &json!({}), 20, 30, None));
        assert!(!after_card_claim(&json!({}), &json!({}), 30, None));
    }
}
