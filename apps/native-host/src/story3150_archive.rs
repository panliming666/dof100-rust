//! Read-only 3150 archive shapes from the original terminal and full
//! hand-in observations (#543/#560). No archive creates live authority,
//! receipt, item, reward, or transaction. The current event, draw and
//! successful physical mutation must independently be witnessed by callers.
use crate::ordinary3_settlement::CardDraw;
use serde_json::{Value, json};

fn key(ticks: i64) -> String {
    format!("card:{ticks}")
}

fn task_shape(state: &Value, finished: bool) -> bool {
    state["accepted_quests"] == if finished { json!([]) } else { json!([3150]) }
        && state["completed_quests"]
            == if finished {
                json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149, 3150])
            } else {
                json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149])
            }
        && state["wisdom_map_ready"]
            == if finished {
                json!({})
            } else {
                json!({"3150": true})
            }
        && state["npc_quest_ready"] == json!({})
}

fn no_pending(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|value| value.is_null() || value.as_object().is_some_and(|v| v.is_empty()))
}

/// Check only the exact source history on a private clone, without changing
/// the actual role or reconstructing any live event from historical data.
fn retained_history(
    state: &Value,
    job: u8,
    level: u8,
    previous: i64,
    current: Option<i64>,
    claimed: bool,
) -> bool {
    if previous <= 0
        || state["story_clear_entry"].as_i64() != current.or(Some(previous))
        || !no_pending(state, "pending_story_card_mail")
    {
        return false;
    }
    let mut historical = state.clone();
    historical["story_clear_entry"] = json!(previous);
    historical["accepted_quests"] = json!([3150]);
    historical["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149]);
    historical["wisdom_map_ready"] = json!({});
    let Some(fields) = historical.as_object_mut() else {
        return false;
    };
    fields.remove("pending_story_cards");
    if let Some(current) = current {
        if current <= previous {
            return false;
        }
        let Some(receipts) = fields
            .get_mut("dungeon_reward_receipts")
            .and_then(Value::as_object_mut)
        else {
            return false;
        };
        if claimed {
            if receipts.remove(&key(current)) != Some(Value::Bool(true)) {
                return false;
            }
        } else if receipts.contains_key(&key(current)) {
            return false;
        }
    } else if claimed {
        return false;
    }
    crate::story3149_archive::next_3150_reselect_archive_observed(&historical, job, level)
}

pub(super) fn terminal_ready_observed(
    state: &Value,
    job: u8,
    level: u8,
    previous: i64,
    current: i64,
) -> bool {
    current > previous
        && task_shape(state, false)
        && no_pending(state, "pending_story_cards")
        && retained_history(state, job, level, previous, None, false)
}

fn pending_draw(state: &Value, current: i64, draw: &CardDraw) -> bool {
    draw.free > 0
        && draw.paid > 0
        && draw.gold > 0
        && state["pending_story_cards"]
            == json!({(key(current)):{"item":draw.free,"gold":draw.gold}})
}

pub(super) fn after_clear_save(
    before: &Value,
    after: &Value,
    levels: (u8, u8, u8),
    previous: i64,
    current: i64,
    draw: &CardDraw,
) -> bool {
    let (job, before_level, after_level) = levels;
    terminal_ready_observed(before, job, before_level, previous, current)
        && task_shape(after, false)
        && pending_draw(after, current, draw)
        && retained_history(after, job, after_level, previous, Some(current), false)
        && before.get("dungeon_reward_receipts") == after.get("dungeon_reward_receipts")
}

pub(super) fn after_card_claim(
    before: &Value,
    after: &Value,
    job: u8,
    level: u8,
    previous: i64,
    current: i64,
    draw: &CardDraw,
) -> bool {
    if !task_shape(before, false)
        || !task_shape(after, false)
        || !pending_draw(before, current, draw)
        || !retained_history(before, job, level, previous, Some(current), false)
        || !no_pending(after, "pending_story_cards")
        || !retained_history(after, job, level, previous, Some(current), true)
    {
        return false;
    }
    let Some(mut receipts) = before["dungeon_reward_receipts"].as_object().cloned() else {
        return false;
    };
    receipts.insert(key(current), Value::Bool(true)).is_none()
        && after["dungeon_reward_receipts"] == Value::Object(receipts)
}

/// The actual original durable ready-before-clear recovery (#578) retains
/// only the five old visits. Neither C7 nor C4 creates another card receipt.
pub(super) fn ready_or_finished_without_card(state: &Value, job: u8, level: u8) -> bool {
    let Some(previous) = state["story_clear_entry"].as_i64() else {
        return false;
    };
    (task_shape(state, false) || level >= 15 && task_shape(state, true))
        && no_pending(state, "pending_story_cards")
        && retained_history(state, job, level, previous, None, false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PendingStory3150 {
    pub(super) previous: i64,
    pub(super) current: i64,
    pub(super) item: u32,
    pub(super) gold: u32,
}

/// Original current reserved card survives a role switch. This read-only
/// observation is not a grant: C4's actual own role/physical CAS and exact
/// source card metadata must independently authorize recovery.
pub(super) fn pending_recovery_observed(
    state: &Value,
    job: u8,
    level: u8,
) -> Option<PendingStory3150> {
    if !task_shape(state, false) {
        return None;
    }
    let current = state["story_clear_entry"].as_i64()?;
    let receipts = state["dungeon_reward_receipts"].as_object()?;
    let previous = receipts
        .keys()
        .filter_map(|k| k.strip_prefix("card:").and_then(|s| s.parse::<i64>().ok()))
        .filter(|&ticks| ticks < current)
        .max()?;
    let pending = state["pending_story_cards"].as_object()?;
    let record = pending.get(&key(current))?.as_object()?;
    if pending.len() != 1
        || record.len() != 2
        || !retained_history(state, job, level, previous, Some(current), false)
    {
        return None;
    }
    let item = u32::try_from(record.get("item")?.as_u64()?)
        .ok()
        .filter(|&v| v > 0)?;
    let gold = u32::try_from(record.get("gold")?.as_u64()?)
        .ok()
        .filter(|v| (170..=23000).contains(v))?;
    Some(PendingStory3150 {
        previous,
        current,
        item,
        gold,
    })
}

/// Compare precisely the actual reserved-card consumption; no paid draw or
/// new random value is invented after the source live session disappears.
pub(super) fn after_recovery_card(
    before: &Value,
    after: &Value,
    job: u8,
    level: u8,
    pending: PendingStory3150,
) -> bool {
    if pending_recovery_observed(before, job, level) != Some(pending)
        || !task_shape(after, false)
        || !no_pending(after, "pending_story_cards")
        || !retained_history(
            after,
            job,
            level,
            pending.previous,
            Some(pending.current),
            true,
        )
    {
        return false;
    }
    let Some(mut receipts) = before["dungeon_reward_receipts"].as_object().cloned() else {
        return false;
    };
    receipts
        .insert(key(pending.current), Value::Bool(true))
        .is_none()
        && after["dungeon_reward_receipts"] == Value::Object(receipts)
}

pub(super) fn handin_ready_observed(state: &Value, job: u8, level: u8) -> bool {
    task_shape(state, false)
        && (ready_or_finished_without_card(state, job, level)
            || closed_card_reselect(state, job, level))
}

/// Read-only exact closed sixth archive, before or after hand-in. A role
/// reselect never performs or recovers a pending claim, nor admits a dungeon.
fn closed_card_reselect(state: &Value, job: u8, level: u8) -> bool {
    let Some(current) = state["story_clear_entry"].as_i64() else {
        return false;
    };
    let Some(receipts) = state["dungeon_reward_receipts"].as_object() else {
        return false;
    };
    let Some(previous) = receipts
        .keys()
        .filter_map(|k| k.strip_prefix("card:").and_then(|s| s.parse::<i64>().ok()))
        .filter(|&ticks| ticks < current)
        .max()
    else {
        return false;
    };
    (task_shape(state, false) || level >= 15 && task_shape(state, true))
        && no_pending(state, "pending_story_cards")
        && retained_history(state, job, level, previous, Some(current), true)
}

/// Read-only town/selection admission for the three source-observed 3150
/// archive outcomes. Pending recovery is still a separate actual owner CAS.
pub(super) fn reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    closed_card_reselect(state, job, level)
        || ready_or_finished_without_card(state, job, level)
        || pending_recovery_observed(state, job, level).is_some()
}

/// Source #613/#617: the normal completed 3150 visit already owns its
/// sixth closed card receipt, and the actual next C31 accepted only 3151.
/// Recognize that exact current role for C4 selection or the already
/// committed C31 display only. The clone compares the previous closed shape,
/// not a new receipt, mutation, admission or recovery witness. The other
/// 3150 callers remain unchanged.
pub(super) fn next_3151_reselect_archive_observed(state: &Value, job: u8, level: u8) -> bool {
    if state["accepted_quests"] != json!([3151]) {
        return false;
    }
    let mut historical = state.clone();
    historical["accepted_quests"] = json!([]);
    closed_card_reselect(&historical, job, level)
}

/// A later task changes the active list, but the closed tutorial visits
/// remain historical facts. Never recover a draw or grant entry here.
pub(super) fn continued(state: &Value, job: u8, level: u8) -> bool {
    if job != 9
        || !(15..=86).contains(&level)
        || state["tutorial_finished"] != true
        || state.get("story3147_abandoned_visits").is_some()
        || !no_pending(state, "pending_story_cards")
        || !no_pending(state, "pending_story_card_mail")
        || !matches!(crate::campaign86::configured(), Ok(Some(_)))
    {
        return false;
    }
    let (Ok(done), Ok(active), Some(current)) = (
        crate::quests::ids(state, "completed_quests"),
        crate::quests::accepted_ids(state),
        state["story_clear_entry"].as_i64(),
    ) else {
        return false;
    };
    let mut all = std::collections::BTreeSet::new();
    if state["completed_quests"] != json!(done)
        || state["accepted_quests"] != json!(active)
        || !done.starts_with(&[3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149, 3150])
        || !done.iter().chain(&active).all(|q| all.insert(*q))
        || !["wisdom_map_ready", "npc_quest_ready"].iter().all(|&k| {
            state[k].as_object().is_some_and(|flags| {
                flags
                    .iter()
                    .all(|(q, v)| v == true && active.iter().any(|i| i.to_string() == *q))
            })
        })
    {
        return false;
    }
    use crate::story3149_archive::closed_five_receipts_observed;
    // Later C43 pickups and card claims share this ledger without updating
    // the last tutorial visit. A pickup may precede a card or a retreat.
    // Separate only canonical completed receipts on a local copy.
    let mut history = state.clone();
    let Some(entries) = history["dungeon_reward_receipts"].as_object_mut() else {
        return false;
    };
    let mut later_pickup = false;
    entries.retain(|name, v| {
        let Some((prefix, suffix)) = name.split_once(':') else {
            return true;
        };
        let ticks = match prefix {
            "card" | "paid-card" => suffix,
            "pickup" => {
                let Some((ticks, key)) = suffix.split_once(':') else {
                    return true;
                };
                if !key
                    .parse::<u32>()
                    .is_ok_and(|k| k > 0 && k.to_string() == key)
                {
                    return true;
                }
                ticks
            }
            _ => return true,
        };
        let later = v == true
            && ticks
                .parse::<i64>()
                .is_ok_and(|t| t > current && t.to_string() == ticks);
        later_pickup |= later && prefix == "pickup";
        !later
    });
    if !(done.contains(&3151)
        || active.contains(&3151) && state["wisdom_map_ready"]["3151"] == true)
    {
        // Aborting the first campaign visit after a pickup must not require
        // a completed map. Preserve the exact idle 3151 admission checks.
        return later_pickup && next_3151_reselect_archive_observed(&history, job, level);
    }
    if closed_five_receipts_observed(&history, current) {
        return true;
    }
    let Some(receipts) = history["dungeon_reward_receipts"].as_object_mut() else {
        return false;
    };
    if receipts.remove(&key(current)) != Some(Value::Bool(true)) {
        return false;
    }
    let previous = receipts
        .keys()
        .filter_map(|k| k.strip_prefix("card:")?.parse::<i64>().ok())
        .max();
    previous.is_some_and(|p| p < current && closed_five_receipts_observed(&history, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn campaign_reselect_preserves_later_ground_pickups() {
        let enabled = crate::campaign86::configured().unwrap().is_some();
        let mut state = json!({
            "tutorial_finished":true,"accepted_quests":[3152],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151],
            "wisdom_map_ready":{},"npc_quest_ready":{},"story_clear_entry":60,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,
                "card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:3":true,
                "card:50":true,"pickup:50:1":true,"card:60":true,
                "pickup:70:13":true,"card:70":true,"paid-card:70":true,"pickup:80:1":true}
        });
        for level in [20, 86] {
            state["level"] = json!(level);
            state["exp"] = json!(
                dof100_domain::native_level_progression::experience_for_level(level).unwrap()
            );
            let row = crate::store::CharacterRecord {
                id: 1,
                account_id: "fixture".into(),
                slot: 0,
                favorite_slot: 0,
                name: "fixture".into(),
                level,
                job: 9,
                state_json: state.to_string(),
                other: Default::default(),
            };
            assert_eq!(
                crate::town_entry::validate_ordinary_entry_character(&row).is_ok(),
                enabled
            );
            assert_eq!(row.state().unwrap(), state);
        }
        for (key, value) in [
            ("pickup:80:2", false),
            ("pickup:80:0", true),
            ("pickup:080:2", true),
            ("pickup:80:02", true),
            ("pickup:80:4294967296", true),
            ("pickup:60:1", true),
            ("pickup:20:1", false),
            ("card:20", false),
        ] {
            let mut bad = state.clone();
            bad["dungeon_reward_receipts"][key] = json!(value);
            assert!(!continued(&bad, 9, 86), "{key}");
        }
    }

    #[test]
    fn next_3151_reselect_only_normal_closed_six_receipts() {
        let state = json!({
            "tutorial_finished":true,"accepted_quests":[3151],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150],
            "wisdom_map_ready":{},"npc_quest_ready":{},
            "story_clear_entry":60,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,
                "card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:3":true,
                "card:50":true,"pickup:50:1":true,"card:60":true}
        });
        assert!(next_3151_reselect_archive_observed(&state, 9, 15));
        let mut retreated = state.clone();
        retreated["dungeon_reward_receipts"]["pickup:70:1"] = json!(true);
        assert_eq!(
            continued(&retreated, 9, 15),
            crate::campaign86::configured().unwrap().is_some()
        );
        retreated["dungeon_reward_receipts"]["pickup:70:1"] = json!(false);
        assert!(!continued(&retreated, 9, 15));
        assert!(!reselect_archive_observed(&state, 9, 15));
        assert!(!handin_ready_observed(&state, 9, 15));
        assert!(pending_recovery_observed(&state, 9, 15).is_none());
        let mut row = crate::store::CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 15,
            job: 9,
            state_json: state.to_string(),
            other: Default::default(),
        };
        let before = row.clone();
        crate::town_entry::validate_ordinary_entry_character(&row).unwrap();
        assert!(row == before);
        for (job, level) in [(9, 14), (9, 70), (2, 15)] {
            assert!(!next_3151_reselect_archive_observed(&state, job, level));
        }
        for (field, value) in [
            ("accepted_quests", json!([])),
            ("accepted_quests", json!([3151, 3152])),
            ("accepted_quests", json!([3152])),
            ("wisdom_map_ready", json!({"3151":true})),
            ("npc_quest_ready", json!({"3151":true})),
            (
                "pending_story_cards",
                json!({"card:60":{"item":20008,"gold":2800}}),
            ),
            ("pending_story_card_mail", json!({"card:60":true})),
            ("story_clear_entry", json!(50)),
            ("story3147_abandoned_visits", json!([])),
        ] {
            let mut malformed = state.clone();
            malformed[field] = value;
            assert!(!next_3151_reselect_archive_observed(&malformed, 9, 15));
            if field == "wisdom_map_ready" && crate::campaign86::configured().unwrap().is_some() {
                // The optional route can now actually finish 3151 and return
                // to town before hand-in. It is not an idle 3150 archive.
                assert!(continued(&malformed, 9, 15));
                row.state_json = malformed.to_string();
                crate::town_entry::validate_ordinary_entry_character(&row).unwrap();
                malformed[field] = json!({"3152":true});
            }
            if field != "accepted_quests" {
                row.state_json = malformed.to_string();
                assert!(crate::town_entry::validate_ordinary_entry_character(&row).is_err());
            }
        }
        let mut forfeited = state.clone();
        forfeited["story_clear_entry"] = json!(50);
        forfeited["dungeon_reward_receipts"]
            .as_object_mut()
            .unwrap()
            .remove("card:60");
        assert!(!next_3151_reselect_archive_observed(&forfeited, 9, 15));
        for (receipt, value) in [
            ("card:60", json!(false)),
            ("card:50", json!(false)),
            ("pickup:60:1", json!(true)),
            ("card:70", json!(true)),
        ] {
            let mut malformed = state.clone();
            malformed["dungeon_reward_receipts"][receipt] = value;
            assert!(!next_3151_reselect_archive_observed(&malformed, 9, 15));
        }
    }

    #[test]
    fn current_card_is_distinct_from_five_retained_visits() {
        let ready = json!({
            "tutorial_finished":true,"accepted_quests":[3150],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149],
            "wisdom_map_ready":{"3150":true},"npc_quest_ready":{},
            "story_clear_entry":50,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,"card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:3":true,"card:50":true,"pickup:50:1":true}
        });
        assert!(terminal_ready_observed(&ready, 9, 14, 50, 60));
        assert!(reselect_archive_observed(&ready, 9, 14));
        assert!(handin_ready_observed(&ready, 9, 14));
        let draw = CardDraw {
            free: 20008,
            paid: 22006,
            gold: 170,
        };
        let mut pending = ready.clone();
        pending["pending_story_cards"] = json!({"card:60":{"item":draw.free,"gold":draw.gold}});
        pending["story_clear_entry"] = json!(60);
        assert!(after_clear_save(
            &ready,
            &pending,
            (9, 14, 14),
            50,
            60,
            &draw
        ));
        assert!(reselect_archive_observed(&pending, 9, 14));
        assert!(!handin_ready_observed(&pending, 9, 14));
        let mut claimed = pending.clone();
        claimed
            .as_object_mut()
            .unwrap()
            .remove("pending_story_cards");
        claimed["dungeon_reward_receipts"]["card:60"] = json!(true);
        assert!(after_card_claim(&pending, &claimed, 9, 14, 50, 60, &draw));
        assert!(after_recovery_card(
            &pending,
            &claimed,
            9,
            14,
            pending_recovery_observed(&pending, 9, 14).unwrap()
        ));
        assert!(reselect_archive_observed(&claimed, 9, 14));
        let mut done = claimed.clone();
        done["accepted_quests"] = json!([]);
        done["completed_quests"]
            .as_array_mut()
            .unwrap()
            .push(json!(3150));
        done["wisdom_map_ready"] = json!({});
        assert!(reselect_archive_observed(&done, 9, 15));
        assert!(!reselect_archive_observed(&done, 9, 14));
        let mut forfeited = done.clone();
        forfeited["story_clear_entry"] = json!(50);
        forfeited["dungeon_reward_receipts"] = ready["dungeon_reward_receipts"].clone();
        assert!(reselect_archive_observed(&forfeited, 9, 15));
        for mut invalid in [claimed.clone(), claimed.clone(), claimed]
            .into_iter()
            .enumerate()
            .map(|(i, mut s)| {
                match i {
                    0 => s["dungeon_reward_receipts"]["card:60"] = json!(false),
                    1 => s["dungeon_reward_receipts"]["pickup:60:1"] = json!(true),
                    _ => s["dungeon_reward_receipts"]["card:50"] = json!(false),
                };
                s
            })
        {
            assert!(!reselect_archive_observed(&invalid, 9, 14));
            invalid["wisdom_map_ready"] = json!({});
            assert!(!reselect_archive_observed(&invalid, 9, 14));
        }
        assert!(!reselect_archive_observed(&done, 8, 15));
    }
}
