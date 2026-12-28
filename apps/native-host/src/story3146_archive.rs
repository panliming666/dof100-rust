//! Read-only archive-shape guards for the natural ordinary 3146 chain.
//! The live host must independently establish the current entry, verified
//! clear, source card draw, owner, physical revision and successful save.
//! These guards never create a draw, reserve/claim a card, save a row,
//! settle a dungeon or complete/authorize a quest.

use crate::ordinary3_settlement::CardDraw;
use dof100_domain::native_ordinary_pickup_receipt::{
    CardReceiptPhase, GroundReceiptKey, ReceiptVisit, live_receipts_match, observe_closed_archive,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn no_pending(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|value| value.is_null() || value.as_object().is_some_and(|map| map.is_empty()))
}

fn task_lists(state: &Value, parent_completed: bool) -> bool {
    state.get("accepted_quests")
        == Some(&if parent_completed {
            json!([])
        } else {
            json!([3146])
        })
        && state.get("completed_quests")
            == Some(&if parent_completed {
                json!([3145, 4873, 3157, 3054, 3146])
            } else {
                json!([3145, 4873, 3157, 3054])
            })
        && state.get("wisdom_map_ready") == Some(&json!({}))
        && state.get("npc_quest_ready") == Some(&json!({}))
}

fn key(ticks: i64) -> String {
    format!("card:{ticks}")
}

#[cfg(test)]
fn exact_receipts(state: &Value, prior: i64, current: Option<i64>) -> bool {
    let Some(receipts) = state
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
    else {
        return false;
    };
    if receipts.get(&key(prior)).and_then(Value::as_bool) != Some(true) {
        return false;
    }
    match current {
        None => receipts.len() == 1,
        Some(ticks) => {
            receipts.len() == 2 && receipts.get(&key(ticks)).and_then(Value::as_bool) == Some(true)
        }
    }
}

/// A live predicate consumes only the connection-local confirmed set from
/// real successful current-entry pickup commits. No raw receipt can create
/// a live key or an owner credential.
pub(super) fn live_receipts(
    state: &Value,
    prior: i64,
    current: i64,
    phase: CardReceiptPhase,
    confirmed: &BTreeSet<GroundReceiptKey>,
) -> bool {
    let (Some(prior), Some(current), Some(receipts)) = (
        ReceiptVisit::from_ticks(prior),
        ReceiptVisit::from_ticks(current),
        state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object),
    ) else {
        return false;
    };
    live_receipts_match(
        prior,
        current,
        phase,
        receipts
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bool())),
        confirmed,
    )
}

fn closed_receipts_observed(state: &Value, prior: i64, current: i64) -> bool {
    let (Some(prior), Some(current), Some(receipts)) = (
        ReceiptVisit::from_ticks(prior),
        ReceiptVisit::from_ticks(current),
        state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object),
    ) else {
        return false;
    };
    observe_closed_archive(
        prior,
        current,
        receipts
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_bool())),
    )
    .is_some()
}

fn exact_reservation(state: &Value, current: i64, item: u32, gold: u32) -> bool {
    // The caller must use the original round's independently validated
    // ordinary CardDraw. This checks that the stored reservation observes
    // that same actual draw; it does not issue or validate a new prize.
    (170..=23000).contains(&gold)
        && item > 0
        && state
            .get("pending_story_cards")
            .and_then(Value::as_object)
            .is_some_and(|pending| {
                pending.len() == 1
                    && pending
                        .get(&key(current))
                        .and_then(Value::as_object)
                        .is_some_and(|entry| {
                            entry.len() == 2
                                && entry.get("item").and_then(Value::as_u64)
                                    == Some(u64::from(item))
                                && entry.get("gold").and_then(Value::as_u64)
                                    == Some(u64::from(gold))
                        })
            })
}

fn exact_observed_reservation(state: &Value, current: i64, actual_draw: Option<&CardDraw>) -> bool {
    actual_draw.is_some_and(|draw| exact_reservation(state, current, draw.free, draw.gold))
}

/// Pre-C46 archive observation. Requires the actual prior consumed 3145
/// receipt and a distinct current 3146 entry. Does not establish a clear.
pub(super) fn before_clear_save(
    state: &Value,
    prior: i64,
    current: i64,
    confirmed: &BTreeSet<GroundReceiptKey>,
) -> bool {
    prior > 0
        && current > prior
        && task_lists(state, false)
        && state.get("story_clear_entry").and_then(Value::as_i64) == Some(prior)
        && live_receipts(
            state,
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            confirmed,
        )
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
}

/// Original CommitStoryClear records only the new current marker and its
/// pending reservation, not another completed parent or another prior card.
/// Used only to observe an already successful independent physical save.
pub(super) fn after_clear_save(
    before: &Value,
    after: &Value,
    prior: i64,
    current: i64,
    actual_draw: Option<&CardDraw>,
    confirmed: &BTreeSet<GroundReceiptKey>,
) -> bool {
    before_clear_save(before, prior, current, confirmed)
        && pending_current_card_observed(after, prior, current, actual_draw, confirmed)
        && before.get("dungeon_reward_receipts") == after.get("dungeon_reward_receipts")
}

/// The already-saved current ordinary reservation shape. A later exit can
/// only use this after its separate live post-C46 authority and the
/// original ordinary round validator have both succeeded. In particular
/// an old receipt, a marker or an unrelated pending entry is not an
/// authorization to claim a card. This is only a read-only observation.
pub(super) fn pending_current_card_observed(
    state: &Value,
    prior: i64,
    current: i64,
    actual_draw: Option<&CardDraw>,
    confirmed: &BTreeSet<GroundReceiptKey>,
) -> bool {
    prior > 0
        && current > prior
        && task_lists(state, false)
        && state.get("story_clear_entry").and_then(Value::as_i64) == Some(current)
        && live_receipts(
            state,
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            confirmed,
        )
        && exact_observed_reservation(state, current, actual_draw)
        && no_pending(state, "pending_story_card_mail")
}

/// The ordinary no-mail return/re-selection shape after the actual current
/// card has been claimed. It proves neither entry nor claim authority.
pub(super) fn return_archive_observed(
    state: &Value,
    prior: i64,
    current: i64,
    confirmed: &BTreeSet<GroundReceiptKey>,
) -> bool {
    consumed_archive_shape(state, prior, current, false)
        && live_receipts(
            state,
            prior,
            current,
            CardReceiptPhase::AfterCurrentClaim,
            confirmed,
        )
}

fn consumed_archive_shape(state: &Value, prior: i64, current: i64, parent_completed: bool) -> bool {
    task_lists(state, parent_completed) && closed_marker_shape(state, prior, current)
}

fn closed_marker_shape(state: &Value, prior: i64, current: i64) -> bool {
    prior > 0
        && current > prior
        && state.get("story_clear_entry").and_then(Value::as_i64) == Some(current)
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
}

/// Original C31 for 3147 persists only its ordinary accepted-list entry.
/// This observes the selected physical role after that actual save; it
/// creates no next quest, eligibility, route, readiness, or reward.
fn next_accepted_archive_shape(state: &Value, prior: i64, current: i64) -> bool {
    state.get("accepted_quests") == Some(&json!([3147]))
        && state.get("completed_quests") == Some(&json!([3145, 4873, 3157, 3054, 3146]))
        && state.get("wisdom_map_ready") == Some(&json!({}))
        && state.get("npc_quest_ready") == Some(&json!({}))
        && closed_marker_shape(state, prior, current)
}

/// Read-only re-selection shape for the already consumed second ordinary
/// visit. The actual caller must independently be the selected account
/// owner reading its current physical role; this observation is not an
/// owner credential or card-claim authorization.
pub(super) fn reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    if job != 9
        || !(3..70).contains(&level)
        || state.get("tutorial_finished").and_then(Value::as_bool) != Some(true)
    {
        return false;
    }
    let Some(current) = state.get("story_clear_entry").and_then(Value::as_i64) else {
        return false;
    };
    let Some(receipts) = state
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
    else {
        return false;
    };
    if current <= 0 || receipts.len() < 2 {
        return false;
    }
    let current_key = key(current);
    let Some(prior) = receipts
        .keys()
        .find(|entry| entry.starts_with("card:") && entry.as_str() != current_key.as_str())
        .and_then(|entry| {
            let ticks = entry.strip_prefix("card:")?.parse::<i64>().ok()?;
            (ticks > 0 && ticks < current && key(ticks).as_str() == entry.as_str()).then_some(ticks)
        })
    else {
        return false;
    };
    // Original C34 appends the completed parent and removes its active
    // entry; the next campaign quest is offered, not automatically accepted.
    // A subsequent legitimate C31 may persist just that next active entry,
    // before any entry or target readiness. Re-selection only reads these
    // already-persisted states. The live C42 witness still requires 3146.
    closed_receipts_observed(state, prior, current)
        && (consumed_archive_shape(state, prior, current, false)
            || level >= 5
                && (consumed_archive_shape(state, prior, current, true)
                    || next_accepted_archive_shape(state, prior, current)))
}

/// Observe the already successful ordinary current-entry card claim. A
/// previous receipt must never be mistaken for the current visit, and no
/// pending/bag-full/mail path is admitted by this narrow observation.
pub(super) fn after_card_claim(
    before: &Value,
    after: &Value,
    prior: i64,
    current: i64,
    actual_draw: Option<&CardDraw>,
    confirmed: &BTreeSet<GroundReceiptKey>,
) -> bool {
    prior > 0
        && current > prior
        && task_lists(before, false)
        && before.get("story_clear_entry").and_then(Value::as_i64) == Some(current)
        && live_receipts(
            before,
            prior,
            current,
            CardReceiptPhase::BeforeCurrentClaim,
            confirmed,
        )
        && exact_observed_reservation(before, current, actual_draw)
        && no_pending(before, "pending_story_card_mail")
        && return_archive_observed(after, prior, current, confirmed)
}

/// The normal subsequent C34 is independent of settlement/claim. It may
/// not change the already consumed receipts. This is not a C34 predicate or
/// an authorization to award any item/experience, advance level or offer 3147.
#[cfg(test)]
fn after_parent_hand_in(before: &Value, after: &Value, prior: i64, current: i64) -> bool {
    prior > 0
        && current > prior
        && task_lists(before, false)
        && task_lists(after, true)
        && before.get("story_clear_entry").and_then(Value::as_i64) == Some(current)
        && after.get("story_clear_entry").and_then(Value::as_i64) == Some(current)
        && exact_receipts(before, prior, Some(current))
        && exact_receipts(after, prior, Some(current))
        && before.get("dungeon_reward_receipts") == after.get("dungeon_reward_receipts")
        && no_pending(before, "pending_story_cards")
        && no_pending(before, "pending_story_card_mail")
        && no_pending(after, "pending_story_cards")
        && no_pending(after, "pending_story_card_mail")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detached_raw_receipt_and_reservation_shapes_only() {
        // Test the raw subpredicates on detached maps and scalar field
        // values. These are neither a role's achieved task list nor a draw.
        let previous = json!({"dungeon_reward_receipts":{"card:10":true}});
        let both = json!({"dungeon_reward_receipts":{"card:10":true,"card:20":true}});
        assert!(exact_receipts(&previous, 10, None));
        assert!(exact_receipts(&both, 10, Some(20)));
        assert!(!exact_receipts(&previous, 10, Some(20)));
        assert!(!exact_receipts(&both, 10, None));
        let pending = json!({"pending_story_cards":{"card:20":{"item":7,"gold":170}}});
        assert!(exact_reservation(&pending, 20, 7, 170));
        assert!(!exact_observed_reservation(&pending, 20, None));
        assert!(!exact_reservation(&pending, 10, 7, 170));
        assert!(!exact_reservation(&pending, 20, 8, 170));
        assert!(!exact_reservation(&pending, 20, 7, 171));
        let extra = json!({"pending_story_cards":{"card:20":{"item":7,"gold":170,"count":2}}});
        assert!(!exact_reservation(&extra, 20, 7, 170));
        let two = json!({"pending_story_cards":{"card:10":{"item":7,"gold":170},"card:20":{"item":7,"gold":170}}});
        assert!(!exact_reservation(&two, 20, 7, 170));
        let missing = json!({});
        assert!(no_pending(&missing, "pending_story_cards"));
        assert!(!no_pending(&pending, "pending_story_cards"));
    }

    #[test]
    fn detached_reselection_shape_requires_only_the_original_two_consumed_entries() {
        // Structural source-state observations, not any real admitted role,
        // entry proof, completed task, card claim or authorization.
        let observed = json!({
            "tutorial_finished": true,
            "accepted_quests": [3146],
            "completed_quests": [3145, 4873, 3157, 3054],
            "wisdom_map_ready": {},
            "npc_quest_ready": {},
            "story_clear_entry": 20,
            "dungeon_reward_receipts": {"card:10":true,"card:20":true}
        });
        assert!(reselect_archive_observed(&observed, 9, 3));
        let mut collected = observed.clone();
        collected["dungeon_reward_receipts"]["pickup:20:7"] = json!(true);
        assert!(reselect_archive_observed(&collected, 9, 3));
        assert!(!return_archive_observed(
            &collected,
            10,
            20,
            &BTreeSet::new()
        ));
        for key in ["pickup:10:7", "pickup:20:07", "pickup:21:7"] {
            let mut wrong = collected.clone();
            wrong["dungeon_reward_receipts"][key] = json!(true);
            assert!(!reselect_archive_observed(&wrong, 9, 3));
        }
        assert!(!reselect_archive_observed(&observed, 0, 3));
        assert!(!reselect_archive_observed(&observed, 9, 2));
        assert!(!reselect_archive_observed(&observed, 9, 70));
        for (field, value) in [
            ("tutorial_finished", json!(false)),
            ("accepted_quests", json!([])),
            ("completed_quests", json!([3145, 4873, 3157])),
            ("completed_quests", json!([3145, 4873, 3054, 3157])),
            ("completed_quests", json!([3145, 4873, 3157, 3054, 3146])),
            ("wisdom_map_ready", json!({"3146":true})),
            ("npc_quest_ready", json!({"4873":true})),
            ("story_clear_entry", json!(10)),
            ("dungeon_reward_receipts", json!({"card:20":true})),
            (
                "dungeon_reward_receipts",
                json!({"card:010":true,"card:20":true}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:30":true,"card:20":true}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":false}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":true,"other":true}),
            ),
            ("pending_story_cards", json!({"card:20":{}})),
            ("pending_story_card_mail", json!({"card:20":{}})),
        ] {
            let mut wrong = observed.clone();
            wrong[field] = value;
            assert!(!reselect_archive_observed(&wrong, 9, 3));
        }
    }

    #[test]
    fn detached_completed_parent_archive_does_not_admit_another_active_quest() {
        // Detached structural source observation, not an admitted role,
        // quest hand-in, card award or a way to construct completion proof.
        let observed = json!({
            "tutorial_finished": true,
            "accepted_quests": [],
            "completed_quests": [3145, 4873, 3157, 3054, 3146],
            "wisdom_map_ready": {},
            "npc_quest_ready": {},
            "story_clear_entry": 20,
            "dungeon_reward_receipts": {"card:10":true,"card:20":true}
        });
        assert!(reselect_archive_observed(&observed, 9, 5));
        assert!(!return_archive_observed(
            &observed,
            10,
            20,
            &BTreeSet::new()
        ));
        assert!(!reselect_archive_observed(&observed, 9, 4));
        for (field, value) in [
            ("accepted_quests", json!([3146, 3147])),
            ("accepted_quests", json!([3146])),
            ("completed_quests", json!([3145, 4873, 3157, 3054])),
            (
                "completed_quests",
                json!([3145, 4873, 3157, 3054, 3146, 3147]),
            ),
            ("completed_quests", json!([3145, 4873, 3054, 3157, 3146])),
            ("wisdom_map_ready", json!({"3146": true})),
            ("npc_quest_ready", json!({"3147": true})),
            ("story_clear_entry", json!(10)),
            ("dungeon_reward_receipts", json!({"card:20":true})),
            (
                "dungeon_reward_receipts",
                json!({"card:010":true,"card:20":true}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":false}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":true,"card:30":true}),
            ),
            ("pending_story_cards", json!({"card:20":{}})),
            ("pending_story_card_mail", json!({"card:20":{}})),
        ] {
            let mut wrong = observed.clone();
            wrong[field] = value;
            assert!(!reselect_archive_observed(&wrong, 9, 5));
        }
    }

    #[test]
    fn detached_next_accepted_archive_requires_completed_parent_and_no_new_run() {
        // The two consumed visits and their receipts remain unchanged by
        // normal C31. Detached raw shape only, not an admitted role or proof
        // that a particular quest, entry, pickup, or card occurred.
        let observed = json!({
            "tutorial_finished": true,
            "accepted_quests": [3147],
            "completed_quests": [3145, 4873, 3157, 3054, 3146],
            "wisdom_map_ready": {},
            "npc_quest_ready": {},
            "story_clear_entry": 20,
            "dungeon_reward_receipts": {"card:10":true,"card:20":true,"pickup:20:7":true}
        });
        assert!(reselect_archive_observed(&observed, 9, 5));
        assert!(!return_archive_observed(
            &observed,
            10,
            20,
            &BTreeSet::new()
        ));
        assert!(!reselect_archive_observed(&observed, 9, 4));
        assert!(!reselect_archive_observed(&observed, 0, 5));
        for (key, value) in [
            ("tutorial_finished", json!(false)),
            ("accepted_quests", json!([3147, 3148])),
            ("completed_quests", json!([3145, 4873, 3157, 3054])),
            (
                "completed_quests",
                json!([3145, 4873, 3157, 3054, 3146, 3147]),
            ),
            ("wisdom_map_ready", json!({"3147":true})),
            ("npc_quest_ready", json!({"3147":true})),
            ("story_clear_entry", json!(30)),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":true,"card:30":true}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":true,"pickup:30:7":true}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":true,"pickup:20:07":true}),
            ),
            (
                "dungeon_reward_receipts",
                json!({"card:10":true,"card:20":false,"pickup:20:7":true}),
            ),
            ("pending_story_cards", json!({"card:30":{}})),
            ("pending_story_card_mail", json!({"card:30":{}})),
        ] {
            let mut wrong = observed.clone();
            wrong[key] = value;
            assert!(!reselect_archive_observed(&wrong, 9, 5));
        }
    }

    #[test]
    fn detached_current_pickup_receipt_needs_the_independent_confirmed_set() {
        // Pure structural evidence only. Neither these keys nor this map
        // constitute a live runtime, a pickup, a card claim or a saved role.
        let confirmed = BTreeSet::from([GroundReceiptKey::from_key(7).unwrap()]);
        let before = json!({
            "dungeon_reward_receipts": {"card:10":true,"pickup:20:7":true}
        });
        assert!(live_receipts(
            &before,
            10,
            20,
            CardReceiptPhase::BeforeCurrentClaim,
            &confirmed
        ));
        assert!(!live_receipts(
            &before,
            10,
            20,
            CardReceiptPhase::BeforeCurrentClaim,
            &BTreeSet::new()
        ));
        let mut after = before.clone();
        after["dungeon_reward_receipts"]["card:20"] = json!(true);
        assert!(live_receipts(
            &after,
            10,
            20,
            CardReceiptPhase::AfterCurrentClaim,
            &confirmed
        ));
        assert!(!live_receipts(
            &after,
            10,
            20,
            CardReceiptPhase::BeforeCurrentClaim,
            &confirmed
        ));
        assert!(closed_receipts_observed(&after, 10, 20));
        for (name, value) in [
            ("pickup:10:7", json!(true)),
            ("pickup:20:8", json!(true)),
            ("pickup:20:07", json!(true)),
            ("pickup:20:7", json!(false)),
        ] {
            let mut wrong = after.clone();
            wrong["dungeon_reward_receipts"][name] = value;
            assert!(!live_receipts(
                &wrong,
                10,
                20,
                CardReceiptPhase::AfterCurrentClaim,
                &confirmed
            ));
        }
    }

    #[test]
    fn incomplete_observation_and_wrong_receipt_are_not_a_clear() {
        // Detached archive field values only; no character, admitted entry,
        // combat proof, card draw, completed task or saved row is constructed.
        assert!(!before_clear_save(&json!({}), 10, 20, &BTreeSet::new()));
        assert!(!before_clear_save(
            &json!({"story_clear_entry":10}),
            10,
            10,
            &BTreeSet::new()
        ));
        assert!(!exact_receipts(
            &json!({"dungeon_reward_receipts":{}}),
            10,
            None
        ));
        assert!(!exact_receipts(
            &json!({"dungeon_reward_receipts":{"card:20":true}}),
            10,
            Some(20)
        ));
        assert!(!exact_receipts(
            &json!({"dungeon_reward_receipts":{"card:10":true,"card:20":false}}),
            10,
            Some(20)
        ));
        assert!(!exact_receipts(
            &json!({"dungeon_reward_receipts":{"card:10":true,"card:20":true,"other":true}}),
            10,
            Some(20)
        ));
        assert!(!return_archive_observed(
            &json!({}),
            10,
            20,
            &BTreeSet::new()
        ));
        assert!(!after_parent_hand_in(&json!({}), &json!({}), 10, 20));
        // Missing independently observed draw cannot make a valid stage.
        assert!(!pending_current_card_observed(
            &json!({}),
            10,
            20,
            None,
            &BTreeSet::new()
        ));
        assert!(!after_clear_save(
            &json!({}),
            &json!({}),
            10,
            20,
            None,
            &BTreeSet::new()
        ));
        assert!(!after_card_claim(
            &json!({}),
            &json!({}),
            10,
            20,
            None,
            &BTreeSet::new()
        ));
    }
}
