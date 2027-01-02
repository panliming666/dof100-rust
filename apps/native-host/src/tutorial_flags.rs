//! Original account tutorial flags, cutscene receipts and C143 state plans.
use crate::{
    craft::{NativeCraftView, growth_expired},
    period_inventory::{self, DAILY, MONDAY, MONTHLY, RAID, SPECIAL, SPIRIT},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub const TUTORIAL_DUNGEONS: [u32; 18] = [
    7110, 7111, 7112, 7113, 7114, 7115, 7116, 7117, 7118, 7119, 7124, 7125, 7145, 10001, 10002,
    10005, 100002457, 100002493,
];
pub const POTION_ACK: [u8; 12] = [1, 1, 3, 0, 26, 33, 0, 0, 1, 0, 0, 0];

#[derive(Clone, Copy)]
pub struct TutorialContext<'a> {
    pub phase: &'a str,
    pub current_player: bool,
    pub dungeon: u32,
    pub room: i32,
}
impl TutorialContext<'static> {
    pub const fn town() -> Self {
        Self {
            phase: "Town",
            current_player: true,
            dungeon: 0,
            room: 0,
        }
    }
}
pub struct TutorialPlan {
    pub globals: Value,
    pub character: Option<CharacterRecord>,
    pub packets: Vec<EntryPacket>,
    pub changed: bool,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn byte_array(value: &Value) -> Result<Vec<u8>, StoreError> {
    value
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|v| {
            v.as_u64()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(invalid)
        })
        .collect()
}
pub fn watched_cutscenes(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let seen = state
        .get("watched_cutscenes")
        .map_or_else(|| Ok(Vec::new()), byte_array)?;
    Ok(seen
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}
/// This is history only. The source does not use it to invent a login story key.
pub fn entry_cutscene_flags(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    watched_cutscenes(row)
}
pub fn account_flags(globals: &Value, account: &str) -> Result<Vec<u8>, StoreError> {
    if account.is_empty() {
        return Ok(Vec::new());
    }
    let Some(book) = globals.get("AccountTutorialFlags") else {
        return Ok(Vec::new());
    };
    let Some(value) = book.as_object().ok_or_else(invalid)?.get(account) else {
        return Ok(Vec::new());
    };
    Ok(byte_array(value)?
        .into_iter()
        .filter(|&n| n < 16)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect())
}
pub fn account_flags_packet(flags: &[u8]) -> Vec<u8> {
    let flags = flags
        .iter()
        .copied()
        .filter(|&n| n < 16)
        .collect::<BTreeSet<_>>();
    let mut body = vec![flags.len() as u8];
    body.extend(flags);
    body
}
pub fn initial_flags715(globals: &Value, account: &str) -> Result<Vec<u8>, StoreError> {
    Ok(account_flags_packet(&account_flags(globals, account)?))
}
fn mark_seen(row: &CharacterRecord, key: u8) -> Result<CharacterRecord, StoreError> {
    let mut seen = watched_cutscenes(row)?;
    if seen.contains(&key) {
        return Ok(row.clone());
    }
    seen.push(key);
    seen.sort();
    let mut next = row.clone();
    let mut state = row.state()?;
    state["watched_cutscenes"] = json!(seen);
    next.state_json = state.to_string();
    Ok(next)
}
fn set_account_flag(globals: &Value, account: &str, key: u8) -> Result<Value, StoreError> {
    if account.is_empty() || key >= 16 {
        return Ok(globals.clone());
    }
    let mut next = globals.clone();
    let root = next.as_object_mut().ok_or_else(invalid)?;
    let book = root
        .entry("AccountTutorialFlags")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(invalid)?;
    let mut flags = book
        .get(account)
        .filter(|v| !v.is_null())
        .map_or_else(|| Ok(Vec::new()), byte_array)?;
    if flags.contains(&key) {
        return Ok(globals.clone());
    }
    flags.push(key);
    flags.sort();
    book.insert(account.to_owned(), json!(flags));
    Ok(next)
}
pub(crate) fn expansion(state: &Value) -> i32 {
    state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 3)
        * 8
}
pub(crate) fn locked(state: &Value, slot: i32) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|name| {
            state.get(*name).filter(|v| !v.is_null()).is_some_and(|v| {
                v.as_object()
                    .is_none_or(|v| v.contains_key(&slot.to_string()))
            })
        })
}
// GetInventory catches malformed numbers as a complete empty read, keeps the
// source's partial-row rules, and merges only its six fixed cube templates.
pub(crate) fn inventory(state: &Value, now: i64) -> Vec<(i32, i64, i64)> {
    let Some(rows) = state.get("inventory").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::<(i32, i64, i64)>::new();
    for raw in rows {
        let Some(raw) = raw.as_array().filter(|v| v.len() >= 3) else {
            continue;
        };
        let slot = if raw[0].is_number() {
            let Some(n) = raw[0].as_i64().and_then(|n| i32::try_from(n).ok()) else {
                return Vec::new();
            };
            n
        } else {
            -1
        };
        let item = if raw[1].is_number() {
            let Some(n) = raw[1].as_i64() else {
                return Vec::new();
            };
            n
        } else {
            0
        };
        let count = if raw[2].is_number() {
            let Some(n) = raw[2].as_i64() else {
                return Vec::new();
            };
            n
        } else {
            0
        };
        if !(slot >= 3 || slot == 1 && item == 1)
            || item <= 0
            || count <= 0
            || !period_inventory::visible(state, slot, item, false, now)
            || item >= 100000000 && growth_expired(state, slot, item, now)
        {
            continue;
        }
        let fixed = match item {
            10100115 => 369,
            10100116 => 370,
            10099773 => 371,
            10099774 => 372,
            10099775 => 373,
            10099776 => 374,
            _ => slot,
        };
        if fixed >= 369
            && matches!(
                item,
                10100115 | 10100116 | 10099773 | 10099774 | 10099775 | 10099776
            )
        {
            if let Some(old) = out.iter_mut().find(|i| i.0 == fixed && i.1 == item) {
                old.2 = old.2.wrapping_add(count).min(i64::from(i32::MAX));
            } else {
                out.push((fixed, item, count));
            }
        } else {
            out.push((slot, item, count));
        }
    }
    out
}
fn worn_at(state: &Value, slot: i32, now: i64) -> bool {
    state
        .get("equipment")
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter().any(|raw| {
                let Some(raw) = raw.as_array() else {
                    return false;
                };
                let values = raw.iter().filter_map(Value::as_i64).collect::<Vec<_>>();
                values.len() == 2
                    && values[0] == i64::from(slot)
                    && values[1] > 0
                    && !growth_expired(state, 65536 + slot, values[1], now)
            })
        })
}
pub(crate) fn clear_position(
    root: &mut Value,
    original: &Value,
    slot: i32,
    was_empty: bool,
    now: i64,
) -> bool {
    let key = slot.to_string();
    let canonical = (65536 + slot).to_string();
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(value) = root.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = value.as_object_mut() else {
            return false;
        };
        if map.get(&key).is_none_or(Value::is_null) {
            continue;
        }
        let saved = map.remove(&key).expect("existing field");
        if was_empty
            && matches!(name, "unsealed" | "durability")
            && map.get(&canonical).is_none_or(Value::is_null)
            && worn_at(original, slot, now)
        {
            map.insert(canonical.clone(), saved);
        }
    }
    true
}
fn lesson_tool(before: &Value, next: &mut Value, items: &[(i32, i64, i64)]) {
    let Some(job) = before.get("expert_job").and_then(Value::as_object) else {
        return;
    };
    let Some(slot) = job
        .get("lesson_tool_slot")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
    else {
        return;
    };
    let tool = match job.get("id").and_then(Value::as_i64) {
        Some(1) => 2600482,
        Some(2) => 2600463,
        Some(4) => 2600474,
        _ => return,
    };
    if items.iter().any(|i| i.0 == slot && i.1 == tool && i.2 == 1) {
        return;
    }
    let Some(raw) = before.get("inventory").and_then(Value::as_array) else {
        return;
    };
    let old = raw
        .iter()
        .filter_map(|v| {
            let v = v.as_array().filter(|v| v.len() >= 3)?;
            if v[1].as_i64() != Some(tool) || v[2].as_i64() != Some(1) {
                return None;
            }
            v[0].as_i64().and_then(|n| i32::try_from(n).ok())
        })
        .collect::<BTreeSet<_>>();
    let job = next["expert_job"].as_object_mut().expect("cloned job");
    job.remove("lesson_tool_slot");
    if !old.contains(&slot) {
        return;
    }
    let current = items
        .iter()
        .filter(|i| i.1 == tool && i.2 == 1)
        .map(|i| i.0)
        .collect::<Vec<_>>();
    if current.len() != old.len() {
        return;
    }
    let moved = current
        .into_iter()
        .filter(|n| !old.contains(n))
        .collect::<Vec<_>>();
    if moved.len() == 1 {
        job.insert("lesson_tool_slot".to_owned(), json!(moved[0]));
    }
}
fn received_potion(
    row: &CharacterRecord,
    next: Value,
    items: &[(i32, i64, i64)],
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    write_received_untimed(row, next, items, now, |item| (item == 8474).then_some(0))
}
/// Source WriteReceivedItems for callers that prove every new copy is untimed
/// and below mythology rarity. The callback rejects other item families and
/// returns the original maximum durability; retained copies are unchanged.
pub(crate) fn write_received_untimed(
    row: &CharacterRecord,
    next: Value,
    items: &[(i32, i64, i64)],
    now: i64,
    maximum: impl Fn(i64) -> Option<u16>,
) -> Result<Option<CharacterRecord>, StoreError> {
    write_received_items(row, next, items, now, |item| {
        if period_inventory::voucher_days(item) == 0
            && period_inventory::classify(item) & period_inventory::SHARED_STONE == 0
        {
            maximum(item)
        } else {
            None
        }
    })
}
/// Source WriteReceivedItems/WithInventory for validated non-myth copies.
/// Callers validate the item family; this writer assigns original voucher
/// deadlines as well as preserving the period/deadline records of old stock.
pub(crate) fn write_received_items(
    row: &CharacterRecord,
    next: Value,
    items: &[(i32, i64, i64)],
    now: i64,
    maximum: impl Fn(i64) -> Option<u16>,
) -> Result<Option<CharacterRecord>, StoreError> {
    write_received_items_inner(row, next, items, now, maximum, |_, _, _, _| Ok(true))
}

/// The source new-copy hook runs after ClearBagPosition/durability and before
/// voucher/period stamps. Ordinary callers retain the same empty hook.
pub(crate) fn write_received_items_with_craft(
    row: &CharacterRecord,
    next: Value,
    items: &[(i32, i64, i64)],
    now: i64,
    maximum: impl Fn(i64) -> Option<u16>,
    craft: impl FnMut(&mut Value, i32, i64, i64) -> Result<bool, StoreError>,
) -> Result<Option<CharacterRecord>, StoreError> {
    write_received_items_inner(row, next, items, now, maximum, craft)
}

/// Source C64 aggregates all old coins into canonical slot one, then the
/// original receipt writer still rejects any remaining duplicate positions.
/// No caller can submit arbitrary new rows through this item-one entry point.
pub(crate) fn write_cash_coins(
    row: &CharacterRecord,
    credit: i64,
    cera_after: i64,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let mut next = row.state()?;
    let before_cera = next["cera"]
        .as_i64()
        .filter(|amount| (0..=i64::from(i32::MAX)).contains(amount))
        .unwrap_or(0);
    if !(1..=3200).contains(&credit) || cera_after < 0 || cera_after >= before_cera {
        return Ok(None);
    }
    let mut items = inventory(&next, now);
    let mut total = credit;
    for item in items.iter().filter(|item| item.1 == 1) {
        let Some(sum) = total
            .checked_add(item.2)
            .filter(|sum| *sum <= i64::from(i32::MAX))
        else {
            return Ok(None);
        };
        total = sum;
    }
    // Retain every non-coin occurrence, including same-slot legacy rows.
    items.retain(|item| item.1 != 1);
    items.push((1, 1, total));
    next["cera"] = json!(cera_after);
    write_received_items_inner(
        row,
        next,
        &items,
        now,
        |item| (item == 1).then_some(0),
        |_, _, _, _| Ok(true),
    )
}

fn write_received_items_inner(
    row: &CharacterRecord,
    mut next: Value,
    items: &[(i32, i64, i64)],
    now: i64,
    maximum: impl Fn(i64) -> Option<u16>,
    mut craft: impl FnMut(&mut Value, i32, i64, i64) -> Result<bool, StoreError>,
) -> Result<Option<CharacterRecord>, StoreError> {
    let before = row.state()?;
    let existing = inventory(&before, now);
    if items.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != items.len() {
        return Ok(None);
    }
    for &(slot, item, count) in items {
        if existing.iter().any(|i| i.0 == slot && i.1 == item) {
            continue;
        }
        let Some(durability) = maximum(item) else {
            return Ok(None);
        };
        if !clear_position(
            &mut next,
            &before,
            slot,
            !existing.iter().any(|i| i.0 == slot),
            now,
        ) {
            return Ok(None);
        }
        if durability > 0 {
            if !next.get("durability").is_some_and(Value::is_object) {
                next["durability"] = json!({});
            }
            next["durability"][slot.to_string()] = json!(durability);
        }
        if !craft(&mut next, slot, item, count)? {
            return Ok(None);
        }
    }
    // StampNewVouchers inspects the raw prior array, not effective GetInventory.
    // A retained same-slot/item legacy copy keeps an absent deadline; an expired
    // identical copy no longer occupies that slot and gets a new elapsed date.
    for &(slot, item, _) in items {
        let days = period_inventory::voucher_days(item);
        if days == 0 {
            continue;
        }
        let old = next
            .get("inventory")
            .and_then(Value::as_array)
            .is_some_and(|old| {
                old.iter().any(|raw| {
                    raw.as_array().filter(|r| r.len() >= 3).is_some_and(|r| {
                        r[0].as_i64().and_then(|v| i32::try_from(v).ok()) == Some(slot)
                            && r[1].as_i64() == Some(item)
                    })
                })
            });
        let expired = next
            .get("adventure_item_expiry")
            .and_then(|v| v.get(slot.to_string()))
            .and_then(Value::as_array)
            .filter(|v| v.len() == 2)
            .is_some_and(|v| {
                v[0].as_i64() == Some(item)
                    && v[1].as_i64().is_some_and(|end| end > 0 && end <= now)
            });
        if old && !expired {
            continue;
        }
        if next.get("adventure_item_expiry").is_none_or(Value::is_null) {
            next["adventure_item_expiry"] = json!({});
        }
        if let Some(records) = next
            .get_mut("adventure_item_expiry")
            .and_then(Value::as_object_mut)
        {
            let expiry = now
                .checked_add(i64::from(days) * 86400)
                .ok_or_else(invalid)?;
            records.insert(slot.to_string(), json!([item, expiry]));
        }
    }
    // New shared event stones remain a caller-owned branch; retained effective
    // stones read at the same `now` cannot be expired here.
    let prior = next.clone();
    lesson_tool(&prior, &mut next, items);
    let mut ordered = items.to_vec();
    ordered.sort_by_key(|i| i.0);
    next["inventory"] = json!(
        ordered
            .iter()
            .map(|i| [i64::from(i.0), i.1, i.2])
            .collect::<Vec<_>>()
    );
    let clock = period_inventory::calendar(now);
    for (mask, key, stamp) in [
        (
            SPIRIT,
            "spirit_stone_inventory_week",
            clock.thursday.as_str(),
        ),
        (RAID, "raid_ticket_inventory_week", clock.saturday.as_str()),
        (DAILY, "pc_room_inventory_day", clock.day.as_str()),
        (
            SPECIAL,
            "special_item_inventory_week",
            clock.thursday.as_str(),
        ),
        (MONDAY, "monday_shop_inventory_week", clock.monday.as_str()),
        (MONTHLY, "cash_item_inventory_month", clock.month.as_str()),
    ] {
        if items
            .iter()
            .any(|i| period_inventory::classify(i.1) & mask != 0)
        {
            next[key] = json!(stamp);
        } else {
            next.as_object_mut().expect("state").remove(key);
        }
    }
    if let Some(records) = next
        .get_mut("adventure_item_expiry")
        .and_then(Value::as_object_mut)
    {
        let mut remove = Vec::new();
        for (key, value) in records.iter() {
            let Ok(slot) = key.trim().parse::<i32>() else {
                continue;
            };
            if slot >= 131072 {
                continue;
            }
            let Some(value) = value.as_array() else {
                continue;
            };
            let remaining = items.iter().filter(|i| i.0 == slot).collect::<Vec<_>>();
            if remaining.is_empty() {
                remove.push(key.clone());
                continue;
            }
            let Some(item) = value.first().and_then(Value::as_i64) else {
                return Ok(None);
            };
            if !remaining.iter().any(|i| i.1 == item) {
                remove.push(key.clone());
            }
        }
        for key in remove {
            records.remove(&key);
        }
        if records.is_empty() {
            next.as_object_mut()
                .expect("state")
                .remove("adventure_item_expiry");
        }
    }
    let mut after = row.clone();
    after.state_json = next.to_string();
    let mut actual = inventory(&next, now);
    actual.sort_by_key(|i| i.0);
    if actual != ordered {
        return Ok(None);
    }
    Ok(Some(after))
}
#[cfg(test)]
mod cash_coin_writer_tests {
    use super::*;
    fn row(inventory: Value) -> CharacterRecord {
        CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:1,job:0,favorite_slot:0,other:Default::default(),state_json:json!({"inventory":inventory,"cera":1000,"future_asset_state":{"Version":17,"Nested":[1,null,"keep"]}}).to_string()}
    }
    #[test]
    fn strict_received_items_stays_strict_while_cash_coin_scope_preserves_legacy_rows() {
        let row = row(json!([[65, 8474, 2], [65, 6002, 3]]));
        let state = row.state().unwrap();
        let items = inventory(&state, 1_800_000_000);
        assert!(
            write_received_items(&row, state.clone(), &items, 1_800_000_000, |_| Some(0))
                .unwrap()
                .is_none()
        );
        assert!(
            write_cash_coins(&row, 1, 900, 1_800_000_000)
                .unwrap()
                .is_none()
        );
        let merged = row_for_coins();
        let received = write_cash_coins(&merged, 1, 900, 1_800_000_000)
            .unwrap()
            .unwrap()
            .state()
            .unwrap();
        assert_eq!(received["inventory"], json!([[1, 1, 6], [65, 8474, 4]]));
        assert_eq!(received["future_asset_state"], state["future_asset_state"]);
        assert!(
            write_cash_coins(&row, 0, 900, 1_800_000_000)
                .unwrap()
                .is_none()
        );
        assert!(
            write_cash_coins(&row, 3201, 900, 1_800_000_000)
                .unwrap()
                .is_none()
        );
        let exact = row_for_limit(i64::from(i32::MAX) - 1);
        assert_eq!(
            write_cash_coins(&exact, 1, 900, 1_800_000_000)
                .unwrap()
                .unwrap()
                .state()
                .unwrap()["inventory"],
            json!([[1, 1, i32::MAX]])
        );
        assert!(
            write_cash_coins(&row_for_limit(i64::from(i32::MAX)), 1, 900, 1_800_000_000)
                .unwrap()
                .is_none()
        );
    }
    fn row_for_limit(coins: i64) -> CharacterRecord {
        row(json!([[1, 1, coins]]))
    }
    fn row_for_coins() -> CharacterRecord {
        row(json!([[3, 1, 2], [3, 1, 3], [65, 8474, 4]]))
    }
}

#[cfg(test)]
mod received_writer_source_tests {
    use super::*;
    #[test]
    #[ignore = "actual fd72 shared writer inputs; excludes new mythology which old callers never admit"]
    fn actual_fd72_default_hook_preserves_nonmyth_and_retained_copy_writer() {
        let path = std::env::var("CSHARP_WISDOM_RECEIPTS_JSON").unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
        let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        let rules = crate::wisdom_pillar::pickup::metadata().unwrap()["Items"]
            .as_array()
            .unwrap();
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 773);
        let mut count = 0;
        for case in cases {
            let rule = rules.iter().find(|r| r["Item"] == case["Item"]).unwrap();
            if rule["Rarity"] == 7 && (case["Kind"] == "new" || case["Kind"] == "bad-count") {
                continue;
            }
            let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let items: Vec<(i32, i64, i64)> =
                serde_json::from_value(case["Items"].clone()).unwrap();
            let actual = write_received_items(
                &row,
                row.state().unwrap(),
                &items,
                case["Now"].as_i64().unwrap(),
                |item| {
                    rules
                        .iter()
                        .find(|r| r["Item"].as_i64() == Some(item))
                        .map(|r| r["Durability"].as_u64().unwrap() as u16)
                },
            )
            .unwrap();
            // Internal node writers are encoded by their source caller. The
            // adapter is the same pinned encoder as the durable save paths.
            let actual =
                actual.map(|row| crate::source_state_json::state(&row.state().unwrap()).unwrap());
            assert_eq!(
                actual.as_deref(),
                case["After"].as_str(),
                "original default writer item={} kind={}",
                case["Item"],
                case["Kind"]
            );
            count += 1;
        }
        assert_eq!(count, 703);
        println!(
            "NATIVE_FD72_DEFAULT_RECEIVED_WRITER_PASS cases=703 full-state=true default-hook=true"
        );
    }
}

enum Potion {
    Seen,
    Full,
    Gift {
        row: CharacterRecord,
        slot: i32,
        count: i64,
        new_stack: bool,
    },
}
fn receive_potion(row: &CharacterRecord, now: i64) -> Result<Potion, StoreError> {
    let seen = watched_cutscenes(row)?;
    let state = row.state()?;
    if seen.contains(&38) || state.get("tutorial_finished").and_then(Value::as_bool) == Some(true) {
        return Ok(Potion::Seen);
    }
    let mut items = inventory(&state, now);
    let last = 96 + expansion(&state);
    let available = items.iter().position(|i| {
        i.1 == 8474
            && (1..1000).contains(&i.2)
            && ((3..=8).contains(&i.0) || (65..=last).contains(&i.0))
            && !locked(&state, i.0)
    });
    let (slot, count, new_stack) = if let Some(index) = available {
        items[index].2 += 1;
        (items[index].0, items[index].2, false)
    } else {
        let mut used = items.iter().map(|i| i.0).collect::<BTreeSet<_>>();
        for slot in 3..=last {
            if locked(&state, slot) {
                used.insert(slot);
            }
        }
        let Some(slot) = (3..=8).chain(65..=last).find(|i| !used.contains(i)) else {
            return Ok(Potion::Full);
        };
        items.push((slot, 8474, 1));
        (slot, 1, true)
    };
    let mut next = state;
    let mut seen = seen;
    seen.push(38);
    seen.sort();
    next["watched_cutscenes"] = json!(seen);
    Ok(match received_potion(row, next, &items, now)? {
        Some(row) => Potion::Gift {
            row,
            slot,
            count,
            new_stack,
        },
        None => Potion::Full,
    })
}
fn potion_bag_body(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let raw = inventory(&state, now);
    let gold = state
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0);
    let resurrection = raw
        .iter()
        .filter(|i| i.1 == 1)
        .try_fold(0i64, |sum, i| sum.checked_add(i.2))
        .ok_or_else(invalid)?;
    let mut items = vec![(0, 0, i64::from(gold)), (1, 1, resurrection)];
    let mut bag = raw.into_iter().filter(|i| i.1 != 1).collect::<Vec<_>>();
    bag.sort_by_key(|i| i.0);
    items.extend(bag);
    let mut body = vec![0];
    body.extend((expansion(&state) as u16).to_le_bytes());
    body.extend((items.len() as u16).to_le_bytes());
    for (slot, item, count) in items {
        let mut attributes = [0; 143];
        crate::personal_cargo::apply_slot_seal(&mut attributes, &state, slot);
        if item > 0 {
            let max = crate::repair_catalog::max_durability(item as u32)?;
            if max > 0 {
                let current = crate::personal_cargo::durability_at(&state, slot)
                    .unwrap_or(i32::from(max))
                    .min(i32::from(max)) as u16;
                attributes[1..3].copy_from_slice(&current.to_le_bytes());
            }
        }
        body.extend(
            dof100_wire::InventoryRow153 {
                slot: slot.clamp(0, 65535) as u16,
                template: crate::starter86::client_template(item).clamp(0, i64::from(u32::MAX)) as u32,
                quantity: count.clamp(0, i64::from(u32::MAX)) as u32,
                attributes,
            }
            .encode(),
        );
    }
    NativeCraftView::read(&state)?.project_packet(0, 13, &mut body)?;
    Ok(body)
}
pub fn plan143(
    snapshot: &NativeAccountSnapshot,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
    context: TutorialContext<'_>,
) -> Result<TutorialPlan, StoreError> {
    let mut plan = TutorialPlan {
        globals: snapshot.globals.clone(),
        character: selected.cloned(),
        packets: Vec::new(),
        changed: false,
    };
    // DispatchCoreAsync applies the live selected-character boundary before
    // inspecting any C143 body, including malformed or empty requests.
    if selected.is_some() && !context.current_player {
        plan.packets.push(packet(1, 143, vec![0, 20, 0]));
        return Ok(plan);
    }
    let flag = if body.len() == 6 {
        u32::from_le_bytes(body[1..5].try_into().map_err(|_| invalid())?)
    } else {
        u32::MAX
    };
    let potion = body.len() == 6
        && body[0] == 0
        && body[5] == 1
        && flag == 38
        && context.phase == "Dungeon"
        && context.current_player
        && TUTORIAL_DUNGEONS.contains(&context.dungeon)
        && (context.dungeon != 7115 || context.room == 2);
    if potion && let Some(row) = selected {
        match receive_potion(row, now)? {
            Potion::Seen => plan.packets.push(packet(1, 143, vec![1, 0])),
            Potion::Full => plan.packets.push(packet(1, 143, vec![0, 20, 0])),
            Potion::Gift {
                row,
                slot,
                count,
                new_stack,
            } => {
                let mut ack = POTION_ACK.to_vec();
                ack[2..4].copy_from_slice(&(slot as u16).to_le_bytes());
                plan.packets.push(packet(1, 143, ack));
                if context.dungeon == 7115 {
                    // This particular source path calls GetInventory directly,
                    // not the town's account-fixed-material bag projection.
                    plan.packets
                        .push(packet(0, 13, potion_bag_body(&row, now)?));
                } else {
                    let opcode = if new_stack { 916 } else { 14 };
                    let mut delta = vec![0, 1, 0];
                    let mut core = [0u8; 153];
                    core[..2].copy_from_slice(&(slot as u16).to_le_bytes());
                    core[2..6].copy_from_slice(&8474u32.to_le_bytes());
                    core[6..10].copy_from_slice(&(count as u32).to_le_bytes());
                    delta.extend(core);
                    NativeCraftView::read(&row.state()?)?.project_packet(0, opcode, &mut delta)?;
                    plan.packets.push(packet(0, opcode, delta));
                }
                plan.changed = selected != Some(&row);
                plan.character = Some(row);
            }
        }
        return Ok(plan);
    }
    if body.len() == 6
        && body[5] == 1
        && let Some(row) = selected
    {
        if body[0] == 0 && flag <= 102 {
            let next = mark_seen(row, flag as u8)?;
            plan.changed = next != *row;
            plan.character = Some(next);
        }
        if body[0] == 1 && flag < 16 {
            plan.globals = set_account_flag(&snapshot.globals, &snapshot.account.id, flag as u8)?;
            plan.changed = plan.globals != snapshot.globals;
        }
    }
    plan.packets.push(packet(1, 143, vec![1, 0]));
    Ok(plan)
}
