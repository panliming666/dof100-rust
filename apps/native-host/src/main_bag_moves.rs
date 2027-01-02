//! Native C19 main-bag movement for verified ordinary stack templates and
//! the original two-day prototype, plus a verified ordinary equipment group.
//! Worn slots, other complex gear and shared/fixed pools retain separate routes.
use crate::{
    personal_cargo::PersonalMoveResult,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const PROTOTYPE: i64 = 10302653;
// Exactly the source's ordinary tutorial/Elvengard restoration stacks.
// A bag move does not consume a potion, apply effects or redirect ownership.
fn ordinary_recovery(item: i64) -> bool {
    matches!(item, 8474 | 1107 | 1113)
}
// Fixed-source permanent Remy and four ordinary alchemy products are
// already-held consumables for positional C19 only. Other routes are unchanged.
fn ordinary_recovery_move(item: i64) -> bool {
    ordinary_recovery(item) || matches!(item, 8 | 2660671 | 1110 | 1111 | 1116 | 1117)
}
// Existing ordinary standalone cargo tools are positional stacks only;
// their use/eligibility remains in the independent C44 handler.
fn ordinary_custody_stack(item: i64) -> bool {
    ordinary_recovery_move(item)
        || matches!(item, 110 | 68)
        || (item == 51 && crate::starter86::enabled())
}
fn plain_range(item: i64) -> Option<i32> {
    match item {
        1065 | 6002 | 6004 | PROTOTYPE => Some(65),
        _ if ordinary_custody_stack(item) => Some(65),
        3027 | 3028 | 3030 | 3142 | 3151 | 3156 | 10002610 | 10002617 => Some(121),
        3610 | 3619 => Some(233),
        _ => crate::plain_material_catalog::lookup(item).map(|entry| entry.start),
    }
}
// Source-confirmed ordinary armor only. Specialized/unknown equipment
// remains outside this position and instance-attribute path.
pub(crate) fn ordinary_gear(item: i64) -> bool {
    crate::ordinary_armor_catalog::lookup(item).is_some() || growth_gear(item)
}
// Cross-check both the free-binding C# catalog and the Rust equipment slot.
// Special, bound and time-limited items keep their independent routes.
pub(crate) fn growth_gear(item: i64) -> bool {
    crate::campaign86::k_profile()
        && u32::try_from(item)
            .is_ok_and(|id| crate::game::item_categories::custody_contains("gear", id))
        && matches!(
            crate::skill_switch_projection::SkillSwitchCatalog::pinned()
                .ok()
                .and_then(|c| c.known_equipment_rule(item)),
            Some([11..=16 | 21..=23, _, 9, 64, 0])
        )
}
// Only the original individually held, nonrepairable title is admitted
// to the two ordinary custody paths. Keep the worn and shared catalogs intact.
pub(crate) fn bare_title(item: i64) -> bool {
    item == 400330062
}
// The original native charm definitions are individually held durable
// bag objects, not ordinary worn equipment. Keep the existing wear/shared
// classifier unchanged; the exact fixed-source set is custody-only.
pub(crate) const DURABLE_CHARM_IDS: [i64; 13] = [
    400360007, 400360011, 400360012, 400360018, 400360019, 400360020, 400360021, 400360022,
    400360023, 400360024, 400360025, 400360026, 400360027,
];
pub(crate) fn durable_charm(item: i64) -> bool {
    DURABLE_CHARM_IDS.contains(&item) || (item == 498100002 && crate::starter86::enabled())
}
fn bag_instance(item: i64) -> bool {
    ordinary_gear(item)
        || bare_title(item)
        || durable_charm(item)
        || crate::ordinary_gear_wear::staged_instance(item)
}
fn merge_material(item: i64) -> bool {
    // Source account-cargo policy has [free] for these six material templates.
    // 3610/3619 have no free/account binding and must not redirect.
    matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156)
        || crate::plain_material_catalog::lookup(item).is_some()
}
type ItemStack = (i32, i64, i64);
fn allowed_bag(state: &Value, item: i64, slot: i32) -> bool {
    let range = if bag_instance(item) {
        Some(9)
    } else {
        plain_range(item)
    };
    let Some(start) = range else {
        return false;
    };
    ((start..=start + 31 + crate::tutorial_flags::expansion(state)).contains(&slot)
        || (matches!(start, 9 | 65) && (3..=8).contains(&slot)))
        && !crate::tutorial_flags::locked(state, slot)
}
fn exact_triple(state: &Value, cargo: bool, stack: ItemStack) -> bool {
    let name = if cargo {
        "personal_cargo_items"
    } else {
        "inventory"
    };
    let Some(rows) = state[name].as_array() else {
        return false;
    };
    let mut found = 0;
    for r in rows {
        let Some(a) = r.as_array() else {
            continue;
        };
        if a.first().and_then(Value::as_i64) != Some(i64::from(stack.0)) {
            continue;
        }
        if a.len() != 3 || a[1].as_i64() != Some(stack.1) || a[2].as_i64() != Some(stack.2) {
            return false;
        }
        found += 1;
    }
    found == 1
}
// A quantity, cooldown or quest counter equal to a slot number is not a
// reference to that slot. Growth positions use explicit indexed maps. Keep
// rejecting opaque slot/bag metadata and malformed or aliased positions.
pub(crate) fn growth_slot_evidence(state: &Value, key: i32) -> bool {
    has_slot_evidence(state, key, true)
}
fn slot_evidence(state: &Value, key: i32) -> bool {
    has_slot_evidence(state, key, crate::campaign86::k_profile())
}
// A number in another subsystem is not a bag reference. Recognize the
// independent records here so bag moves, sorting, cargo and use agree.
// Unknown fields/extended records still go through the opaque-link check.
fn independent_growth_record(name: &str, value: &Value) -> bool {
    fn loot(rows: &Value) -> bool {
        rows.as_array().is_some_and(|rows| {
            rows.iter().all(|r| {
                r.as_object().is_some_and(|m| m.len() == 5)
                    && ["kind", "card", "item", "count", "flags"]
                        .iter()
                        .all(|k| r[*k].is_u64())
            })
        })
    }
    let Some(fields) = value.as_object() else {
        return false;
    };
    match name {
        "last_public_town" => {
            fields.len() == 5
                && ["Town", "Area", "X", "Y", "Dir"]
                    .iter()
                    .all(|k| value[*k].is_i64())
        }
        "worn_clone_visuals" => fields.iter().all(|(part, pair)| {
            part.parse::<u8>().is_ok_and(|n| n <= 10)
                && pair
                    .as_array()
                    .is_some_and(|a| a.len() == 2 && a.iter().all(Value::is_u64))
        }),
        "skin_choices_cn" => fields.iter().all(|(kind, ids)| {
            matches!(kind.as_str(), "0" | "1" | "2" | "3" | "4")
                && ids.as_array().is_some_and(|a| a.iter().all(Value::is_i64))
        }),
        "growth_skin_vouchers" => fields
            .iter()
            .all(|(id, end)| id.parse::<u32>().is_ok() && end.is_u64()),
        "avatar_locks" | "npc_quest_ready" | "wisdom_map_ready" | "story_map_ready" => fields
            .iter()
            .all(|(id, flag)| id.parse::<u32>().is_ok() && flag.is_boolean()),
        "anton86_round" | "luke90_round" => fields.iter().all(|(key, v)| match key.as_str() {
            "stage" | "cards_phase" => v.is_u64(),
            "receipt" => <[u8; 16] as serde::Deserialize>::deserialize(v).is_ok(),
            "draws" if name == "luke90_round" => v.is_u64(),
            "draws" => <[[[usize; 2]; 2]; 2] as serde::Deserialize>::deserialize(v).is_ok(),
            "cards" => loot(v),
            _ => false,
        }),
        "annihilation_anton_reward" => {
            fields.len() == 2 && value["entry"].is_u64() && loot(&value["grants"])
        }
        _ => false,
    }
}

fn has_slot_evidence(state: &Value, key: i32, growth: bool) -> bool {
    fn same(text: &str, key: i32) -> bool {
        !text.is_empty()
            && text.bytes().all(|b| b.is_ascii_digit())
            && text.parse::<i32>().ok() == Some(key)
    }
    fn nested(value: &Value, key: i32) -> bool {
        match value {
            Value::Object(map) => map.iter().any(|(k, v)| same(k, key) || nested(v, key)),
            Value::Array(rows) => rows.iter().any(|r| nested(r, key)),
            _ => {
                value.as_i64() == Some(i64::from(key))
                    || value.as_str().is_some_and(|s| same(s, key))
            }
        }
    }
    state.as_object().is_none_or(|root| {
        root.iter().any(|(name, value)| {
            if growth && !value.is_null() {
                match name.as_str() {
                    "unsealed"
                    | "durability"
                    | "equipment_craft"
                    | "change_ability"
                    | "adventure_item_expiry"
                    | "equipment_lock"
                    | "sort_lock"
                    | "inventory_locks" => {
                        return value.as_object().is_none_or(|map| {
                            map.keys().any(|k| {
                                k.parse::<i32>()
                                    .ok()
                                    .is_none_or(|n| n < 0 || n.to_string() != *k || n == key)
                            })
                        });
                    }
                    "quest_clear_counts" | "epic_hunt_counts"
                        if value.as_object().is_some_and(|m| {
                            m.iter()
                                .all(|(k, v)| k.parse::<u32>().is_ok() && v.is_u64())
                        }) =>
                    {
                        return false;
                    }
                    "watched_cutscenes"
                        if value
                            .as_array()
                            .is_some_and(|a| a.iter().all(Value::is_u64)) =>
                    {
                        return false;
                    }
                    "ex_equip_slot_stat"
                    | "pet_inventory_locks"
                    | "pet_locks"
                    | "medal_inventory"
                    | "worn_talisman"
                    | "jade_inventory"
                    | "avatar_dyes"
                    | "skill_commands" => return false,
                    _ if name.contains("unknown_slot")
                        || name.ends_with("_slot_metadata")
                        || name.ends_with("_slot_attributes") =>
                    {
                        return true;
                    }
                    _ if independent_growth_record(name, value) => return false,
                    _ => (),
                }
            }
            // Worn avatars use their own positions. The third field of a
            // newcomer avatar is 15 days, not a link to the pants slot.
            // Keep opaque or extended records subject to the normal guard.
            if name == "worn_avatars"
                && value.as_array().is_some_and(|rows| {
                    rows.iter().all(|raw| {
                        raw.as_array()
                            .is_some_and(|r| r.len() == 5 && r.iter().all(|n| n.as_i64().is_some()))
                    }) && crate::avatar_inventory::read_worn(state).len() == rows.len()
                })
            {
                return false;
            }
            // C495/N426 stores read notice IDs. These can equal bag positions
            // or internal worn slots without referencing either inventory.
            if name == "inform_notice_2nd"
                && value
                    .as_array()
                    .is_some_and(|ids| ids.iter().all(|id| id.as_u64().is_some_and(|n| n < 255)))
            {
                return false;
            }
            !matches!(
                name.as_str(),
                "inventory"
                    | "personal_cargo_items"
                    | "skills"
                    | "equipment"
                    | "avatar_inventory"
                    | "talisman_inventory"
                    | "pet_inventory"
                    | "accepted_quests"
                    | "completed_quests"
                    // Achievement counters include ordinary numbers such as
                    // 11 clears. They never refer to inventory positions.
                    | "title_actions"
            ) && (same(name, key) || (value.is_array() || value.is_object()) && nested(value, key))
        })
    })
}
fn unmapped(state: &Value, cargo: bool) -> bool {
    state.as_object().is_none_or(|root| {
        root.keys().any(|name| {
            if matches!(
                name.as_str(),
                "inventory"
                    | "inventory_expansion_stage"
                    | "inventory_locks"
                    | "personal_cargo_items"
                    | "personal_cargo_expansion_stage"
                    | "avatar_inventory"
                    | "talisman_inventory"
                    | "pet_inventory"
            ) || crate::account_cargo::stamp_fields().contains(&name.as_str())
            {
                return false;
            }
            let name = name.to_ascii_lowercase();
            name.contains("unknown_slot")
                || name.ends_with("_slot_metadata")
                || (cargo && name.contains("personal_cargo"))
                || (!cargo && (name.starts_with("inventory_") || name.starts_with("bag_")))
        })
    })
}
pub(crate) fn ordinary_recovery_consumption_safe(state: &Value, stack: ItemStack) -> bool {
    // Existing group-2/ordinary alchemy supplies, source gold-shop skewer,
    // Seria and exact level-gold fallback consumables are admitted when
    // held; no additional move, warehouse, or mailbox catalog is expanded.
    let held_only = matches!(stack.1, 8 | 2660671 | 1110 | 1111 | 1116 | 1117 | 10305900)
        || u32::try_from(stack.1).is_ok_and(|item| {
            crate::ordinary_recovery::seria_plain(item)
                || crate::ordinary_recovery::level_gold_plain(item)
                || crate::ordinary_recovery::jar_recovery(item)
        });
    let allowed = if held_only {
        ((3..=8).contains(&stack.0)
            || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&stack.0))
            && !crate::tutorial_flags::locked(state, stack.0)
    } else {
        allowed_bag(state, stack.1, stack.0)
    };
    // This finite original Gold-shop stack limit applies only to use;
    // do not widen the ordinary custody/move/merge catalogs.
    let cap = if matches!(stack.1, 10305900 | 490703929) {
        1000
    } else {
        stack_cap(stack.1)
    };
    (ordinary_recovery(stack.1) || held_only)
        && crate::period_inventory::classify(stack.1) == 0
        && stack.2 > 0
        && stack.2 <= cap
        && allowed
        && exact_triple(state, false, stack)
        && !unmapped(state, false)
        && !slot_evidence(state, stack.0)
}
fn merge_safe(state: &Value, cargo: bool, stack: ItemStack) -> bool {
    let key = if cargo { 131072 + stack.0 } else { stack.0 };
    merge_material(stack.1)
        && stack.2 > 0
        && stack.2 <= stack_cap(stack.1)
        && (cargo || allowed_bag(state, stack.1, stack.0))
        && !unmapped(state, cargo)
        && !crate::tutorial_flags::locked(state, key)
        && exact_triple(state, cargo, stack)
        && !slot_evidence(state, key)
}

#[derive(Clone, Copy)]
pub struct BagRequest {
    source: u16,
    first: u32,
    target: u16,
    second: u32,
    count: u32,
}
pub fn parse_request(body: &[u8]) -> Option<BagRequest> {
    if body.len() != 28 || body[0] != 0 || body[11] != 0 {
        return None;
    }
    Some(BagRequest {
        source: u16::from_le_bytes(body[1..3].try_into().ok()?),
        first: u32::from_le_bytes(body[3..7].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
        target: u16::from_le_bytes(body[12..14].try_into().ok()?),
        second: u32::from_le_bytes(body[14..18].try_into().ok()?),
    })
}
fn code(v: u32) -> i64 {
    if v == u32::MAX { 0 } else { i64::from(v) }
}
fn supported(item: i64) -> bool {
    item == 0 || plain_range(item).is_some() || bag_instance(item)
}

// Growth C19 also carries previously issued starter boxes and jar rewards.
// The occupied slot alone is not evidence that an item is a consumable.
fn growth_supply(stack: ItemStack, state: &Value, now: i64, range: (i32, i32)) -> bool {
    let (slot, item, count) = stack;
    let key = slot.to_string();
    if !crate::bag_protection::category_position_open(state, slot as u16, range)
        || [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ]
        .iter()
        .any(|name| {
            state
                .get(*name)
                .filter(|v| !v.is_null())
                .is_some_and(|v| v.as_object().is_none_or(|map| map.contains_key(&key)))
        })
    {
        return false;
    }
    let expiry = &state["adventure_item_expiry"][&key];
    if item == 0 {
        return expiry.is_null();
    }
    if count <= 0
        || (range.0 == 121 && growth_stack(item).is_none() && plain_range(item) != Some(121))
        || bag_instance(item)
        || !matches!(
            crate::bag_protection::known_category(item),
            Ok(Some(category)) if category == range
        )
        || count > growth_cap(item)
    {
        return false;
    }
    match crate::period_inventory::classify(item) {
        0 => expiry.is_null(),
        crate::period_inventory::VOUCHER => {
            count == 1
                && expiry.as_array().is_some_and(|v| {
                    v.len() == 2
                        && v[0].as_i64() == Some(item)
                        && v[1].as_i64().is_some_and(|end| end > now)
                })
        }
        _ => false,
    }
}

// These plain materials and jar stacks have no per-copy attributes.
// Capacity follows the C# StackCapacity fallback for unbounded materials.
pub(crate) fn growth_stack(item: i64) -> Option<(i32, i64)> {
    if !crate::campaign86::k_profile() {
        return None;
    }
    match item {
        // Collection currency and letter follow the material limits in collection95.
        490986800 => Some((121, 1_000_000)),
        72683718 | 3330 | 10007367 | 10158964 | 3171 | 3326 => Some((121, i64::from(i32::MAX))),
        crate::classic_jar::JAR => Some((65, i64::from(i32::MAX))),
        51 | 1143..=1147 | 1198 => Some((65, 1)),
        2681762 => Some((121, 1_000_000_000)),
        5050520 | 10007850 | 897 | 490025786 | 490710318 | 490025682 => {
            Some((65, i64::from(i32::MAX)))
        }
        _ if u32::try_from(item)
            .is_ok_and(|id| crate::game::item_categories::custody_contains("supplies", id)) =>
        {
            Some((65, i64::from(i32::MAX)))
        }
        _ => Some((
            crate::classic_jar::reward_start(item)?,
            crate::classic_jar::stack_cap(item)?,
        )),
    }
}

fn growth_cap(item: i64) -> i64 {
    if crate::starter86::is_box(item) || matches!(item, 498000001..=498000008) {
        1
    } else {
        growth_stack(item).map_or_else(|| stack_cap(item), |(_, cap)| cap)
    }
}

fn stack_cap(item: i64) -> i64 {
    match item {
        PROTOTYPE | 51 => 1,
        // Verified source wedding materials: a finite stack limit, non-plain
        // binding; count-zero drag retains a swap rather than merging.
        10002610 | 10002617 => 1000,
        _ => crate::plain_material_catalog::lookup(item)
            .map_or(i64::from(i32::MAX), |entry| entry.capacity),
    }
}

// Source quest-reward category 2 (consumable throw), retained as a plain
// existing holding only. This does not admit perfume to move/merge/cargo or
// consumption catalogs and never writes an item.
pub(crate) fn ordinary_perfume_holding_safe(state: &Value, stack: ItemStack) -> bool {
    let item = i64::from(dof100_domain::native_alice_perfume_rule::ALICE_PERFUME);
    stack.1 == item
        && ((3..=8).contains(&stack.0)
            || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&stack.0))
        && !crate::tutorial_flags::locked(state, stack.0)
        && crate::period_inventory::classify(item) == 0
        && stack.2 > 0
        && stack.2 <= stack_cap(item)
        && exact_triple(state, false, stack)
        && !unmapped(state, false)
        && !slot_evidence(state, stack.0)
}

fn move_dates(
    state: &Value,
    next: &mut Value,
    first: i32,
    second: i32,
    legacy_split: bool,
) -> bool {
    const KEY: &str = "adventure_item_expiry";
    if state.get(KEY).is_none() && next.get(KEY).is_none() {
        return true;
    }
    let first = first.to_string();
    let second = second.to_string();
    let a = state
        .get(KEY)
        .and_then(|v| v.get(&first))
        .filter(|v| !v.is_null())
        .cloned();
    let b = state
        .get(KEY)
        .and_then(|v| v.get(&second))
        .filter(|v| !v.is_null())
        .cloned();
    if next.get(KEY).is_none_or(Value::is_null) {
        next[KEY] = json!({});
    }
    let Some(map) = next[KEY].as_object_mut() else {
        return false;
    };
    // JsonObject.Remove keeps surviving insertion order. Reconstruct
    // unaffected records in their original order even if the generic
    // effective-inventory writer removed an expired bag key by swap.
    let mut ordered = serde_json::Map::new();
    if let Some(original) = state.get(KEY).and_then(Value::as_object) {
        for key in original.keys() {
            if key != &first
                && key != &second
                && let Some(value) = map.get(key)
            {
                ordered.insert(key.clone(), value.clone());
            }
        }
    }
    for (key, value) in map.iter() {
        if key != &first && key != &second && !ordered.contains_key(key) {
            ordered.insert(key.clone(), value.clone());
        }
    }
    *map = ordered;
    if let Some(a) = &a {
        map.insert(second, a.clone());
    }
    if let Some(b) = b {
        map.insert(first.clone(), b);
    }
    // The source's legacy split exception follows the two-position swap.
    // Both visible copies retain the original, never an invented deadline.
    if legacy_split
        && let Some(a) = a
        && a.as_array().is_some_and(|v| {
            v.len() == 2
                && v[0].as_i64() == Some(PROTOTYPE)
                && v[1].as_i64().is_some_and(|end| end > 0)
        })
    {
        map.insert(first, a);
    }
    if map.is_empty() {
        next.as_object_mut()
            .expect("object")
            .retain(|key, _| key != KEY);
    }
    true
}

enum Plan {
    Reject(bool),
    Unsupported,
    Changed {
        character: CharacterRecord,
        move_value: u32,
        merged: bool,
    },
}
pub(crate) fn gear_positions_known(state: &Value, slots: &[i32]) -> bool {
    // Other position-indexed records are deliberately not interpreted.
    let mut opaque = state.clone();
    let Some(root) = opaque.as_object_mut() else {
        return false;
    };
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
        "skill_switch_cn",
        "inventory_locks",
        "equipment_lock",
        "sort_lock",
    ] {
        root.shift_remove(name);
    }
    !unmapped(state, false) && slots.iter().all(|&slot| !slot_evidence(&opaque, slot))
}
// Bare-title movement deliberately excludes all positional metadata, including
// legacy aliases and registrations. Do not reinterpret a malformed attribute map.
pub(crate) fn bare_title_positions_clean(state: &Value, keys: &[i32]) -> bool {
    if unmapped(state, false)
        || unmapped(state, true)
        || state.get("skill_switch_cn").is_some()
        || keys.iter().any(|&key| slot_evidence(state, key))
    {
        return false;
    }
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
        "inventory_locks",
        "equipment_lock",
        "sort_lock",
    ] {
        if let Some(value) = state.get(name).filter(|v| !v.is_null()) {
            let Some(map) = value.as_object() else {
                return false;
            };
            if map.keys().any(|k| {
                k.parse::<i32>()
                    .ok()
                    .is_none_or(|n| n < 0 || n.to_string() != *k || keys.contains(&n))
            }) {
                return false;
            }
        }
    }
    true
}
// Compare every nonmoved raw row and the original unrelated root fields.
// A hidden expired or malformed unrelated row is not normalized by this path.
pub(crate) fn bare_title_unchanged(
    state: &Value,
    next: &Value,
    bag_slots: &[i32],
    cargo_slots: &[i32],
) -> bool {
    let mut before = state.clone();
    let mut after = next.clone();
    let (Some(a), Some(b)) = (before.as_object_mut(), after.as_object_mut()) else {
        return false;
    };
    for (name, slots) in [
        ("inventory", bag_slots),
        ("personal_cargo_items", cargo_slots),
    ] {
        if slots.is_empty() {
            continue;
        }
        let unaffected = |raw: Option<Value>| -> Option<Vec<Value>> {
            let Some(raw) = raw.filter(|v| !v.is_null()) else {
                return Some(Vec::new());
            };
            let mut result = Vec::new();
            for row in raw.as_array()? {
                let slot = i32::try_from(row.get(0)?.as_i64()?).ok()?;
                if !slots.contains(&slot) {
                    result.push(row.clone());
                }
            }
            result.sort_by_key(|r| r[0].as_i64());
            Some(result)
        };
        let left = unaffected(a.shift_remove(name));
        let right = unaffected(b.shift_remove(name));
        if left.is_none() || left != right {
            return false;
        }
    }
    before == after
}
// The fixed source gives these individual instances a maximum durability
// of 100. Only an original canonical value in 0..=100 (including zero) or
// an absent value is admitted. An absent value remains implicit maximum.
// Never interpret an alias or an unrelated malformed map as a new value.
pub(crate) fn durable_charm_positions_clean(state: &Value, positions: &[(i32, i64)]) -> bool {
    let keys = positions.iter().map(|p| p.0).collect::<Vec<_>>();
    let mut neutral = state.clone();
    let Some(root) = neutral.as_object_mut() else {
        return false;
    };
    root.shift_remove("durability");
    if !bare_title_positions_clean(&neutral, &keys)
        || positions.iter().any(|&(_, item)| {
            item != 0
                && (!durable_charm(item)
                    || crate::repair_catalog::max_durability(item as u32).ok() != Some(100))
        })
    {
        return false;
    }
    let Some(value) = state.get("durability").filter(|v| !v.is_null()) else {
        return true;
    };
    let Some(values) = value.as_object() else {
        return false;
    };
    if values.iter().any(|(key, value)| {
        key.parse::<i32>()
            .ok()
            .is_none_or(|slot| slot < 0 || slot.to_string() != *key)
            || value
                .as_i64()
                .is_none_or(|current| !(0..=i64::from(i32::MAX)).contains(&current))
    }) {
        return false;
    }
    positions
        .iter()
        .all(|&(key, item)| match values.get(&key.to_string()) {
            None => true,
            Some(value) => item > 0 && value.as_i64().is_some_and(|v| (0..=100).contains(&v)),
        })
}

// Verify the source's original position mapping without creating or repairing
// a value. All other durability records retain their original values, and
// all other raw rows/noninventory fields must be unchanged.
pub(crate) fn durable_charm_unchanged(
    state: &Value,
    next: &Value,
    bag_slots: &[i32],
    cargo_slots: &[i32],
    mapping: &[(i32, i32)],
) -> bool {
    let mut expected = state.clone();
    if let Some(value) = expected.get_mut("durability").filter(|v| !v.is_null()) {
        let Some(map) = value.as_object_mut() else {
            return false;
        };
        let moved = mapping
            .iter()
            .map(|&(from, to)| (to, map.shift_remove(&from.to_string())))
            .collect::<Vec<_>>();
        for (to, value) in moved {
            if let Some(value) = value {
                map.insert(to.to_string(), value);
            }
        }
    }
    if expected.get("durability") != next.get("durability") {
        return false;
    }
    let mut before = state.clone();
    let mut after = next.clone();
    let (Some(a), Some(b)) = (before.as_object_mut(), after.as_object_mut()) else {
        return false;
    };
    a.shift_remove("durability");
    b.shift_remove("durability");
    bare_title_unchanged(&before, &after, bag_slots, cargo_slots)
}
fn gear_slot_metadata_known(state: &Value, a: ItemStack, b: ItemStack, now: i64) -> bool {
    if !gear_positions_known(state, &[a.0, b.0]) {
        return false;
    }
    for (slot, item, count) in [a, b] {
        if item > 0
            && (count != 1
                || !bag_instance(item)
                || !exact_triple(state, false, (slot, item, count)))
        {
            return false;
        }
        if item == 0
            && state["inventory"].as_array().is_none_or(|rows| {
                rows.iter()
                    .any(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(slot)))
            })
        {
            return false;
        }
        for name in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
            "adventure_item_expiry",
        ] {
            if let Some(v) = state.get(name).filter(|v| !v.is_null())
                && !v.is_object()
            {
                return false;
            }
        }
        let key = slot.to_string();
        if let Some(craft) = state["equipment_craft"].get(&key).filter(|v| !v.is_null())
            && item > 0
        {
            if craft["Item"].as_i64() != Some(item)
                || crate::ordinary_gear_wear::unsupported_options(craft)
            {
                return false;
            }
            if let Some(end) = craft.get("GrowthUntil").filter(|v| !v.is_null())
                && end.as_i64().is_none_or(|n| n > 0 && n <= now)
            {
                return false;
            }
        }
        if let Some(date) = state["adventure_item_expiry"]
            .get(&key)
            .filter(|v| !v.is_null())
            && (item == 0
                || !date.as_array().is_some_and(|r| {
                    r.len() == 2
                        && r[0].as_i64() == Some(item)
                        && r[1].as_i64().is_some_and(|end| end > now)
                }))
        {
            return false;
        }
    }
    true
}
fn live_worn_at(state: &Value, slot: i32, now: i64) -> bool {
    state["equipment"].as_array().is_some_and(|rows| {
        rows.iter().any(|r| {
            let Some(r) = r.as_array().filter(|r| r.len() == 2) else {
                return false;
            };
            let Some(item) = r[1].as_i64().filter(|n| *n > 0) else {
                return false;
            };
            r[0].as_i64() == Some(i64::from(slot))
                && !crate::craft::growth_expired(state, 65536 + slot, item, now)
        })
    })
}
fn exchange_gear_records(
    state: &Value,
    next: &mut Value,
    a: ItemStack,
    b: ItemStack,
    now: i64,
) -> bool {
    let keys = [a.0.to_string(), b.0.to_string()];
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(value) = next.get_mut(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = value.as_object_mut() else {
            return false;
        };
        if matches!(name, "unsealed" | "durability") {
            for (slot, item, _) in [a, b] {
                if item == 0 && live_worn_at(state, slot, now) {
                    let legacy = slot.to_string();
                    let canonical = (65536 + slot).to_string();
                    if map.get(&canonical).is_none_or(Value::is_null)
                        && let Some(original) = map.get(&legacy).filter(|v| !v.is_null()).cloned()
                    {
                        map.shift_remove(&legacy);
                        map.insert(canonical, original);
                    }
                }
            }
        }
        let from = map
            .shift_remove(&keys[0])
            .filter(|v| a.1 > 0 && !v.is_null());
        let to = map
            .shift_remove(&keys[1])
            .filter(|v| b.1 > 0 && !v.is_null());
        if let Some(v) = from {
            map.insert(keys[1].clone(), v);
        }
        if let Some(v) = to {
            map.insert(keys[0].clone(), v);
        }
    }
    true
}
fn plan_gear(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    state: &Value,
    mut bag: Vec<ItemStack>,
    positions: [ItemStack; 2],
    quantity: u32,
    now: i64,
) -> Result<Plan, StoreError> {
    let [a, b] = positions;
    if quantity > 1 || a.2 > 1 || b.2 > 1 {
        return Ok(Plan::Reject(false));
    }
    if !gear_slot_metadata_known(state, a, b, now) {
        return Ok(Plan::Unsupported);
    }
    bag.retain(|r| r.0 != a.0 && r.0 != b.0);
    if a.1 > 0 {
        bag.push((b.0, a.1, a.2));
    }
    if b.1 > 0 {
        bag.push((a.0, b.1, b.2));
    }
    if bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(Plan::Reject(false));
    }
    let mut next = crate::period_inventory::write_effective_inventory(state, &bag, now)?;
    if !move_dates(state, &mut next, a.0, b.0, false)
        || !exchange_gear_records(state, &mut next, a, b, now)
    {
        return Ok(Plan::Reject(false));
    }
    crate::skill_switch_projection::relocate_bag_refs(&mut next, row, a.0 as u16, b.0 as u16)?;
    let mut actual = crate::tutorial_flags::inventory(&next, now);
    actual.sort_unstable();
    bag.sort_unstable();
    if actual != bag {
        return Ok(Plan::Reject(false));
    }
    if [a, b].iter().any(|stack| bare_title(stack.1))
        && !bare_title_unchanged(state, &next, &[a.0, b.0], &[])
    {
        return Ok(Plan::Reject(false));
    }
    if [a, b].iter().any(|stack| durable_charm(stack.1))
        && !durable_charm_unchanged(state, &next, &[a.0, b.0], &[], &[(a.0, b.0), (b.0, a.0)])
    {
        return Ok(Plan::Reject(false));
    }
    let character = crate::ordinary3_pickup::commit_candidate(snapshot, row, next, now)?;
    Ok(Plan::Changed {
        character,
        move_value: if b.1 > 0 { 0 } else { quantity },
        merged: false,
    })
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: BagRequest,
    phase: &str,
    now: i64,
) -> Result<Plan, StoreError> {
    let first = i32::from(request.source);
    let second = i32::from(request.target);
    if first == second {
        return Ok(Plan::Reject(false));
    }
    let mut state = crate::selection_switch::commit_view(snapshot, row)?;
    let source = code(request.first);
    let target = code(request.second);
    let pin_a = crate::bag_protection::take_drag_pin(&mut state, request.source, source);
    let pin_b = crate::bag_protection::take_drag_pin(&mut state, request.target, target);
    let mut result = plan_positions(snapshot, row, request, phase, now, state)?;
    if (pin_a || pin_b)
        && let Plan::Changed {
            character, merged, ..
        } = &mut result
    {
        let mut next = character.state()?;
        let inventory = crate::tutorial_flags::inventory(&next, now);
        // A split keeps its source pin. Only a complete move transfers it.
        let stacked = *merged || request.count > 0 && source == target;
        let remainder =
            (stacked || target == 0) && inventory.iter().any(|s| s.0 == first && s.1 == source);
        if pin_a {
            crate::bag_protection::put_drag_pin(
                &mut next,
                if remainder {
                    request.source
                } else {
                    request.target
                },
                source,
            );
        }
        if pin_b {
            crate::bag_protection::put_drag_pin(
                &mut next,
                if stacked {
                    request.target
                } else {
                    request.source
                },
                target,
            );
        }
        character.state_json = next.to_string();
    }
    Ok(result)
}

fn plan_positions(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: BagRequest,
    phase: &str,
    now: i64,
    state: Value,
) -> Result<Plan, StoreError> {
    let first = i32::from(request.source);
    let second = i32::from(request.target);
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let a = bag
        .iter()
        .find(|r| r.0 == first)
        .copied()
        .unwrap_or((first, 0, 0));
    let b = bag
        .iter()
        .find(|r| r.0 == second)
        .copied()
        .unwrap_or((second, 0, 0));
    if a.1 <= 0 && b.1 <= 0 {
        return Ok(Plan::Reject(false));
    }
    if bag.iter().filter(|r| r.0 == first).count() > 1
        || bag.iter().filter(|r| r.0 == second).count() > 1
    {
        return Ok(Plan::Reject(false));
    }
    if code(request.first) != a.1 || code(request.second) != b.1 {
        return Ok(Plan::Reject(true));
    }
    let growth = !supported(a.1) || !supported(b.1);
    if growth && !crate::campaign86::k_profile() {
        return Ok(Plan::Unsupported);
    }
    // The catalog broadens only ordinary rows without unsupported positional
    // metadata. Do not infer how an old custom instance or opaque slot map
    // should be transferred. Existing fully verified explicit families retain
    // their previous independent behavior.
    let recovery = ordinary_custody_stack(a.1) || ordinary_custody_stack(b.1);
    if !growth
        && recovery
        && [a, b].iter().any(|stack| {
            stack.1 > 0
                && (!ordinary_custody_stack(stack.1)
                    || crate::period_inventory::classify(stack.1) != 0
                    || stack.2 <= 0
                    || stack.2 > stack_cap(stack.1)
                    || !allowed_bag(&state, stack.1, stack.0))
        })
    {
        return Ok(Plan::Reject(false));
    }
    let newly_cataloged = |item| {
        ordinary_custody_stack(item)
            || (crate::plain_material_catalog::lookup(item).is_some()
                && !matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156))
    };
    let clean_slot = |stack: ItemStack| {
        if stack.1 > 0 {
            exact_triple(&state, false, stack)
        } else {
            state["inventory"].as_array().is_some_and(|rows| {
                !rows
                    .iter()
                    .any(|row| row.get(0).and_then(Value::as_i64) == Some(i64::from(stack.0)))
            })
        }
    };
    if growth {
        let Some(range) = crate::bag_protection::known_category(if a.1 > 0 { a.1 } else { b.1 })?
        else {
            return Ok(Plan::Reject(false));
        };
        if !matches!(range, (65, 120) | (121, 176) | (289,344)) || phase != "Town"
            || !gear_positions_known(&state, &[first, second])
            || ![a, b].into_iter().all(|s| clean_slot(s) && growth_supply(s, &state, now, range))
            // Without a verified stack limit only relocation is allowed.
            || (request.count > 0 && (b.1 > 0 || i64::from(request.count) != a.2) && growth_stack(a.1).is_none())
        {
            return Ok(Plan::Reject(false));
        }
    } else if (newly_cataloged(a.1) || newly_cataloged(b.1))
        && (unmapped(&state, false)
            || slot_evidence(&state, first)
            || slot_evidence(&state, second)
            || !clean_slot(a)
            || !clean_slot(b))
    {
        return Ok(Plan::Unsupported);
    }
    if first < 3
        || second < 3
        || crate::tutorial_flags::locked(&state, first)
        || crate::tutorial_flags::locked(&state, second)
    {
        return Ok(Plan::Reject(false));
    }
    if !growth
        && ((a.1 > 0 && !allowed_bag(&state, a.1, second))
            || (b.1 > 0 && !allowed_bag(&state, b.1, first)))
    {
        return Ok(Plan::Reject(false));
    }
    let title = bare_title(a.1) || bare_title(b.1);
    if title
        && (phase != "Town"
            || [a, b].iter().any(|stack| {
                stack.1 > 0
                    && (!bare_title(stack.1)
                        || !allowed_bag(&state, stack.1, stack.0)
                        || crate::period_inventory::classify(stack.1) != 0)
            })
            || !bare_title_positions_clean(&state, &[first, second]))
    {
        return Ok(Plan::Unsupported);
    }
    let charm = durable_charm(a.1) || durable_charm(b.1);
    if charm
        && (phase != "Town"
            || [a, b].iter().any(|stack| {
                stack.1 > 0
                    && (!durable_charm(stack.1)
                        || !allowed_bag(&state, stack.1, stack.0)
                        || crate::period_inventory::classify(stack.1) != 0)
            })
            || !durable_charm_positions_clean(&state, &[(first, a.1), (second, b.1)]))
    {
        return Ok(Plan::Unsupported);
    }
    if bag_instance(a.1) || bag_instance(b.1) {
        // A gear instance never joins a plain-material stack. Mixed special
        // routes are not guessed by this narrowly supported group.
        if (a.1 > 0 && !bag_instance(a.1)) || (b.1 > 0 && !bag_instance(b.1)) {
            return Ok(Plan::Unsupported);
        }
        return plan_gear(snapshot, row, &state, bag, [a, b], request.count, now);
    }
    let quantity = i64::from(request.count);
    let amount = if phase == "Town"
        && quantity == 0
        && a.1 == b.1
        && merge_safe(&state, false, a)
        && merge_safe(&state, false, b)
    {
        a.2.min(stack_cap(a.1) - b.2)
    } else {
        0
    };
    let merged = amount > 0;
    let moved = if merged { amount } else { quantity };
    let mut updated = Vec::new();
    if quantity == 0 && !merged {
        if a.1 > 0 {
            updated.push((second, a.1, a.2));
        }
        if b.1 > 0 {
            updated.push((first, b.1, b.2));
        }
    } else {
        if a.1 <= 0 || moved > a.2 || (b.1 > 0 && a.1 != b.1) || b.2 > i64::from(i32::MAX) - moved {
            return Ok(Plan::Reject(false));
        }
        if a.2 > moved {
            updated.push((first, a.1, a.2 - moved));
        }
        updated.push((second, a.1, b.2 + moved));
    }
    let cap = if growth { growth_cap } else { stack_cap };
    if updated
        .iter()
        .any(|r| r.2 > cap(r.1) && !(r.0 == first && r.1 == PROTOTYPE && a.1 == r.1 && a.2 > r.2))
    {
        return Ok(Plan::Reject(false));
    }
    // The source also rejects ambiguity anywhere in the candidate bag.
    bag.retain(|r| r.0 != first && r.0 != second);
    bag.extend(updated.iter().copied());
    if bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(Plan::Reject(false));
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
    let legacy_split = (quantity > 0 || merged)
        && a.1 == PROTOTYPE
        && a.2 > 1
        && b.1 == 0
        && updated
            .iter()
            .any(|r| r.0 == first && r.1 == PROTOTYPE && r.2 > 0)
        && updated
            .iter()
            .any(|r| r.0 == second && r.1 == PROTOTYPE && r.2 == 1)
        && allowed_bag(&state, PROTOTYPE, first)
        && allowed_bag(&state, PROTOTYPE, second);
    if !move_dates(&state, &mut next, first, second, legacy_split) {
        return Ok(Plan::Reject(false));
    }
    let mut actual = crate::tutorial_flags::inventory(&next, now);
    actual.sort_unstable();
    bag.sort_unstable();
    if actual != bag {
        return Ok(Plan::Reject(false));
    }
    let character = crate::ordinary3_pickup::commit_candidate(snapshot, row, next, now)?;
    Ok(Plan::Changed {
        character,
        move_value: moved as u32,
        merged,
    })
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested_fixed_revision: Option<i64>,
    phase: &str,
    request: BagRequest,
    now: i64,
) -> Result<Option<PersonalMoveResult>, StoreError> {
    crate::personal_cargo::legacy_move_result(execute_with_authority(
        store,
        selected,
        requested_fixed_revision,
        phase,
        request,
        now,
        None,
    ))
}
pub fn execute_requested(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&crate::selection_session::RequestedRoster>,
    phase: &str,
    request: BagRequest,
    now: i64,
) -> Result<Option<crate::personal_cargo::RequestedMoveResult>, StoreError> {
    execute_with_authority(
        store,
        selected,
        requested.and_then(|old| old.fixed_revision),
        phase,
        request,
        now,
        Some(requested),
    )
}
fn execute_with_authority(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested_fixed_revision: Option<i64>,
    phase: &str,
    request: BagRequest,
    now: i64,
    authority: Option<Option<&crate::selection_session::RequestedRoster>>,
) -> Result<Option<crate::personal_cargo::RequestedMoveResult>, StoreError> {
    // Returning None for a parsed C19 leaves the client waiting with the
    // dragged icon attached to the cursor. Always finish a growth request.
    if !crate::campaign86::k_profile()
        && (!supported(code(request.first)) || !supported(code(request.second)))
    {
        return Ok(None);
    }
    let mut fail = vec![0];
    fail.extend(2u16.to_le_bytes());
    fail.extend([0, 0]);
    fail.extend(request.first.to_le_bytes());
    let reject = || crate::personal_cargo::RequestedMoveResult {
        prepared: None,
        packets: vec![packet(1, 19, fail.clone())],
        publication_failure: None,
    };
    let Some(selected) = selected else {
        return Ok(Some(reject()));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(row) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(Some(reject()));
    };
    let fresh_row = row;
    let authorized_row = if let Some(Some(requested)) = authority {
        crate::myth_light_fd72::authorized_physical(&snapshot, selected, requested)?
    } else {
        None
    };
    let source_authorized = authority.is_some() && authorized_row.is_some();
    let row = authorized_row.as_ref().unwrap_or(row);
    let current_fixed_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?;
    let planned = if source_authorized
        || authority.is_none()
            && row == selected
            && requested_fixed_revision == current_fixed_revision
    {
        plan(&snapshot, row, request, phase, now)?
    } else {
        // A stale old snapshot cannot save a new move. The source only
        // resyncs when those client item codes were already stale against
        // its selected view; a CAS failure itself emits FAIL alone.
        match plan(&snapshot, selected, request, phase, now) {
            Ok(Plan::Reject(resync)) => Plan::Reject(resync),
            Ok(Plan::Unsupported) => Plan::Unsupported,
            _ => Plan::Reject(false),
        }
    };
    match planned {
        Plan::Unsupported if authority.is_some() || crate::campaign86::k_profile() => {
            Ok(Some(reject()))
        }
        Plan::Unsupported => Ok(None),
        Plan::Reject(resync) => {
            let row = if authority.is_some() { fresh_row } else { row };
            let mut rejected = reject();
            if resync {
                rejected.prepared = Some(PreparedSessionCommand {
                    snapshot: snapshot.clone(),
                    character: row.clone(),
                    packets: Vec::new(),
                });
                rejected.publication_failure = (|| {
                    rejected.packets.push(packet(
                        0,
                        13,
                        crate::inventory::main_bag_body(&snapshot, row, now)?,
                    ));
                    rejected.packets.push(packet(
                        0,
                        13,
                        crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?.0,
                    ));
                    Ok::<(), StoreError>(())
                })()
                .err();
            }
            Ok(Some(rejected))
        }
        Plan::Changed {
            mut character,
            move_value,
            merged,
        } => {
            let switch_delta = if phase == "Town"
                && row.state_json.contains("\"skill_switch_cn\"")
                && row.state_json != character.state_json
            {
                let growth =
                    crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?
                        .active(22, now);
                let prior = crate::skill_switch_projection::active_switch(row, now, growth)?;
                let current =
                    crate::skill_switch_projection::active_switch(&character, now, growth)?;
                crate::skill_switch_projection::change_packet(&prior, &current)?
            } else {
                None
            };
            if authority.is_some() {
                character.state_json = crate::source_state_json::state(&character.state()?)?;
            }
            let saved =
                match store.save_native_world_stage(&snapshot, &character, &snapshot.globals, true)
                {
                    Ok(saved) => saved,
                    Err(StoreError::CommitOutcomeUnknown) if authority.is_some() => {
                        return Err(StoreError::CommitOutcomeUnknown);
                    }
                    Err(_) => return Ok(Some(reject())),
                };
            let mut ack = vec![1, 0];
            ack.extend(request.source.to_le_bytes());
            ack.extend(move_value.to_le_bytes());
            ack.push(0);
            ack.extend(request.target.to_le_bytes());
            let mut packets = vec![packet(1, 19, ack)];
            let publication_failure = (|| {
                packets.push(packet(
                    0,
                    13,
                    crate::inventory::main_bag_body(&saved.snapshot, &saved.character, now)?,
                ));
                crate::bag_protection::publish_drag_pins(
                    &mut packets,
                    row,
                    &saved.character,
                    &[request.source, request.target],
                )?;
                if merged {
                    let visible =
                        crate::inventory::runtime_row(&saved.snapshot, &saved.character, now)?;
                    let view = crate::quest_progress::NativeQuestProgressView::new(
                        &visible,
                        crate::quests::NativeQuestCatalog::pinned()?,
                        crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                        now,
                    )?
                    .active561()?;
                    if view.get(..4) != Some(0u32.to_le_bytes().as_slice()) {
                        packets.push(packet(0, 561, view));
                    }
                }
                if let Some((opcode, body)) = switch_delta {
                    packets.push(packet(0, opcode, body));
                }
                Ok::<(), StoreError>(())
            })()
            .err();
            Ok(Some(crate::personal_cargo::RequestedMoveResult {
                prepared: Some(saved),
                packets,
                publication_failure,
            }))
        }
    }
}

#[cfg(test)]
mod remy_move_tests {
    use super::*;
    use crate::store::AccountRecord;
    use std::collections::BTreeMap;

    #[test]
    fn seria_plain_held_consumption_never_expands_custody() {
        for item in [1106, 1112, 1108, 1114] {
            assert!(!ordinary_recovery_move(item));
            assert!(!ordinary_custody_stack(item));
            assert!(!supported(item));
            assert!(!merge_material(item));
            let state = json!({"inventory":[[65,item,i32::MAX]]});
            assert!(ordinary_recovery_consumption_safe(
                &state,
                (65, item, i64::from(i32::MAX))
            ));
        }
    }

    #[test]
    fn worn_avatar_period_is_not_a_gear_position() {
        let keys = [12, 15, 65551];
        let mut state = json!({"worn_avatars":[[0,106501054,15,1700000000,0]]});
        assert!(gear_positions_known(&state, &keys));
        state["other_links"] = json!({"source":15});
        assert!(!gear_positions_known(&state, &keys));
        for bad in [
            json!({"slot":15}),
            json!([[0, 106501054, 15, 1700000000, 0, 12]]),
            json!([[0,106501054,15,1700000000,{"slot":12}]]),
            json!([[0, 1, 15, 1700000000, 0]]),
        ] {
            assert!(!gear_positions_known(&json!({"worn_avatars":bad}), &keys));
        }
    }
    #[test]
    fn second_notice_ids_are_not_position_references() {
        let keys = [16, 17, 65553];
        let mut state = json!({"inform_notice_2nd":[0,16,17,254]});
        assert!(gear_positions_known(&state, &keys));
        assert!(bare_title_positions_clean(&state, &keys));
        state["other_links"] = json!({"source":17});
        assert!(!gear_positions_known(&state, &keys));
        for bad in [json!({"slot":16}), json!([16, "17"]), json!([65553])] {
            assert!(!gear_positions_known(
                &json!({"inform_notice_2nd":bad}),
                &keys
            ));
        }
    }

    #[test]
    fn level_gold_plain_held_only_does_not_widen_existing_custody() {
        for item in [
            6001, 6002, 6003, 6004, 6005, 6006, 6007, 6008, 6009, 6010, 6012, 6013,
        ] {
            assert!(!ordinary_recovery_move(item));
            assert!(!ordinary_custody_stack(item));
            assert!(!merge_material(item));
            // 6002/6004 had already been supported by existing positional
            // main-bag rules; none of the other ten is newly admitted.
            assert_eq!(supported(item), matches!(item, 6002 | 6004));
            let state = json!({"inventory":[[65,item,i32::MAX]]});
            assert!(ordinary_recovery_consumption_safe(
                &state,
                (65, item, i64::from(i32::MAX))
            ));
        }
        assert!(!ordinary_recovery_consumption_safe(
            &json!({"inventory":[[65,6011,1]]}),
            (65, 6011, 1)
        ));
    }

    fn fixture(inventory: Value) -> NativeAccountSnapshot {
        let owner = "remy-movement-fixture".to_owned();
        NativeAccountSnapshot {
            revision: 1,
            globals: json!({
                "AccountFixedMaterials": {
                    (owner.clone()): {"Version": 1, "Revision": 0, "Counts": [0,0,0,0,0,0,0,0,0,0,0,0]}
                }
            }),
            account: AccountRecord {
                id: owner.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![CharacterRecord {
                id: 1,
                account_id: owner,
                slot: 0,
                favorite_slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 0,
                state_json: json!({
                    "inventory": inventory,
                    "inventory_expansion_stage": 0,
                    "gold": 7,
                    "cera": 0
                })
                .to_string(),
                other: BTreeMap::new(),
            }],
        }
    }

    fn request(source: u16, first: u32, target: u16, second: u32, count: u32) -> BagRequest {
        BagRequest {
            source,
            first,
            count,
            target,
            second,
        }
    }

    #[test]
    fn growth_slot_checks_distinguish_non_bag_numbers_from_real_links() {
        let loot = json!({"kind":1,"card":4,"item":123,"count":69,"flags":0});
        for (field, value, key) in [
            (
                "last_public_town",
                json!({"Town":20,"Area":2,"X":55,"Y":405,"Dir":5}),
                5,
            ),
            ("worn_clone_visuals", json!({"6":[101520631,40356]}), 6),
            ("skin_choices_cn", json!({"3":[410000112,0,0,0]}), 3),
            ("growth_skin_vouchers", json!({"3":0}), 3),
            ("avatar_locks", json!({"4":true}), 4),
            ("npc_quest_ready", json!({"69":true}), 69),
            ("wisdom_map_ready", json!({"69":true}), 69),
            ("story_map_ready", json!({"69":true}), 69),
            (
                "anton86_round",
                json!({"receipt":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]}),
                4,
            ),
            (
                "anton86_round",
                json!({"draws":[[[0,5],[2,84]],[[0,1],[1,3]]]}),
                84,
            ),
            ("luke90_round", json!({"draws":6,"cards":[loot]}), 6),
            (
                "annihilation_anton_reward",
                json!({"entry":123,"grants":[loot]}),
                69,
            ),
        ] {
            let mut state = json!({(field):value});
            assert!(!growth_slot_evidence(&state, key), "{field}");
            assert!(has_slot_evidence(&state, key, false));
            state[field]["future_slot"] = json!(key);
            assert!(growth_slot_evidence(&state, key), "{field}");
        }
        for name in [
            "equipment_lock",
            "inventory_locks",
            "sort_lock",
            "durability",
            "adventure_item_expiry",
            "other_links",
            "equipment_craft",
        ] {
            assert!(
                growth_slot_evidence(&json!({(name):{"4":true}}), 4),
                "{name}"
            );
        }
    }

    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_quickbar_after_travel_clone_and_raid() {
        let now = 1798300000;
        let supplies: &[(u16, u32, u32)] = &[
            (65, 15, 10026),
            (66, 899, 2),
            (67, 1085, 56),
            (68, 1198, 1),
            (69, 2600014, 199995),
            (70, 2660671, 36),
            (71, 2660672, 110),
            (72, 5050520, 1),
            (73, 10007850, 1),
            (74, 490703929, 42),
            (75, 490704046, 10),
            (76, 490709218, 4),
            (77, 490711015, 9899),
            (78, 490711025, 3),
            (79, 2749508, 1),
            (80, 2600656, 1),
            (81, 490703721, 41),
            (82, 490711026, 3),
            (83, 490703730, 1),
            (84, 491000415, 1),
            (88, 2681593, 6),
            (120, 490711027, 6),
        ];
        let mut s = fixture(json!(supplies));
        let mut state = s.characters[0].state().unwrap();
        state["inventory_expansion_stage"] = json!(3);
        state["sort_lock"] = json!({"120":490711027});
        state["last_public_town"] = json!({"Town":20,"Area":2,"X":55,"Y":405,"Dir":5});
        state["worn_clone_visuals"] = json!({"4":[101511003,101510965],"6":[101520631,40356]});
        state["skin_choices_cn"] = json!({"3":[410000112,410000109,0,0]});
        state["anton86_round"] = json!({"stage":0,"cards":[],"draws":[[[0,0],[2,84]],[[0,5],[0,166]]],
            "receipt":[69,120,7,8,31,32,33,34,35,36,37,38,39,40,41,42]});
        s.characters[0].state_json = state.to_string();
        for quick in 3..=8 {
            for &(pos, item, qty) in supplies {
                for drag in [
                    request(quick, 0, pos, item, 0),
                    request(pos, item, quick, u32::MAX, 0),
                ] {
                    let Plan::Changed { character, .. } =
                        plan(&s, &s.characters[0], drag, "Town", now).unwrap()
                    else {
                        panic!("drag {item} at {pos} -> {quick} rejected");
                    };
                    let next = character.state().unwrap();
                    assert!(
                        next["inventory"]
                            .as_array()
                            .unwrap()
                            .contains(&json!([quick, item, qty]))
                    );
                    let mut moved = s.clone();
                    moved.characters[0] = character;
                    let Plan::Changed { character, .. } = plan(
                        &moved,
                        &moved.characters[0],
                        request(quick, item, pos, 0, 0),
                        "Town",
                        now,
                    )
                    .unwrap() else {
                        panic!("return {quick} -> {pos} rejected");
                    };
                    let mut restored = character.state().unwrap();
                    restored["inventory"]
                        .as_array_mut()
                        .unwrap()
                        .sort_by_key(|v| v[0].as_i64());
                    assert_eq!(restored, state);
                }
            }
        }
    }

    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_reversed_empty_drag_recovers_after_rejection() {
        let now = 1798300000;
        let mut s = fixture(json!([
            [67, 1085, 56],
            [68, 1198, 1],
            [69, 2600014, 200000],
            [121, 2681762, 30000],
            [289, 490718786, 3]
        ]));
        let mut state = s.characters[0].state().unwrap();
        state["quest_clear_counts"] = json!({"5":68,"6":67,"10":69});
        state["durability"] = json!({"10":5});
        s.characters[0].state_json = state.to_string();
        for (name, value) in [
            ("other_links", json!({"source":68})),
            ("other_links", json!({"target":6})),
            ("inventory_locks", json!({"68":true})),
            ("equipment_lock", json!({"6":1198})),
            ("sort_lock", json!({"68":1085})),
            ("sort_lock", json!({"68":1198})),
        ] {
            let mut blocked = state.clone();
            blocked[name] = value;
            if name == "sort_lock" && blocked[name]["68"] == 1198 {
                blocked["equipment_lock"] = json!({"68":1198});
            }
            let mut temporary = s.clone();
            temporary.characters[0].state_json = blocked.to_string();
            assert!(
                matches!(
                    plan(
                        &temporary,
                        &temporary.characters[0],
                        request(6, 0, 68, 1198, 0),
                        "Town",
                        now
                    )
                    .unwrap(),
                    Plan::Reject(_)
                ),
                "{name}"
            );
        }
        for (from, item, to, count) in [
            (68, 1198, 6, 1),
            (67, 1085, 5, 56),
            (69, 2600014, 4, 200000),
            (289, 490718786, 323, 3),
        ] {
            assert!(matches!(
                plan(
                    &s,
                    &s.characters[0],
                    request(to, 0, 121, 2681762, 0),
                    "Town",
                    now
                )
                .unwrap(),
                Plan::Reject(_)
            ));
            let Plan::Changed { character, .. } = plan(
                &s,
                &s.characters[0],
                request(to, 0, from, item, 0),
                "Town",
                now,
            )
            .unwrap() else {
                panic!("empty first C19")
            };
            assert!(
                character.state().unwrap()["inventory"]
                    .as_array()
                    .unwrap()
                    .contains(&json!([to, item, count]))
            );
            s.characters[0] = character;
        }
    }
    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_materials_and_jar_move_and_withdraw() {
        use crate::personal_cargo::{PersonalRequest, plan_plain_move, rows};
        assert!(crate::campaign86::k_profile());
        let now = 1798300000;
        for item in [
            490986800u32,
            72683718,
            3330,
            3341,
            10099829,
            10158964,
            3171,
            3242,
            3326,
            490711015,
            15,
        ] {
            let from = if matches!(item, 490711015 | 15) {
                65
            } else {
                121
            };
            let to = from + 1;
            let mut s = fixture(json!([[from, item, 200]]));
            let Plan::Changed { character, .. } = plan(
                &s,
                &s.characters[0],
                request(to, 0, from, item, 0),
                "Town",
                now,
            )
            .unwrap() else {
                panic!("move {item}")
            };
            s.characters[0] = character;
            let deposit = PersonalRequest {
                source: 0,
                source_slot: to,
                destination: 2,
                target: u16::MAX,
                count: 200,
                item,
            };
            let saved = plan_plain_move(&s, &s.characters[0], deposit, now)
                .unwrap()
                .unwrap_or_else(|| panic!("deposit {item}"));
            assert_eq!(
                rows(&saved.character.state().unwrap(), now).unwrap(),
                vec![(0, i64::from(item), 200)]
            );
            s.characters[0] = saved.character;
            let withdraw = PersonalRequest {
                source: 2,
                source_slot: 0,
                destination: 0,
                target: from,
                ..deposit
            };
            let saved = plan_plain_move(&s, &s.characters[0], withdraw, now)
                .unwrap()
                .unwrap_or_else(|| panic!("withdraw {item}"));
            let after = saved.character.state().unwrap();
            assert!(rows(&after, now).unwrap().is_empty());
            assert_eq!(
                crate::tutorial_flags::inventory(&after, now),
                vec![(i32::from(from), i64::from(item), 200)]
            );
        }
        let s = fixture(json!([[121, 490986800, 1000000], [122, 490986800, 1]]));
        assert!(matches!(
            plan(
                &s,
                &s.characters[0],
                request(122, 490986800, 121, 490986800, 1),
                "Town",
                now
            )
            .unwrap(),
            Plan::Reject(false)
        ));
    }

    #[test]
    #[ignore = "requires private growth profile"]
    fn starter86_manual_pinned_move_then_personal_storage() {
        use crate::personal_cargo::{
            PersonalRequest, parse_personal_request, plan_plain_move, rows,
        };
        assert!(crate::campaign86::k_profile());
        let now = 1798300000;
        let mut s = fixture(json!([[65, 15, 12], [95, 2660671, 13], [123, 3330, 600]]));
        let mut state = s.characters[0].state().unwrap();
        state["sort_lock"] = json!({"95":2660671, "123":3330, "65":15});
        s.characters[0].state_json = state.to_string();
        for (from, to, item) in [(95, 96, 2660671), (123, 152, 3330)] {
            let req = request(to, 0, from, item, 0);
            for lock in ["inventory_locks", "equipment_lock"] {
                let mut blocked = s.characters[0].clone();
                let mut raw = blocked.state().unwrap();
                raw[lock] = json!({(from.to_string()):true});
                blocked.state_json = raw.to_string();
                assert!(!matches!(
                    plan(&s, &blocked, req, "Town", now).unwrap(),
                    Plan::Changed { .. }
                ));
            }
            let Plan::Changed { character, .. } =
                plan(&s, &s.characters[0], req, "Town", now).unwrap()
            else {
                panic!("pinned drag {item}")
            };
            let after = character.state().unwrap();
            assert!(after["sort_lock"][from.to_string()].is_null());
            assert_eq!(after["sort_lock"][to.to_string()], item);
            let mut reply = Vec::new();
            crate::bag_protection::publish_drag_pins(
                &mut reply,
                &s.characters[0],
                &character,
                &[from, to],
            )
            .unwrap();
            assert_eq!(reply.len(), 1);
            assert_eq!(reply[0].opcode, 706);
            assert_eq!(reply[0].body, crate::bag_protection::reply(from));
            s.characters[0] = character;
        }
        // Captured list 0 -> list 2, personal vault position zero.
        let req = parse_personal_request(&[
            0, 65, 0, 15, 0, 0, 0, 12, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255,
            255, 0, 0,
        ])
        .unwrap();
        let move_one =
            |s: &NativeAccountSnapshot, r| plan_plain_move(s, &s.characters[0], r, now).unwrap();
        let partial = move_one(&s, PersonalRequest { count: 3, ..req }).unwrap();
        let partial_state = partial.character.state().unwrap();
        assert_eq!(partial_state["sort_lock"]["65"], 15);
        assert_eq!(rows(&partial_state, now).unwrap(), vec![(0, 15, 3)]);
        assert!(crate::tutorial_flags::inventory(&partial_state, now).contains(&(65, 15, 9)));
        s.characters[0] = move_one(&s, req).unwrap().character;
        let stored = s.characters[0].state().unwrap();
        assert!(stored["sort_lock"]["65"].is_null());
        assert_eq!(rows(&stored, now).unwrap(), vec![(0, 15, 12)]);
        assert!(move_one(&s, req).is_none());
        let withdraw = PersonalRequest {
            source: 2,
            source_slot: 0,
            destination: 0,
            target: 65,
            ..req
        };
        assert!(
            move_one(
                &s,
                PersonalRequest {
                    target: 123,
                    ..withdraw
                }
            )
            .is_none()
        );
        s.characters[0] = move_one(&s, withdraw).unwrap().character;
        let after = s.characters[0].state().unwrap();
        assert!(rows(&after, now).unwrap().is_empty());
        assert!(crate::tutorial_flags::inventory(&after, now).contains(&(65, 15, 12)));
        assert!(matches!(
            plan(
                &s,
                &s.characters[0],
                request(93, 0, 96, 2660671, 0),
                "Town",
                now
            )
            .unwrap(),
            Plan::Changed { .. }
        ));
    }

    #[test]
    #[ignore = "requires private staged 86 index"]
    fn starter86_rental_drag_and_quickbar_relog() {
        assert!(crate::campaign86::k_profile());
        let now = 1798300000;
        let end = now + 86400;
        let mut s = fixture(json!([[75, 498000109, 1], [76, 31, 2]]));
        let mut state = s.characters[0].state().unwrap();
        state["adventure_item_expiry"] = json!({"75":[498000109,end]});
        state["worn_avatars"] = json!([[0, 106501054, 15, now, 0]]);
        s.characters[0].state_json = state.to_string();
        // Captured C19: the client puts the empty position first.
        let original = parse_request(&[
            0, 96, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 75, 0, 0xed, 0xe0, 0xae, 0x1d, 0, 0, 0, 0, 255,
            255, 255, 255, 0, 0,
        ])
        .unwrap();
        let go =
            |s: &NativeAccountSnapshot, req| plan(s, &s.characters[0], req, "Town", now).unwrap();
        let Plan::Changed {
            character,
            move_value: 0,
            merged: false,
        } = go(&s, original)
        else {
            panic!("reverse empty-slot exchange")
        };
        assert_eq!(
            character.state().unwrap()["adventure_item_expiry"],
            json!({"96":[498000109,end]})
        );
        s.characters[0] = character;
        assert!(matches!(go(&s, original), Plan::Reject(true)));
        assert!(matches!(
            go(&s, request(96, 498000109, 97, 0, 0)),
            Plan::Reject(false)
        ));
        for field in [
            "inventory_locks",
            "equipment_craft",
            "unsealed",
            "unknown_slot_metadata",
        ] {
            let mut bad = s.clone();
            let mut raw = bad.characters[0].state().unwrap();
            raw[field] = json!({"4":1});
            bad.characters[0].state_json = raw.to_string();
            assert!(matches!(
                go(&bad, request(96, 498000109, 4, 0, 1)),
                Plan::Reject(false)
            ));
        }
        let Plan::Changed { character, .. } = go(&s, request(96, 498000109, 4, 0, 1)) else {
            panic!("quickbar relocation")
        };
        s.characters[0] = character;
        let quick = crate::inventory::quickbar_updates(&s, &s.characters[0], now).unwrap();
        assert_eq!(quick.len(), 1);
        assert_eq!(&quick[0][3..9], &[4, 0, 0xed, 0xe0, 0xae, 0x1d]);
        let refresh = crate::inventory::main_bag_body(&s, &s.characters[0], now).unwrap();
        assert!(
            refresh[5..]
                .chunks_exact(153)
                .any(|r| r[..10] == quick[0][3..13])
        );
        let Plan::Changed { character, .. } = go(&s, request(76, 31, 4, 498000109, 0)) else {
            panic!("contract and timed box exchange")
        };
        let after = character.state().unwrap();
        assert_eq!(after["worn_avatars"], state["worn_avatars"]);
        assert_eq!(
            after["adventure_item_expiry"],
            json!({"76":[498000109,end]})
        );
        assert!(crate::tutorial_flags::inventory(&after, now).contains(&(76, 498000109, 1)));
        assert_eq!(
            crate::tutorial_flags::inventory(&after, end),
            vec![(4, 31, 2)]
        );
        s.characters[0] = character;
        let Plan::Changed { character, .. } = go(&s, request(4, 31, 65, 0, 1)) else {
            panic!("contract stack split")
        };
        let mut bag = crate::tutorial_flags::inventory(&character.state().unwrap(), now);
        bag.sort_unstable();
        assert_eq!(bag, vec![(4, 31, 1), (65, 31, 1), (76, 498000109, 1)]);
    }

    #[test]
    #[ignore = "requires private staged 86 index"]
    fn starter86_owl_charm_quickbar_relog() {
        if !crate::starter86::enabled() {
            return;
        }
        let now = 1798300000;
        for (item, start, max) in [(51u32, 65u16, 0u16), (498100002, 16, 100)] {
            assert_eq!(crate::repair_catalog::max_durability(item).unwrap(), max);
            for target in 3u16..=8 {
                let mut s = fixture(json!([
                    [start, item, 1],
                    [17, 498100001, 1],
                    [69, 498000109, 1]
                ]));
                let row = &mut s.characters[0];
                row.level = 3;
                let mut state = row.state().unwrap();
                state["equipment"] = json!([]);
                state["adventure_item_expiry"] = json!({"69":[498000109,1798390000]});
                if max > 0 {
                    state["durability"] = json!({(start.to_string()):37});
                }
                row.state_json = state.to_string();
                let go = |r: &CharacterRecord, req| plan(&s, r, req, "Town", now).unwrap();
                let Plan::Changed {
                    character: held, ..
                } = go(&s.characters[0], request(start, item, target, u32::MAX, 1))
                else {
                    panic!("cannot move {item} to {target}")
                };
                let quick = crate::inventory::quickbar_updates(&s, &held, now).unwrap();
                assert_eq!(quick.len(), 1);
                assert_eq!(&quick[0][3..5], &target.to_le_bytes());
                assert_eq!(&quick[0][5..9], &item.to_le_bytes());
                assert_eq!(&quick[0][14..16], &max.to_le_bytes());
                if max > 0 {
                    assert_eq!(held.state().unwrap()["durability"][target.to_string()], 37);
                }
                assert!(!matches!(
                    go(&held, request(target, item, 121, 0, 0)),
                    Plan::Changed { .. }
                ));
                let mut after = s.clone();
                after.characters[0] = held;
                let Plan::Changed {
                    character: restored,
                    ..
                } = plan(
                    &after,
                    &after.characters[0],
                    request(target, item, start, 0, 0),
                    "Town",
                    now,
                )
                .unwrap()
                else {
                    panic!()
                };
                let mut actual = crate::tutorial_flags::inventory(&restored.state().unwrap(), now);
                let mut expected = crate::tutorial_flags::inventory(&state, now);
                actual.sort_unstable();
                expected.sort_unstable();
                assert_eq!(actual, expected);
                assert_eq!(restored.state().unwrap()["durability"], state["durability"]);
            }
        }
    }

    #[test]
    fn purchased_snake_skewer_is_held_use_only_not_new_custody() {
        assert!(!ordinary_recovery_move(10305900));
        assert!(!ordinary_custody_stack(10305900));
        assert!(!supported(10305900));
        assert!(!merge_material(10305900));
        for count in [1, 1000] {
            let state = json!({"inventory":[[65,10305900,count]]});
            assert!(ordinary_recovery_consumption_safe(
                &state,
                (65, 10305900, count)
            ));
        }
        let state = json!({"inventory":[[65,10305900,1001]]});
        assert!(!ordinary_recovery_consumption_safe(
            &state,
            (65, 10305900, 1001)
        ));
    }

    fn ordinary_move_case(item: u32) {
        let now = 1_800_000_000;
        assert!(ordinary_custody_stack(i64::from(item)));
        assert!(!ordinary_recovery_move(490008899));
        assert!(!merge_material(i64::from(item)));
        // The original count-zero drag exchanges these two actual stacks.
        // It is not a material auto-merge, purchase or recovery effect.
        let snapshot = fixture(json!([[65, item, 2], [66, item, 3], [67, 8474, 1]]));
        let original = snapshot.clone();
        let row = &snapshot.characters[0];
        let Plan::Changed {
            character,
            move_value,
            merged,
        } = plan(&snapshot, row, request(65, item, 66, item, 0), "Town", now).unwrap()
        else {
            panic!("source ordinary swap expected")
        };
        assert!(!merged && move_value == 0);
        let result = character.state().unwrap();
        assert_eq!(
            result["inventory"],
            json!([[65, item, 3], [66, item, 2], [67, 8474, 1]])
        );
        assert_eq!(result["gold"], 7);
        assert_eq!(result["cera"], 0);

        let mut moved = snapshot.clone();
        moved.characters[0] = character;
        let Plan::Changed {
            character,
            move_value,
            merged,
        } = plan(
            &moved,
            &moved.characters[0],
            request(65, item, 3, 0, 1),
            "Town",
            now,
        )
        .unwrap()
        else {
            panic!("source ordinary split into original quickbar expected")
        };
        assert!(!merged && move_value == 1);
        assert_eq!(
            character.state().unwrap()["inventory"],
            json!([[3, item, 1], [65, item, 2], [66, item, 2], [67, 8474, 1]])
        );

        moved.characters[0] = character;
        let Plan::Changed {
            character,
            move_value,
            merged,
        } = plan(
            &moved,
            &moved.characters[0],
            request(3, item, 66, item, 1),
            "Town",
            now,
        )
        .unwrap()
        else {
            panic!("source counted same-template merge expected")
        };
        assert!(!merged && move_value == 1);
        assert_eq!(
            character.state().unwrap()["inventory"],
            row.state().unwrap()["inventory"]
        );

        let Plan::Changed {
            character,
            move_value,
            merged,
        } = plan(&snapshot, row, request(65, item, 67, 8474, 0), "Town", now).unwrap()
        else {
            panic!("source ordinary different-stack swap expected")
        };
        assert!(!merged && move_value == 0);
        assert_eq!(
            character.state().unwrap()["inventory"],
            json!([[65, 8474, 1], [66, item, 3], [67, item, 2]])
        );
        assert_eq!(snapshot.characters, original.characters);
        assert_eq!(snapshot.globals, original.globals);
        assert_eq!(snapshot.revision, original.revision);

        for rejected in [
            request(65, item, 67, 8474, 1),
            request(65, item, 177, 0, 1),
            request(65, item, 66, item, 3),
        ] {
            assert!(matches!(
                plan(&snapshot, row, rejected, "Town", now).unwrap(),
                Plan::Reject(_)
            ));
        }
        assert!(matches!(
            plan(&snapshot, row, request(65, 8474, 66, item, 1), "Town", now).unwrap(),
            Plan::Reject(true)
        ));

        let full = fixture(json!([[65, item, 1], [66, item, i32::MAX]]));
        assert!(matches!(
            plan(
                &full,
                &full.characters[0],
                request(65, item, 66, item, 1),
                "Town",
                now
            )
            .unwrap(),
            Plan::Reject(_)
        ));
        for (key, value) in [
            ("inventory_locks", json!({"65":true})),
            ("inventory_locks", json!({"66":true})),
            ("adventure_item_expiry", json!({"65":[item,now+1]})),
        ] {
            let mut blocked = snapshot.clone();
            let mut state = blocked.characters[0].state().unwrap();
            state[key] = value;
            blocked.characters[0].state_json = state.to_string();
            let before = blocked.clone();
            assert!(matches!(
                plan(
                    &blocked,
                    &blocked.characters[0],
                    request(65, item, 66, item, 1),
                    "Town",
                    now
                )
                .unwrap(),
                Plan::Reject(_) | Plan::Unsupported
            ));
            assert_eq!(blocked.characters, before.characters);
            assert_eq!(blocked.globals, before.globals);
            assert_eq!(blocked.revision, before.revision);
        }
    }
    #[test]
    fn held_permanent_remy_ordinary_move_does_not_grant_or_auto_merge() {
        ordinary_move_case(2660671);
    }

    #[test]
    fn held_alchemy_products_ordinary_move_preserves_quantity_and_scope() {
        for item in [1110, 1111, 1116, 1117] {
            ordinary_move_case(item);
        }
    }

    #[test]
    fn held_group2_item_ordinary_move_preserves_quantity_and_scope() {
        ordinary_move_case(8);
    }

    #[test]
    fn held_standalone_cargo_tools_only_move_original_ordinary_stacks() {
        for item in [110, 68] {
            ordinary_move_case(item);
            assert!(!ordinary_recovery_move(i64::from(item)));
            assert!(!ordinary_recovery_consumption_safe(
                &json!({}),
                (65, i64::from(item), 1)
            ));
        }
    }

    #[test]
    fn held_durable_charms_preserve_original_zero_partial_and_implicit_maximum() {
        let now = 1_800_000_000;
        assert!(!durable_charm(400360008) && !durable_charm(400360028));
        for item in DURABLE_CHARM_IDS {
            assert!(!ordinary_gear(item) && !bare_title(item));
            assert_eq!(
                crate::repair_catalog::max_durability(item as u32).unwrap(),
                100
            );
            let mut snapshot = fixture(json!([
                [9, item, 1],
                [10, item, 1],
                [11, item, 1],
                [65, 1107, 2]
            ]));
            let mut state = snapshot.characters[0].state().unwrap();
            state["personal_cargo_items"] = json!([[7, item, 1]]);
            state["durability"] = json!({"9":0,"10":37,"131079":65});
            snapshot.characters[0].state_json = state.to_string();
            let original = snapshot.clone();
            let Plan::Changed {
                character,
                move_value,
                merged,
            } = plan(
                &snapshot,
                &snapshot.characters[0],
                request(9, item as u32, 10, item as u32, 1),
                "Town",
                now,
            )
            .unwrap()
            else {
                panic!("original same-template durable instances exchange")
            };
            assert_eq!((move_value, merged), (0, false));
            assert_eq!(character.state().unwrap()["inventory"], state["inventory"]);
            assert_eq!(
                character.state().unwrap()["durability"],
                json!({"9":37,"10":0,"131079":65})
            );
            snapshot.characters[0] = character;
            let Plan::Changed {
                character,
                move_value,
                merged,
            } = plan(
                &snapshot,
                &snapshot.characters[0],
                request(9, item as u32, 3, 0, 1),
                "Town",
                now,
            )
            .unwrap()
            else {
                panic!(
                    "original partial durability follows the same individual into the empty slot"
                )
            };
            assert_eq!((move_value, merged), (1, false));
            let moved = character.state().unwrap();
            assert_eq!(
                moved["inventory"],
                json!([[3, item, 1], [10, item, 1], [11, item, 1], [65, 1107, 2]])
            );
            assert_eq!(moved["durability"], json!({"3":37,"10":0,"131079":65}));
            snapshot.characters[0] = character;
            let Plan::Changed {
                character,
                move_value,
                merged,
            } = plan(
                &snapshot,
                &snapshot.characters[0],
                request(11, item as u32, 12, 0, 0),
                "Town",
                now,
            )
            .unwrap()
            else {
                panic!("implicit original maximum remains absent when moved")
            };
            assert_eq!((move_value, merged), (0, false));
            let final_state = character.state().unwrap();
            assert_eq!(final_state["durability"], moved["durability"]);
            assert_eq!(
                final_state["inventory"],
                json!([[3, item, 1], [10, item, 1], [12, item, 1], [65, 1107, 2]])
            );
            assert_eq!(
                final_state["personal_cargo_items"],
                state["personal_cargo_items"]
            );
            assert_eq!(final_state["gold"], state["gold"]);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
    }

    #[test]
    fn durable_charm_custody_rejects_unknown_or_out_of_scope_state() {
        let now = 1_800_000_000;
        let item = DURABLE_CHARM_IDS[0] as u32;
        let snapshot = fixture(json!([[9, item, 1], [10, 400330062, 1]]));
        let row = &snapshot.characters[0];
        for (req, phase) in [
            (request(9, item, 10, 400330062, 0), "Town"),
            (request(9, item, 11, 0, 2), "Town"),
            (request(9, item, 41, 0, 1), "Town"),
            (request(9, item, 11, 0, 1), "Dungeon"),
        ] {
            assert!(!matches!(
                plan(&snapshot, row, req, phase, now).unwrap(),
                Plan::Changed { .. }
            ));
        }
        for (key, value) in [
            ("inventory_locks", json!({"9":true})),
            ("inventory_locks", json!({"11":true})),
            ("durability", json!({"9":101})),
            ("durability", json!({"9":-1})),
            ("durability", json!({"9":37,"11":0})),
            ("durability", json!({" +9\0":37})),
            ("equipment_craft", json!({"9":{"Item":item}})),
            ("adventure_item_expiry", json!({"9":[item,now+60]})),
            ("skill_switch_cn", json!({})),
        ] {
            let mut blocked = snapshot.clone();
            let mut state = blocked.characters[0].state().unwrap();
            state[key] = value;
            blocked.characters[0].state_json = state.to_string();
            let before = blocked.clone();
            assert!(!matches!(
                plan(
                    &blocked,
                    &blocked.characters[0],
                    request(9, item, 11, 0, 1),
                    "Town",
                    now
                )
                .unwrap(),
                Plan::Changed { .. }
            ));
            assert_eq!(blocked.characters, before.characters);
            assert_eq!(blocked.globals, before.globals);
            assert_eq!(blocked.revision, before.revision);
        }
    }

    #[test]
    fn held_bare_title_only_repositions_individual_existing_rows() {
        let now = 1_800_000_000;
        let title = 400330062u32;
        assert!(bare_title(i64::from(title)) && !ordinary_gear(i64::from(title)));
        // Durable native charms are a distinct source-proven route, never
        // handled as the metadata-free title.
        assert!(!bare_title(400360007) && !bare_title(400360027));
        let mut snapshot = fixture(json!([[9, title, 1], [10, title, 1], [65, 1107, 1]]));
        let original = snapshot.clone();
        let Plan::Changed {
            character,
            move_value,
            merged,
        } = plan(
            &snapshot,
            &snapshot.characters[0],
            request(9, title, 3, 0, 1),
            "Town",
            now,
        )
        .unwrap()
        else {
            panic!("original bare title to explicitly selected legal empty slot")
        };
        assert_eq!((move_value, merged), (1, false));
        let state = character.state().unwrap();
        assert_eq!(
            state["inventory"],
            json!([[3, title, 1], [10, title, 1], [65, 1107, 1]])
        );
        assert_eq!(state["gold"], 7);
        assert_eq!(state["cera"], 0);
        assert_eq!(snapshot.characters, original.characters);
        snapshot.characters[0] = character;
        let Plan::Changed {
            character,
            move_value,
            merged,
        } = plan(
            &snapshot,
            &snapshot.characters[0],
            request(3, title, 10, title, 1),
            "Town",
            now,
        )
        .unwrap()
        else {
            panic!("same template still represents two independent instances")
        };
        assert_eq!((move_value, merged), (0, false));
        assert_eq!(character.state().unwrap()["inventory"], state["inventory"]);
        let Plan::Changed {
            character,
            move_value,
            merged,
        } = plan(
            &snapshot,
            &snapshot.characters[0],
            request(3, title, 9, 0, 0),
            "Town",
            now,
        )
        .unwrap()
        else {
            panic!("ordinary zero-count move into empty bag position")
        };
        assert_eq!((move_value, merged), (0, false));
        assert_eq!(
            character.state().unwrap()["inventory"],
            original.characters[0].state().unwrap()["inventory"]
        );

        for (request, phase) in [
            (request(3, title, 11, 0, 2), "Town"),
            (request(3, title, 65, 1107, 0), "Town"),
            (request(3, title, 41, 0, 0), "Town"),
            (request(3, title, 9, 0, 0), "Dungeon"),
        ] {
            assert!(!matches!(
                plan(&snapshot, &snapshot.characters[0], request, phase, now).unwrap(),
                Plan::Changed { .. }
            ));
        }
        for (key, value) in [
            ("inventory_locks", json!({"3":true})),
            ("inventory_locks", json!({"9":true})),
            ("durability", json!({" +3\0":1})),
            ("adventure_item_expiry", json!({"3":[title,now+60]})),
            ("change_ability", json!({"9":[title,1]})),
            ("skill_switch_cn", json!({})),
            ("unknown_slot_metadata", json!({"3":1})),
        ] {
            let mut blocked = snapshot.clone();
            let mut state = blocked.characters[0].state().unwrap();
            state[key] = value;
            blocked.characters[0].state_json = state.to_string();
            let before = blocked.clone();
            assert!(!matches!(
                plan(
                    &blocked,
                    &blocked.characters[0],
                    request(3, title, 9, 0, 1),
                    "Town",
                    now
                )
                .unwrap(),
                Plan::Changed { .. }
            ));
            assert_eq!(before.characters, blocked.characters);
            assert_eq!(before.globals, blocked.globals);
            assert_eq!(before.revision, blocked.revision);
        }
    }
}
