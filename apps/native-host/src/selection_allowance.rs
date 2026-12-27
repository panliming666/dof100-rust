//! Source room and black-diamond fatigue ledgers; configuration is caller-owned.
use crate::{
    daily_fatigue::normalize_fatigue,
    selection_switch::commit_projection,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde_json::{Value, json};
const ROOM: &str = "gm_room_fatigue";
const DIAMOND: &str = "solo_black_diamond";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn number(value: Option<&Value>, field: &str, fallback: i32) -> Result<i32, StoreError> {
    value
        .and_then(|v| v.get(field))
        .filter(|v| !v.is_null())
        .map_or(Ok(fallback), |v| {
            v.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(invalid)
        })
}
fn count(value: Option<&Value>, field: &str) -> i32 {
    number(value, field, 0).unwrap_or(0).max(0)
}
fn diamond(
    state: &Value,
    literal: bool,
    enabled: bool,
    now: i64,
) -> Result<Option<Value>, StoreError> {
    if !enabled && !literal {
        return Ok(None);
    }
    let mut root = normalize_fatigue(state, now)?;
    let ledger = root.get(DIAMOND).filter(|v| v.is_object());
    let limit = number(Some(&root), "fatigue_limit", 156)?.clamp(0, 65535);
    let left = number(Some(&root), "fatigue", limit)?.clamp(0, limit);
    let extra = number(ledger, "extra", 0)?.clamp(0, limit.min(32));
    // Daily normalization is intentionally discarded on this early return.
    if enabled == (extra > 0) {
        return Ok(None);
    }
    if enabled {
        let bonus = 32.min(65535 - limit);
        if bonus == 0 {
            return Ok(None);
        }
        let unused = number(ledger, "unused", bonus)?.clamp(0, bonus);
        root[DIAMOND] = json!({"extra":bonus,"baseLeft":left});
        root["fatigue_limit"] = json!(limit + bonus);
        root["fatigue"] = json!(left + unused);
    } else {
        let original = limit - extra;
        let anchor = number(ledger, "baseLeft", original)?.clamp(0, original);
        let unused = (left - anchor).clamp(0, extra);
        root[DIAMOND] = json!({"unused":unused});
        root["fatigue_limit"] = json!(original);
        root["fatigue"] = json!(left - unused);
    }
    Ok(Some(root))
}
fn plan(
    state: &Value,
    room_literal: bool,
    diamond_literal: bool,
    wanted: i32,
    enabled: bool,
    now: i64,
) -> Result<Option<Value>, StoreError> {
    if wanted == 0 && !room_literal {
        return diamond(state, diamond_literal, enabled, now);
    }
    let mut root = normalize_fatigue(state, now)?;
    let limit = number(Some(&root), "fatigue_limit", 156)?.clamp(0, 65535);
    let left = number(Some(&root), "fatigue", limit)?.clamp(0, limit);
    let diamond = root.get(DIAMOND).filter(|v| v.is_object());
    let room = root.get(ROOM).filter(|v| v.is_object());
    let old_diamond = number(diamond, "extra", 0)?.clamp(0, limit.min(32));
    let old_room = number(room, "extra", 0)?.clamp(0, (limit - old_diamond).min(156));
    let base_limit = limit - old_diamond - old_room;
    let new_diamond = if enabled {
        32.min(65535 - base_limit)
    } else {
        0
    };
    let new_room = wanted.min(65535 - base_limit - new_diamond);
    if new_room == old_room && new_diamond == old_diamond {
        return Ok(None);
    }
    let unused_diamond = if old_diamond > 0 {
        (left - count(diamond, "baseLeft")).clamp(0, old_diamond)
    } else {
        number(diamond, "unused", 32)?.clamp(0, 32)
    };
    let without_diamond = left - if old_diamond > 0 { unused_diamond } else { 0 };
    let unused_room = if old_room > 0 {
        (without_diamond - count(room, "baseLeft")).clamp(0, old_room)
    } else {
        0
    };
    let base_left = (without_diamond - unused_room).clamp(0, base_limit);
    let spent = (old_room - unused_room).wrapping_add(count(room, "spentAboveLimit"));
    let with_room = base_left.wrapping_add(new_room.wrapping_sub(spent).max(0));
    let mut fresh = json!({"extra":new_room,"baseLeft":base_left});
    if spent > new_room {
        fresh["spentAboveLimit"] = json!(spent - new_room);
    }
    if new_room == 0 && spent == 0 {
        root.as_object_mut().ok_or_else(invalid)?.remove(ROOM);
    } else {
        root[ROOM] = fresh;
    }
    if new_diamond > 0 {
        root[DIAMOND] = json!({"extra":new_diamond,"baseLeft":with_room});
    } else if old_diamond > 0 {
        root[DIAMOND] = json!({"unused":unused_diamond});
    }
    root["fatigue_limit"] = json!(base_limit + new_room + new_diamond);
    root["fatigue"] = json!(with_room.wrapping_add(unused_diamond.min(new_diamond)));
    Ok(Some(root))
}
/// Apply the supplied launcher's effective identities without changing either
/// configuration or PremiumExpirations. The bool records the source SQL call.
pub fn apply_room_and_diamond(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    has_room: bool,
    black_diamond: bool,
) -> Result<(CharacterRecord, bool), StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let wanted = if has_room {
        number(
            snapshot
                .globals
                .get("RoomControl")
                .and_then(|v| v.get(&row.account_id)),
            "Amount",
            0,
        )?
        .clamp(0, 156)
    } else {
        0
    };
    let state = row.state()?;
    let projected = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&row.account_id))
        .and_then(|v| v.get("Counts"))
        .and_then(Value::as_array)
        .is_some_and(|v| v.iter().any(|n| n.as_i64().is_some_and(|n| n > 0)));
    let literal = |key: &str| {
        row.state_json.contains(&format!("\"{key}\"")) || projected && state.get(key).is_some()
    };
    let Some(after) = plan(
        &state,
        literal(ROOM),
        literal(DIAMOND),
        wanted,
        black_diamond,
        now,
    )?
    else {
        return Ok((row.clone(), false));
    };
    let mut next = row.clone();
    next.state_json = after.to_string();
    Ok((commit_projection(snapshot, row, &next, now)?, true))
}
