//! Original CN100 dated-inventory reads. Missing receipts keep legacy stock;
//! filtering never rewrites either the item or its original container stamp.
use dof100_domain::FatigueDay;
use serde::Serialize;
use serde_json::Value;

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
        10318088 | 490016958..=490016966 | 490016969 | 490017043..=490017077 |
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
fn date_ordinal(text: &str) -> Option<i64> {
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
