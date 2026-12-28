//! Internal durable observations of actual abandoned ordinary story visits.
//! Never builds a live entry or pickup token. The only writer is the
//! VerifiedStory3147Entry exit candidate after the original exit stages.

use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError};
use dof100_domain::native_ordinary_pickup_receipt::{
    GroundReceiptKey, ReceiptVisit,
    fifth_visit::{
        ClosedFourVisitBaseline, observe_after_abandoned as observe_fifth_after_abandoned,
    },
    fourth_visit::{ClosedThreeVisitBaseline, observe_after_abandoned},
    third_visit::{
        AbandonedVisitObservation, ClosedTwoVisitBaseline, observe_abandoned_visit,
        observe_after_abandoned_visit, observe_baseline,
    },
};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

const FIELD: &str = "story3147_abandoned_visits";

pub(super) struct HistoricalAbandonedVisits {
    latest: AbandonedVisitObservation,
    source_shape: Value,
}

impl HistoricalAbandonedVisits {
    pub(super) fn source_shape(&self) -> &Value {
        &self.source_shape
    }

    pub(super) fn next_baseline(
        &self,
        state: &Value,
        current: ReceiptVisit,
    ) -> Option<ClosedTwoVisitBaseline> {
        let receipts = state.get("dungeon_reward_receipts")?.as_object()?;
        observe_after_abandoned_visit(
            &self.latest,
            current,
            receipts
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
        )
    }
    /// The actual fresh fourth entry may follow a normal completed third
    /// visit which itself had abandoned attempts. Bind only this exact
    /// retained historical map; the real C16 still owns new authorization.
    pub(super) fn fourth_baseline(
        &self,
        state: &Value,
        current: ReceiptVisit,
    ) -> Option<ClosedThreeVisitBaseline> {
        let completed = ReceiptVisit::from_ticks(state.get("story_clear_entry")?.as_i64()?)?;
        let receipts = state.get("dungeon_reward_receipts")?.as_object()?;
        observe_after_abandoned(
            &self.latest,
            completed,
            current,
            receipts
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
        )
    }
    /// Read only actual historical closed third and fourth visits following
    /// the durable abandoned attempts. The proposed fifth entry remains
    /// independently authorized and paid by its actual source C16.
    pub(super) fn fifth_baseline(
        &self,
        state: &Value,
        current: ReceiptVisit,
    ) -> Option<ClosedFourVisitBaseline> {
        let fourth = state.get("story_clear_entry")?.as_i64()?;
        if !crate::story3148_archive::closed_four_receipts_observed(self.source_shape(), fourth) {
            return None;
        }
        let clean = self.source_shape()["dungeon_reward_receipts"].as_object()?;
        let mut cards = BTreeSet::new();
        for name in clean.keys().filter(|key| key.starts_with("card:")) {
            let value = name.strip_prefix("card:")?.parse::<i64>().ok()?;
            if name.as_str() != format!("card:{value}") || !cards.insert(value) {
                return None;
            }
        }
        if cards.len() != 4 || cards.last().copied() != Some(fourth) {
            return None;
        }
        let third = cards.iter().nth(2).copied()?;
        let full = state["dungeon_reward_receipts"].as_object()?;
        observe_fifth_after_abandoned(
            &self.latest,
            [
                ReceiptVisit::from_ticks(third)?,
                ReceiptVisit::from_ticks(fourth)?,
            ],
            current,
            full.iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
        )
    }
}

fn fields(map: &Map<String, Value>) -> bool {
    map.len() == 14
        && [
            "version",
            "account",
            "role",
            "entry",
            "previous_clear",
            "entry_revision",
            "exit_revision",
            "paid_fatigue",
            "remaining_fatigue",
            "rest_seconds",
            "return",
            "loaded",
            "receipts",
            "confirmed_pickups",
        ]
        .iter()
        .all(|name| map.contains_key(*name))
}

fn read_history(
    state: &Value,
    account: &str,
    role: u16,
    revision: i64,
) -> Option<HistoricalAbandonedVisits> {
    let records = state.get(FIELD)?.as_array()?;
    if records.is_empty() || records.len() > 4096 {
        return None;
    }
    let previous = records.first()?["previous_clear"].as_i64()?;
    let previous_visit = ReceiptVisit::from_ticks(previous)?;
    let actual_clear = state.get("story_clear_entry")?.as_i64()?;
    if actual_clear < previous {
        return None;
    }
    let mut previous_exit_revision = 0;
    let mut last_entry = previous;
    let mut historical_map: Option<Map<String, Value>> = None;
    let mut latest: Option<AbandonedVisitObservation> = None;
    let mut source_shape = state.clone();

    for raw in records {
        let map = raw.as_object()?;
        if !fields(map)
            || raw["version"].as_u64() != Some(1)
            || raw["account"].as_str() != Some(account)
            || raw["role"].as_u64() != Some(u64::from(role))
            || raw["previous_clear"].as_i64() != Some(previous)
            || raw["paid_fatigue"].as_u64() != Some(1)
            || raw["remaining_fatigue"]
                .as_u64()
                .is_none_or(|n| n > u64::from(u16::MAX))
            || raw["rest_seconds"].as_u64().is_none_or(|n| n > 600)
            || raw["loaded"].as_bool().is_none()
        {
            return None;
        }
        let entry = raw["entry"].as_i64()?;
        let entry_revision = raw["entry_revision"].as_i64()?;
        let exit_revision = raw["exit_revision"].as_i64()?;
        if entry <= last_entry
            || entry_revision <= previous_exit_revision
            || exit_revision <= entry_revision
            || exit_revision > revision
        {
            return None;
        }
        let current = ReceiptVisit::from_ticks(entry)?;
        let location = raw["return"].as_array()?;
        if location.len() != 5
            || location[0].as_u64() != Some(38)
            || location[1].as_u64() != Some(2)
            || !location[2]
                .as_i64()
                .is_some_and(|v| v > 0 && i32::try_from(v).is_ok())
            || !location[3]
                .as_i64()
                .is_some_and(|v| v > 0 && i32::try_from(v).is_ok())
            || location[4].as_u64().is_none_or(|v| v > 7)
        {
            return None;
        }
        let mut confirmed = BTreeSet::new();
        let list = raw["confirmed_pickups"].as_array()?;
        let saved = raw["receipts"].as_object()?;
        for value in list {
            let key = GroundReceiptKey::from_key(u32::try_from(value.as_u64()?).ok()?)?;
            if !confirmed.insert(key)
                || saved.get(&format!("pickup:{entry}:{}", key.value())) != Some(&Value::Bool(true))
            {
                return None;
            }
        }

        let baseline = if let Some(latest) = latest.as_ref() {
            observe_after_abandoned_visit(
                latest,
                current,
                historical_map
                    .as_ref()?
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_bool())),
            )?
        } else {
            // The explicit durable successful-CAS record supplies the only
            // keys removed to recover the old two-card observation. No
            // arbitrary pickup prefix is used to infer an abandoned run.
            let mut old = saved.clone();
            for key in &confirmed {
                old.remove(&format!("pickup:{entry}:{}", key.value()))?;
            }
            let second_card = format!("card:{previous}");
            let first_name = old
                .keys()
                .find(|name| name.starts_with("card:") && name.as_str() != second_card.as_str())?;
            let first_ticks = first_name.strip_prefix("card:")?.parse::<i64>().ok()?;
            let baseline = observe_baseline(
                ReceiptVisit::from_ticks(first_ticks)?,
                previous_visit,
                current,
                old.iter()
                    .map(|(name, value)| (name.as_str(), value.as_bool())),
            )?;
            source_shape["dungeon_reward_receipts"] = Value::Object(old);
            baseline
        };
        latest = Some(observe_abandoned_visit(
            &baseline,
            current,
            saved
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bool())),
            &confirmed,
        )?);
        historical_map = Some(saved.clone());
        last_entry = entry;
        previous_exit_revision = exit_revision;
    }

    let actual = state.get("dungeon_reward_receipts")?.as_object()?;
    let last = historical_map.as_ref()?;
    if actual_clear == previous {
        if actual != last {
            return None;
        }
    } else {
        // A normal completed later visit is a separate historical shape.
        // Retained abandoned records are checked above; only the *new*
        // known marker is eligible for the closed-three source observer.
        if actual_clear <= last_entry || last.iter().any(|(k, v)| actual.get(k) != Some(v)) {
            return None;
        }
        let mut source_receipts = source_shape["dungeon_reward_receipts"].as_object()?.clone();
        for (key, value) in actual.iter().filter(|(key, _)| !last.contains_key(*key)) {
            if source_receipts.insert(key.clone(), value.clone()).is_some() {
                return None;
            }
        }
        source_shape["dungeon_reward_receipts"] = Value::Object(source_receipts);
    }
    source_shape.as_object_mut()?.remove(FIELD)?;
    Some(HistoricalAbandonedVisits {
        latest: latest?,
        source_shape,
    })
}

/// Only inspect an explicitly accepted, physically matching, owned archive.
/// This is used before a fresh entry transaction, which independently
/// verifies the actual owner and creates a new private live entry witness.
pub(super) fn read_current(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<Option<HistoricalAbandonedVisits>, StoreError> {
    if snapshot.account.id != row.account_id
        || snapshot
            .characters
            .iter()
            .filter(|r| r.id == row.id)
            .count()
            != 1
        || !snapshot.characters.iter().any(|r| r == row)
    {
        return Ok(None);
    }
    let state = row.state()?;
    Ok(read_history(
        &state,
        &row.account_id,
        row.id,
        snapshot.revision,
    ))
}

/// Selection only observes the durable closed history on its existing row;
/// the caller's selected-role authority and later entry transaction are
/// unchanged. This does not produce a live baseline or ledger.
pub(super) fn reselect_archive_observed(row: &CharacterRecord) -> Result<bool, StoreError> {
    let state = row.state()?;
    let Some(history) = read_history(&state, &row.account_id, row.id, i64::MAX) else {
        return Ok(false);
    };
    let clean = history.source_shape();
    Ok(
        crate::story3146_archive::reselect_archive_observed(clean, row.job, row.level)
            || crate::story3147_archive::reselect_archive_observed(clean, row.job, row.level)
            || crate::story3148_entry::reselect_archive_observed(clean, row.job, row.level)
            || crate::story3148_archive::reselect_archive_observed(clean, row.job, row.level)
            || crate::story3149_entry::reselect_archive_observed(clean, row.job, row.level)
            || crate::story3149_archive::reselect_archive_observed(clean, row.job, row.level),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detached_durable_history_rejects_wrong_owner_and_unrecorded_keys() {
        // Structural observations only, never written as a production history.
        let shape = json!({
            "tutorial_finished":true,"accepted_quests":[3147],
            "completed_quests":[3145,4873,3157,3054,3146],
            "wisdom_map_ready":{},"npc_quest_ready":{},
            "story_clear_entry":20,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:7":true,"pickup:30:8":true},
            "story3147_abandoned_visits":[{
                "version":1,"account":"detached","role":1,"entry":30,"previous_clear":20,
                "entry_revision":5,"exit_revision":7,"paid_fatigue":1,"remaining_fatigue":100,"rest_seconds":600,"return":[38,2,1,1,5],
                "loaded":true,"receipts":{"card:10":true,"card:20":true,"pickup:20:7":true,"pickup:30:8":true},
                "confirmed_pickups":[8]
            }]
        });
        let history = read_history(&shape, "detached", 1, 7).unwrap();
        assert!(crate::story3146_archive::reselect_archive_observed(
            history.source_shape(),
            9,
            5
        ));
        let mut wrong_ready = shape.clone();
        wrong_ready["wisdom_map_ready"]["3147"] = json!(true);
        let wrong_history = read_history(&wrong_ready, "detached", 1, 7).unwrap();
        assert!(!crate::story3146_archive::reselect_archive_observed(
            wrong_history.source_shape(),
            9,
            5
        ));
        assert!(
            history.source_shape()["dungeon_reward_receipts"]
                .get("pickup:30:8")
                .is_none()
        );
        assert!(
            history
                .next_baseline(&shape, ReceiptVisit::from_ticks(40).unwrap())
                .is_some()
        );
        assert!(
            history
                .next_baseline(&shape, ReceiptVisit::from_ticks(30).unwrap())
                .is_none()
        );
        assert!(read_history(&shape, "other", 1, 7).is_none());
        assert!(read_history(&shape, "detached", 2, 7).is_none());
        assert!(read_history(&shape, "detached", 1, 6).is_none());
        let mut card = shape.clone();
        card["dungeon_reward_receipts"]["card:30"] = json!(true);
        card["story3147_abandoned_visits"][0]["receipts"]["card:30"] = json!(true);
        assert!(read_history(&card, "detached", 1, 7).is_none());
        let mut false_receipt = shape.clone();
        false_receipt["dungeon_reward_receipts"]["pickup:30:8"] = json!(false);
        false_receipt["story3147_abandoned_visits"][0]["receipts"]["pickup:30:8"] = json!(false);
        assert!(read_history(&false_receipt, "detached", 1, 7).is_none());
        let mut altered_old = shape.clone();
        altered_old["dungeon_reward_receipts"]["pickup:20:7"] = json!(false);
        altered_old["story3147_abandoned_visits"][0]["receipts"]["pickup:20:7"] = json!(false);
        assert!(read_history(&altered_old, "detached", 1, 7).is_none());
        let mut invalid_rest = shape.clone();
        invalid_rest["story3147_abandoned_visits"][0]["rest_seconds"] = json!(601);
        assert!(read_history(&invalid_rest, "detached", 1, 7).is_none());
        let mut missing = shape.clone();
        missing["story3147_abandoned_visits"][0]["confirmed_pickups"] = json!([]);
        assert!(read_history(&missing, "detached", 1, 7).is_none());
        let mut unknown = shape.clone();
        unknown["dungeon_reward_receipts"]["pickup:31:8"] = json!(true);
        assert!(read_history(&unknown, "detached", 1, 7).is_none());
    }
    #[test]
    fn detached_repeated_abandonment_retains_only_named_history_for_later_archive() {
        let record = |entry, entry_revision, exit_revision, keys: Vec<u32>, receipts: Value| {
            json!({
                "version":1,"account":"detached","role":1,"entry":entry,"previous_clear":20,
                "entry_revision":entry_revision,"exit_revision":exit_revision,"paid_fatigue":1,
                "remaining_fatigue":100,"rest_seconds":600,"return":[38,2,1,1,5],"loaded":true,"receipts":receipts,
                "confirmed_pickups":keys
            })
        };
        let first = json!({"card:10":true,"card:20":true,"pickup:20:7":true,"pickup:30:8":true});
        let second = first.clone();
        let mut state = json!({
            "story_clear_entry":20,
            "dungeon_reward_receipts":second.clone(),
            "story3147_abandoned_visits":[
                record(30,5,7,vec![8],first),
                record(40,8,9,vec![],second)
            ]
        });
        let history = read_history(&state, "detached", 1, 9).unwrap();
        assert!(
            history
                .next_baseline(&state, ReceiptVisit::from_ticks(40).unwrap())
                .is_none()
        );
        assert!(
            history
                .next_baseline(&state, ReceiptVisit::from_ticks(50).unwrap())
                .is_some()
        );
        state["story_clear_entry"] = json!(50);
        state["dungeon_reward_receipts"]["pickup:50:8"] = json!(true);
        state["dungeon_reward_receipts"]["card:50"] = json!(true);
        let finished = read_history(&state, "detached", 1, 10).unwrap();
        assert!(
            finished.source_shape()["dungeon_reward_receipts"]
                .get("pickup:30:8")
                .is_none()
        );
        assert_eq!(
            finished.source_shape()["dungeon_reward_receipts"]["pickup:50:8"],
            json!(true)
        );
        assert_eq!(
            finished.source_shape()["dungeon_reward_receipts"]["card:50"],
            json!(true)
        );
        assert!(
            finished
                .next_baseline(&state, ReceiptVisit::from_ticks(60).unwrap())
                .is_none()
        );
        assert!(
            finished
                .fourth_baseline(&state, ReceiptVisit::from_ticks(60).unwrap())
                .is_some()
        );
        assert!(
            finished
                .fourth_baseline(&state, ReceiptVisit::from_ticks(50).unwrap())
                .is_none()
        );
        // Detached historical shape of the later fourth visit and the
        // following ordinary meeting; no entry or actual task is created.
        state["story_clear_entry"] = json!(60);
        state["dungeon_reward_receipts"]["card:60"] = json!(true);
        state["dungeon_reward_receipts"]["pickup:60:9"] = json!(true);
        state["tutorial_finished"] = json!(true);
        state["accepted_quests"] = json!([4875]);
        state["completed_quests"] = json!([3145, 4873, 3157, 3054, 3146, 3147, 3148]);
        state["wisdom_map_ready"] = json!({});
        state["npc_quest_ready"] = json!({});
        let fourth = read_history(&state, "detached", 1, 12).unwrap();
        assert!(crate::story3148_archive::meeting_shape_observed(
            fourth.source_shape(),
            9,
            8,
            false
        ));
        assert!(!crate::story3148_archive::meeting_shape_observed(
            fourth.source_shape(),
            9,
            8,
            true
        ));
        assert_eq!(state["dungeon_reward_receipts"]["pickup:30:8"], json!(true));
        assert!(
            fourth.source_shape()["dungeon_reward_receipts"]
                .get("pickup:30:8")
                .is_none()
        );
        state["npc_quest_ready"]["4875"] = json!(true);
        let ready = read_history(&state, "detached", 1, 12).unwrap();
        assert!(crate::story3148_archive::meeting_shape_observed(
            ready.source_shape(),
            9,
            8,
            true
        ));
        state["dungeon_reward_receipts"]["pickup:30:8"] = json!(false);
        assert!(read_history(&state, "detached", 1, 12).is_none());
    }
}
