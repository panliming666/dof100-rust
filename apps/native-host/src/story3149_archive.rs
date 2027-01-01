//! Read-only archive and reservation observations for the original 3149
//! visit. Live callers must independently own its real entry/terminal
//! witness, successful storage revision and actual frozen draw. These
//! functions do not authorize a visit, grant a reward or construct proof.
use crate::ordinary3_settlement::CardDraw;
use dof100_domain::native_ordinary_pickup_receipt::{
    ReceiptVisit, fifth_visit::observe_closed_fifth_archive,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn no_pending(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()))
}

fn task_shape(state: &Value, handed_in: bool) -> bool {
    state["accepted_quests"] == (if handed_in { json!([]) } else { json!([3149]) })
        && state["completed_quests"]
            == (if handed_in {
                json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149])
            } else {
                json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875])
            })
        && state["wisdom_map_ready"]
            == (if handed_in {
                json!({})
            } else {
                json!({"3149":true})
            })
        && state["npc_quest_ready"] == json!({})
}

/// Structural pre-readiness task shape in the actual admitted third visit.
/// A live entry witness must independently validate its complete retained
/// baseline and current confirmed pickup set.
pub(super) fn pre_ready_shape(state: &Value, previous: i64) -> bool {
    previous > 0
        && state["story_clear_entry"].as_i64() == Some(previous)
        && state["accepted_quests"] == json!([3149])
        && state["completed_quests"] == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875])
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
pub(super) fn closed_five_receipts_observed(state: &Value, current: i64) -> bool {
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
    if cards.len() != 5 || cards.last().copied() != Some(current) {
        return false;
    }
    let Some(visits) = cards
        .into_iter()
        .map(ReceiptVisit::from_ticks)
        .collect::<Option<Vec<_>>>()
        .and_then(|v| v.try_into().ok())
    else {
        return false;
    };
    observe_closed_fifth_archive(
        visits,
        receipts
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bool())),
    )
}

/// A future read-only re-selection guard; do not attach this to admission
/// until the real third-visit C42 and ordinary independent C34 are connected.
/// Selection never performs or recovers a pending claim.
pub(super) fn reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    if job != 9 || !(11..70).contains(&level) || state["tutorial_finished"].as_bool() != Some(true)
    {
        return false;
    }
    let Some(current) = state["story_clear_entry"].as_i64() else {
        return false;
    };
    closed_five_receipts_observed(state, current)
        && (return_archive_observed(state, current)
            || level >= 13
                && task_shape(state, true)
                && no_pending(state, "pending_story_cards")
                && no_pending(state, "pending_story_card_mail"))
}

/// Exact ordinary 3150 acceptance after the closed fifth story visit,
/// observed in the actual original C31/C4 continuation. This is only the
/// read-only current-owner town/reselection projection, never a live entry
/// or reward authority. Keep the previous archive guard unchanged so no
/// use of this shape is inherited by the abandoned-visit history path.
pub(super) fn next_3150_reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    if job != 9
        || !(13..70).contains(&level)
        || state["tutorial_finished"].as_bool() != Some(true)
        || state.get("story3147_abandoned_visits").is_some()
    {
        return false;
    }
    let Some(current) = state["story_clear_entry"].as_i64() else {
        return false;
    };
    state["accepted_quests"] == json!([3150])
        && state["completed_quests"]
            == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149])
        && state["wisdom_map_ready"] == json!({})
        && state["npc_quest_ready"] == json!({})
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
        && closed_five_receipts_observed(state, current)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detached_fifth_closed_shape_preserves_all_four_older_visits() {
        let ready = json!({
            "tutorial_finished":true,"accepted_quests":[3149],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875],
            "wisdom_map_ready":{"3149":true},"npc_quest_ready":{},
            "story_clear_entry":50,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,"card:30":true,
                "pickup:30:2":true,"card:40":true,"pickup:40:3":true,"card:50":true,"pickup:50:1":true}
        });
        assert!(reselect_archive_observed(&ready, 9, 11));
        let mut wrong = ready.clone();
        wrong["dungeon_reward_receipts"]["card:40"] = json!(false);
        assert!(!reselect_archive_observed(&wrong, 9, 11));
        let mut done = ready.clone();
        done["accepted_quests"] = json!([]);
        done["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149]);
        done["wisdom_map_ready"] = json!({});
        assert!(reselect_archive_observed(&done, 9, 13));
        assert!(!reselect_archive_observed(&done, 9, 12));
        assert!(!return_archive_observed(&done, 50));
    }
    #[test]
    fn next_3150_reselect_only_exact_closed_archive() {
        let state = json!({
            "tutorial_finished":true,"accepted_quests":[3150],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149],
            "wisdom_map_ready":{},"npc_quest_ready":{},
            "story_clear_entry":50,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,"card:30":true,
                "pickup:30:2":true,"card:40":true,"pickup:40:3":true,"card:50":true,"pickup:50:1":true}
        });
        // Historical comparison only: this synthetic shape is never used
        // to create a live visit, transaction, reward or current receipt.
        assert!(next_3150_reselect_archive_observed(&state, 9, 13));
        assert!(!reselect_archive_observed(&state, 9, 13));
        assert!(!return_archive_observed(&state, 50));
        assert!(!pre_ready_shape(&state, 50));
        let mut row = crate::store::CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 13,
            job: 9,
            state_json: state.to_string(),
            other: Default::default(),
        };
        let before = row.clone();
        crate::town_entry::validate_ordinary_entry_character(&row).unwrap();
        assert!(row == before);
        for (job, level) in [(9, 12), (9, 70), (2, 13)] {
            assert!(!next_3150_reselect_archive_observed(&state, job, level));
            row.job = job;
            row.level = level;
            assert!(crate::town_entry::validate_ordinary_entry_character(&row).is_err());
        }
        row = before;
        for (field, replacement) in [
            ("tutorial_finished", json!(false)),
            ("accepted_quests", json!([3150, 3149])),
            ("accepted_quests", json!([3151])),
            (
                "completed_quests",
                json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875]),
            ),
            (
                "completed_quests",
                json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149, 3150]),
            ),
            ("wisdom_map_ready", json!({"3150":true})),
            ("npc_quest_ready", json!({"3150":true})),
            (
                "pending_story_cards",
                json!({"card:50":{"item":1,"gold":1}}),
            ),
            ("pending_story_card_mail", json!({"card:50":true})),
            ("story3147_abandoned_visits", json!([])),
            ("story_clear_entry", json!(40)),
            ("story_clear_entry", json!(0)),
        ] {
            let mut invalid = state.clone();
            invalid[field] = replacement;
            assert!(!next_3150_reselect_archive_observed(&invalid, 9, 13));
            row.state_json = invalid.to_string();
            // The later 3150 ready-before-card visit is a distinct supported
            // archive. It must never match the earlier acceptance witness.
            if field == "wisdom_map_ready" {
                assert!(crate::story3150_archive::ready_or_finished_without_card(
                    &invalid, 9, 13
                ));
                crate::town_entry::validate_ordinary_entry_character(&row).unwrap();
                let mut wrong = invalid;
                wrong[field] = json!({"3151":true});
                row.state_json = wrong.to_string();
            }
            assert!(
                crate::town_entry::validate_ordinary_entry_character(&row).is_err(),
                "{field}"
            );
        }
        for (name, mutation) in [
            ("card:50", None),
            ("card:20", Some(json!(false))),
            ("card:050", Some(json!(true))),
            ("pickup:60:1", Some(json!(true))),
            ("card:60", Some(json!(true))),
            ("pickup:10:1", Some(json!(true))),
        ] {
            let mut invalid = state.clone();
            let receipts = invalid["dungeon_reward_receipts"].as_object_mut().unwrap();
            if let Some(value) = mutation {
                receipts.insert(name.into(), value);
            } else {
                receipts.remove(name);
            }
            assert!(!next_3150_reselect_archive_observed(&invalid, 9, 13));
            row.state_json = invalid.to_string();
            assert!(crate::town_entry::validate_ordinary_entry_character(&row).is_err());
        }
    }
}
