//! Original China 06:00 fatigue and daily-quest migration, without writes.
use crate::store::{StoreError, fatigue_day};
use dof100_domain::FatigueDay;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DailyCatalog {
    schema: u32,
    source: String,
    branch: String,
    commit: String,
    ids: BTreeSet<u32>,
}
static DAILY: OnceLock<Result<DailyCatalog, StoreError>> = OnceLock::new();
fn daily_ids() -> Result<&'static BTreeSet<u32>, StoreError> {
    let catalog = DAILY
        .get_or_init(|| {
            let value: DailyCatalog = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/daily-quests.json"
            ))
            .map_err(|_| invalid())?;
            if value.schema != 1
                || value.source != "panliming666/dof100"
                || value.branch != "dev"
                || value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || value.ids.len() != 103
            {
                return Err(invalid());
            }
            Ok(value)
        })
        .as_ref()
        .map_err(|e| *e)?;
    Ok(&catalog.ids)
}
fn text<'a>(state: &'a Value, key: &str) -> Result<Option<&'a str>, StoreError> {
    match state.get(key).filter(|v| !v.is_null()) {
        Some(v) => v.as_str().map(Some).ok_or_else(invalid),
        None => Ok(None),
    }
}
fn number(state: &Value, key: &str, default: i32) -> Result<i32, StoreError> {
    state
        .get(key)
        .filter(|v| !v.is_null())
        .map_or(Ok(default), |v| {
            v.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(invalid)
        })
}
fn is_daily(value: &Value, daily: &BTreeSet<u32>) -> bool {
    value
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .is_some_and(|id| daily.contains(&id))
}
fn reset_quests(state: &mut Value, today: &str) -> Result<(), StoreError> {
    let daily = daily_ids()?;
    let mut last = text(state, "quest_daily_day")?.map(str::to_owned);
    if last.as_deref().is_some_and(|d| d >= today) {
        return Ok(());
    }
    if last.is_none() {
        if !state
            .get("completed_quests")
            .and_then(Value::as_array)
            .is_some_and(|rows| rows.iter().any(|v| is_daily(v, daily)))
        {
            return Ok(());
        }
        last = text(state, "fatigue_day")?.map(str::to_owned);
        if last.as_deref().is_some_and(|d| d >= today) {
            return Ok(());
        }
    }
    state["quest_daily_day"] = json!(today);
    if last.is_some()
        && let Some(rows) = state
            .get_mut("completed_quests")
            .and_then(Value::as_array_mut)
    {
        rows.retain(|v| !is_daily(v, daily));
    }
    Ok(())
}
pub fn normalize_fatigue(state: &Value, now: i64) -> Result<Value, StoreError> {
    state.as_object().ok_or_else(invalid)?;
    let today = fatigue_day(FatigueDay::from_unix_seconds(now).ordinal());
    let previous = text(state, "fatigue_day")?.map(str::to_owned);
    let mut next = state.clone();
    if previous.as_deref().is_some_and(|d| d >= today.as_str()) {
        if state.get("quest_daily_day").is_some_and(|v| !v.is_null()) {
            reset_quests(&mut next, &today)?;
        }
        return Ok(next);
    }
    reset_quests(&mut next, &today)?;
    let limit = number(&next, "fatigue_limit", 156)?.clamp(0, 65535);
    if previous.is_some() {
        if let Some(ledger) = next.get_mut("solo_black_diamond").filter(|v| v.is_object()) {
            let extra = number(ledger, "extra", 0)?.clamp(0, limit.min(32));
            if extra == 0 {
                next.as_object_mut()
                    .ok_or_else(invalid)?
                    .remove("solo_black_diamond");
            } else {
                ledger["baseLeft"] = json!(limit - extra);
            }
        }
        let diamond = next
            .get("solo_black_diamond")
            .filter(|v| v.is_object())
            .map_or(Ok(0), |v| number(v, "extra", 0).map(|n| n.max(0)))?;
        if let Some(room) = next.get_mut("gm_room_fatigue").filter(|v| v.is_object()) {
            let extra = number(room, "extra", 0).unwrap_or(0).max(0);
            if extra == 0 {
                next.as_object_mut()
                    .ok_or_else(invalid)?
                    .remove("gm_room_fatigue");
            } else {
                room["baseLeft"] =
                    json!((i64::from(limit) - i64::from(diamond) - i64::from(extra)).max(0));
                room.as_object_mut()
                    .ok_or_else(invalid)?
                    .remove("spentAboveLimit");
            }
        }
    }
    if previous.is_some() || next.get("fatigue").is_none_or(Value::is_null) {
        next["fatigue"] = json!(limit);
    }
    next["fatigue_day"] = json!(today);
    Ok(next)
}
