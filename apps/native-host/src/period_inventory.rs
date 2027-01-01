//! Original CN100 dated-inventory reads. Missing receipts keep legacy stock;
//! filtering never rewrites either the item or its original container stamp.
use crate::store::StoreError;
use dof100_domain::FatigueDay;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const SPIRIT: u16 = 1;
pub const RAID: u16 = 2;
pub const DAILY: u16 = 4;
pub const SPECIAL: u16 = 8;
pub const MONDAY: u16 = 16;
pub const MONTHLY: u16 = 32;
pub const VOUCHER: u16 = 64;
pub const SHARED_STONE: u16 = 128;

/// Separate deletion families, including the complete delegated predicates in
/// DailyShopItem, SpecialWeekly, RaidWeeklyItem and VoucherDays of C# dev.
pub fn classify(item: i64) -> u16 {
    let mut flags = 0;
    if item == 490020105 {
        flags |= SPIRIT;
    }
    if matches!(
        item,
        10306760
            | 10309054
            | 10308560
            | 10309342
            | 10316036
            | 490018323
            | 10316916
            | 490021188
            | 490021190
            | 10306761
            | 490014487
            | 10309055
            | 490014489
            | 10308561
            | 490014488
            | 10309343
            | 490014490
            | 490018324
            | 10316037
            | 10316917
            | 490021189
            | 490021191
    ) {
        flags |= RAID;
    }
    if matches!(item,
        490706432 | 490706433 | 490709073 | 10306646..=10306648 |
        490703078 | 490704555 | 490704554 | 490709062 | 490709061 |
        490708240 | 490706836 | 490007905 | 490007906 | 490007908..=490007911 |
        490018656..=490018660 | 490705571..=490705575 | 490708186..=490708191 |
        490709253..=490709256 | 490709603..=490709606 | 490709248..=490709252 |
        490709601 | 490709602)
    {
        flags |= DAILY;
    }
    if matches!(item,
        490014758 | 10318088 | 490016958..=490016966 | 490016969 | 490017043..=490017077 |
        490023455..=490023459 | 490708185 | 490019787..=490019789 |
        490025678 | 490025679 | 490017521 | 490017512 | 490017513 | 490023466 |
        10310974 | 10311013 | 10311014 | 10311017..=10311027 | 10311029 |
        10311612 | 10312085..=10312101 | 10318001..=10318003 | 10318061 |
        10318063 | 10318064 | 10313049 | 10313050 | 10313950 | 10313951 |
        10314965 | 10314966 | 10315110 | 10315111 | 10319264 | 10319319 |
        10319668 | 10319669 | 490709257 | 490709260)
    {
        flags |= SPECIAL;
    }
    if matches!(item, 490710156..=490710162 | 490710173..=490710177) {
        flags |= MONDAY;
    }
    if matches!(item, 490710134 | 490710136 | 490710138..=490710145 | 490710148..=490710153) {
        flags |= MONTHLY;
    }
    if voucher_days(item) > 0 {
        flags |= VOUCHER;
    }
    if matches!(item, 490024545 | 490022159) {
        flags |= SHARED_STONE;
    }
    flags
}

pub fn voucher_days(item: i64) -> i32 {
    match item {
        10302653 => 2,
        10092885..=10092896 => 7,
        2681922..=2681925
        | 10311015
        | 10311016
        | 10311028
        | 10312082..=10312084
        | 10318058..=10318060
        | 10318062
        | 10319265
        | 10319320 => 1,
        10314843..=10314847 | 10312212 | 10318416 | 10307551 | 490026291 | 490026420 => 7,
        10149044..=10149088 | 10160467..=10160469 | 10162995..=10162998 | 10317368 => 14,
        498000107 | 498000109..=498000112 if crate::starter86::enabled() => 15,
        490708182..=490708184 => 15,
        490710163 | 490019639 | 490019649..=490019654 => 30,
        _ => 0,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct Calendar {
    pub day: String,
    pub thursday: String,
    pub saturday: String,
    pub monday: String,
    pub month: String,
}

pub fn calendar(now: i64) -> Calendar {
    let ordinal = FatigueDay::from_unix_seconds(now).ordinal();
    let day = crate::store::fatigue_day(ordinal);
    Calendar {
        month: day[..6].to_owned(),
        day,
        thursday: crate::store::fatigue_day(ordinal - ordinal.rem_euclid(7)),
        saturday: crate::store::fatigue_day(ordinal - (ordinal + 5).rem_euclid(7)),
        monday: crate::store::fatigue_day(ordinal - (ordinal + 3).rem_euclid(7)),
    }
}

// DateTime.TryParseExact("yyyyMMdd", InvariantCulture, None) accepts Gregorian
// dates only. Unlike the spirit/month readers, these receipts validate dates.
pub(crate) fn date_ordinal(text: &str) -> Option<i64> {
    if text.len() != 8 || !text.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut year = text[..4].parse::<i64>().ok()?;
    let month = text[4..6].parse::<i64>().ok()?;
    let day = text[6..].parse::<i64>().ok()?;
    if year == 0 || !(1..=12).contains(&month) || day < 1 {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if day > last {
        return None;
    }
    year -= i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

fn old_stamp(state: &Value, key: &str, current: &str, weekday: Option<i64>) -> bool {
    state.get(key).and_then(Value::as_str).is_some_and(|stamp| {
        date_ordinal(stamp)
            .is_some_and(|ordinal| weekday.is_none_or(|day| (ordinal + 4).rem_euclid(7) == day))
            && stamp < current
    })
}

fn old_unvalidated(state: &Value, key: &str, current: &str, length: usize) -> bool {
    state
        .get(key)
        .and_then(Value::as_str)
        .is_some_and(|stamp| stamp.encode_utf16().count() == length && stamp < current)
}

fn voucher_expired(state: &Value, slot: i32, item: i64, now: i64) -> bool {
    state
        .get("adventure_item_expiry")
        .and_then(|records| records.get(slot.to_string()))
        .and_then(Value::as_array)
        .filter(|entry| entry.len() == 2)
        .is_some_and(|entry| {
            entry[0].as_i64() == Some(item)
                && entry[1].as_i64().is_some_and(|end| end > 0 && end <= now)
        })
}

/// `slot` is the original container slot. Cargo deadlines use the canonical
/// 131072 offset; container receipts remain independent from bag receipts.
/// GrowthUntil is deliberately handled by the bag's existing separate reader.
pub fn visible(state: &Value, slot: i32, item: i64, cargo: bool, now: i64) -> bool {
    let kind = classify(item);
    if kind == 0 {
        return true;
    }
    let calendar = calendar(now);
    let (spirit, raid, daily, special, monday, monthly) = if cargo {
        (
            "spirit_stone_cargo_week",
            "raid_ticket_cargo_week",
            "pc_room_cargo_day",
            "special_item_cargo_week",
            "monday_shop_cargo_week",
            "cash_item_cargo_month",
        )
    } else {
        (
            "spirit_stone_inventory_week",
            "raid_ticket_inventory_week",
            "pc_room_inventory_day",
            "special_item_inventory_week",
            "monday_shop_inventory_week",
            "cash_item_inventory_month",
        )
    };
    !(kind & SPIRIT != 0 && old_unvalidated(state, spirit, &calendar.thursday, 8)
        || kind & RAID != 0 && old_stamp(state, raid, &calendar.saturday, Some(6))
        || kind & DAILY != 0 && old_stamp(state, daily, &calendar.day, None)
        || kind & SPECIAL != 0 && old_stamp(state, special, &calendar.thursday, Some(4))
        || kind & MONDAY != 0 && old_stamp(state, monday, &calendar.monday, Some(1))
        || kind & MONTHLY != 0 && old_unvalidated(state, monthly, &calendar.month, 6)
        || kind & (VOUCHER | SHARED_STONE) != 0
            && voucher_expired(
                state,
                if cargo {
                    slot.wrapping_add(131072)
                } else {
                    slot
                },
                item,
                now,
            ))
}

/// Tolerant original GetInventory reader, including whole-read numeric errors,
/// effective deadlines and legacy fixed-cube normalization.
pub fn effective_inventory(state: &Value, now: i64) -> Vec<(i32, i64, i64)> {
    fn read(state: &Value, now: i64) -> Option<Vec<(i32, i64, i64)>> {
        let mut result: Vec<(i32, i64, i64)> = Vec::new();
        for raw in state
            .get("inventory")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(raw) = raw.as_array().filter(|r| r.len() >= 3) else {
                continue;
            };
            let slot = if raw[0].is_number() {
                i32::try_from(raw[0].as_i64()?).ok()?
            } else {
                -1
            };
            let item = if raw[1].is_number() {
                raw[1].as_i64()?
            } else {
                0
            };
            let count = if raw[2].is_number() {
                raw[2].as_i64()?
            } else {
                0
            };
            if (slot < 3 && !(slot == 1 && item == 1))
                || item <= 0
                || count <= 0
                || !crate::period_inventory::visible(state, slot, item, false, now)
                || item >= 100000000 && crate::craft::growth_expired(state, slot, item, now)
            {
                continue;
            }
            let slot = match item {
                10100115 => 369,
                10100116 => 370,
                10099773 => 371,
                10099774 => 372,
                10099775 => 373,
                10158124 => 374,
                _ => slot,
            };
            if slot >= 369
                && matches!(
                    item,
                    10100115 | 10100116 | 10099773 | 10099774 | 10099775 | 10158124
                )
                && let Some(prior) = result.iter_mut().find(|r| r.0 == slot && r.1 == item)
            {
                prior.2 = prior.2.wrapping_add(count).min(i64::from(i32::MAX));
                continue;
            }
            result.push((slot, item, count));
        }
        Some(result)
    }
    read(state, now).unwrap_or_default()
}

fn lesson_tool(state: &Value, next: &mut Value, items: &[(i32, i64, i64)]) {
    let Some(job) = state.get("expert_job").and_then(Value::as_object) else {
        return;
    };
    let Some(slot) = job
        .get("lesson_tool_slot")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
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
    let Some(before) = state.get("inventory").and_then(Value::as_array) else {
        return;
    };
    let current_job = next["expert_job"].as_object_mut().expect("cloned object");
    current_job.remove("lesson_tool_slot");
    let old = before
        .iter()
        .filter_map(|line| {
            let line = line.as_array().filter(|line| line.len() >= 3)?;
            if line[1].as_i64() != Some(tool) || line[2].as_i64() != Some(1) {
                return None;
            }
            line[0].as_i64().and_then(|v| i32::try_from(v).ok())
        })
        .collect::<BTreeSet<_>>();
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
    let destinations = current
        .iter()
        .filter(|slot| !old.contains(*slot))
        .copied()
        .collect::<Vec<_>>();
    if destinations.len() == 1 {
        current_job.insert("lesson_tool_slot".to_owned(), json!(destinations[0]));
    }
}

/// The original WithInventory write after removals from its current effective
/// bag. Each output row must retain an existing slot/template with a positive,
/// nonincreasing count. Additions, replacements and moves need their own writer:
/// they can run StampNewVouchers or reset a newly received shared stone's date.
/// Count multisets permit existing duplicate legacy rows without merging them
/// or adding another occurrence at an already occupied slot.
/// As in WithInventory, a malformed spent-expiry array encountered at a retained
/// slot rolls back this entire local write, including inventory and new stamps.
pub fn write_remaining_inventory(
    state: &Value,
    items: &[(i32, i64, i64)],
    now: i64,
) -> Result<Value, StoreError> {
    if !state.is_object() && !state.is_null() {
        return Ok(state.clone());
    }
    let before = if items.is_empty() {
        Vec::new()
    } else {
        crate::inventory::rows_at(state, now)?
    };
    let mut original = BTreeMap::<(i32, i64), Vec<i64>>::new();
    for &(slot, item, count) in &before {
        original.entry((slot, item)).or_default().push(count);
    }
    let mut remaining = BTreeMap::<(i32, i64), Vec<i64>>::new();
    for &(slot, item, count) in items {
        if count <= 0 {
            return Err(StoreError::InvalidRecord);
        }
        remaining.entry((slot, item)).or_default().push(count);
    }
    for (key, counts) in &mut remaining {
        let Some(old) = original.get_mut(key) else {
            return Err(StoreError::InvalidRecord);
        };
        counts.sort_by(|a, b| b.cmp(a));
        old.sort_by(|a, b| b.cmp(a));
        if counts.len() > old.len() || counts.iter().zip(old).any(|(count, prior)| *count > *prior)
        {
            return Err(StoreError::InvalidRecord);
        }
    }
    write_effective_inventory(state, items, now)
}

/// Spend exactly one revival coin using the source aggregation and canonical
/// slot-one rewrite. Expiry-record failures preserve the entire original state.
/// This entry point allows only this specific source transformation.
pub fn write_revival_inventory(state: &Value, now: i64) -> Result<Value, StoreError> {
    let mut items = effective_inventory(state, now);
    let coins = items
        .iter()
        .filter(|i| i.1 == 1)
        .try_fold(0_i64, |sum, i| {
            sum.checked_add(i.2).ok_or(StoreError::InvalidRecord)
        })?;
    if coins <= 0 {
        return Err(StoreError::InvalidRecord);
    }
    items.retain(|i| i.1 != 1);
    if coins > 1 {
        items.push((1, 1, coins - 1));
    }
    write_effective_inventory(state, &items, now)
}

/// Original NormalizeDenseOre's single-template move/merge. `None` means its
/// early return never called CommitCharacterState. `Some`, including an exact
/// original value after WithInventory's catch, requires that commit hook.
pub fn plan_dense_ore_inventory(state: &Value, now: i64) -> Result<Option<Value>, StoreError> {
    const ORE: i64 = 490023247;
    let mut items = effective_inventory(state, now);
    if !items
        .iter()
        .any(|i| i.1 == ORE && !(121..=176).contains(&i.0))
    {
        return Ok(None);
    }
    let amount = items
        .iter()
        .filter(|i| i.1 == ORE)
        .try_fold(0_i64, |sum, i| {
            sum.checked_add(i.2).ok_or(StoreError::InvalidRecord)
        })?;
    if amount > i64::from(i32::MAX) {
        return Ok(None);
    }
    let slot = items
        .iter()
        .find(|i| i.1 == ORE && (121..=176).contains(&i.0))
        .map(|i| i.0)
        .or_else(|| {
            let stage = state
                .get("inventory_expansion_stage")
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(0)
                .clamp(0, 3);
            (121..=(152 + stage * 8).min(176))
                .find(|slot| !items.iter().any(|entry| entry.0 == *slot))
        });
    let Some(slot) = slot else {
        return Ok(None);
    };
    items.retain(|i| i.1 != ORE);
    items.push((slot, ORE, amount));
    write_effective_inventory(state, &items, now).map(Some)
}

/// Original selection-time repair of earned quest 6404's two-item receipt.
/// This dedicated addition has no deadline-creating family and shares only the
/// original WithInventory post-write hooks with the removal-only entry point.
pub fn plan_guide_reward_inventory(state: &Value, now: i64) -> Result<Option<Value>, StoreError> {
    if !crate::quests::ids(state, "completed_quests")?.contains(&6404) {
        return Ok(None);
    }
    let receipt = match state.get("quest_reward_receipts") {
        None | Some(Value::Null) => None,
        Some(Value::Object(receipts)) => receipts.get("6404"),
        _ => return Err(StoreError::InvalidRecord),
    };
    if let Some(value) = receipt.filter(|v| !v.is_null())
        && value.as_bool().ok_or(StoreError::InvalidRecord)?
    {
        return Ok(None);
    }
    const REWARD: i64 = 490014161;
    let mut items = effective_inventory(state, now);
    if let Some(existing) = items.iter_mut().find(|i| i.1 == REWARD) {
        existing.2 = existing.2.checked_add(2).ok_or(StoreError::InvalidRecord)?;
    } else {
        let slot = (3..=8)
            .chain(65..=120)
            .find(|slot| !items.iter().any(|i| i.0 == *slot));
        let Some(slot) = slot else {
            return Ok(None);
        };
        items.push((slot, REWARD, 2));
    }
    let mut next = write_effective_inventory(state, &items, now)?;
    if !next
        .get("quest_reward_receipts")
        .is_some_and(Value::is_object)
    {
        next["quest_reward_receipts"] = json!({});
    }
    next["quest_reward_receipts"]["6404"] = json!(true);
    Ok(Some(next))
}

pub(crate) fn write_effective_inventory(
    state: &Value,
    items: &[(i32, i64, i64)],
    now: i64,
) -> Result<Value, StoreError> {
    if !state.is_object() && !state.is_null() {
        return Ok(state.clone());
    }
    let mut next = if state.is_null() {
        json!({})
    } else {
        state.clone()
    };
    // Existing effective rows contain the same raw slot/template and are not
    // expired. Thus neither pre-write deadline creation branch is eligible.
    lesson_tool(state, &mut next, items);
    let mut ordered = items.to_vec();
    ordered.sort_by_key(|i| i.0);
    next["inventory"] = json!(
        ordered
            .iter()
            .map(|i| [i64::from(i.0), i.1, i.2])
            .collect::<Vec<_>>()
    );
    let calendar = calendar(now);
    for (flag, key, stamp) in [
        (
            SPIRIT,
            "spirit_stone_inventory_week",
            calendar.thursday.as_str(),
        ),
        (
            RAID,
            "raid_ticket_inventory_week",
            calendar.saturday.as_str(),
        ),
        (DAILY, "pc_room_inventory_day", calendar.day.as_str()),
        (
            SPECIAL,
            "special_item_inventory_week",
            calendar.thursday.as_str(),
        ),
        (
            MONDAY,
            "monday_shop_inventory_week",
            calendar.monday.as_str(),
        ),
        (
            MONTHLY,
            "cash_item_inventory_month",
            calendar.month.as_str(),
        ),
    ] {
        if items.iter().any(|i| classify(i.1) & flag != 0) {
            next[key] = json!(stamp);
        } else {
            next.as_object_mut().expect("object").remove(key);
        }
    }
    if let Some(records) = next
        .get_mut("adventure_item_expiry")
        .and_then(Value::as_object_mut)
    {
        let mut spent = Vec::new();
        for (key, record) in records.iter() {
            let Ok(slot) = key.trim().parse::<i32>() else {
                continue;
            };
            if slot >= 131072 {
                continue;
            }
            let Some(record) = record.as_array() else {
                continue;
            };
            let remaining = items.iter().filter(|i| i.0 == slot).collect::<Vec<_>>();
            if remaining.is_empty() {
                spent.push(key.clone());
                continue;
            }
            // The source evaluates record[0].GetValue<long>() only after its
            // slot matches. Missing/non-integer first cells throw and the outer
            // WithInventory catch returns its original state, not a partial edit.
            let Some(item) = record.first().and_then(Value::as_i64) else {
                return Ok(state.clone());
            };
            if !remaining.iter().any(|i| i.1 == item) {
                spent.push(key.clone());
            }
        }
        for key in spent {
            records.remove(&key);
        }
        if records.is_empty() {
            next.as_object_mut()
                .expect("object")
                .remove("adventure_item_expiry");
        }
    }
    Ok(next)
}
