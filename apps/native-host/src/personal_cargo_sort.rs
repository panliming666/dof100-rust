//! C20 original personal-cargo ordering, with explicit scoped source-known
//! material compaction and metadata/expiry movement over canonical cargo keys.
use crate::{
    personal_cargo::{cargo_capacity, personal_cargo_body, rows},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::{BTreeSet, VecDeque};

type ItemStack = (i32, i64, i64);
type Mapping = Vec<(i32, i32)>;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) fn redirect_material(item: i64) -> bool {
    matches!(item, 3027 | 3028 | 3030 | 3142 | 3151 | 3156)
        || crate::plain_material_catalog::lookup(item).is_some()
}
pub(crate) fn material_stack_capacity(item: i64) -> i64 {
    crate::plain_material_catalog::lookup(item).map_or(i64::from(i32::MAX), |entry| entry.capacity)
}
pub(crate) fn exact_triple(state: &Value, cargo: bool, stack: ItemStack) -> bool {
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
pub(crate) fn slot_evidence(state: &Value, key: i32) -> bool {
    if crate::campaign86::k_profile() {
        return crate::main_bag_moves::growth_slot_evidence(state, key);
    }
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
            ) && (same(name, key) || (value.is_array() || value.is_object()) && nested(value, key))
        })
    })
}
pub(crate) fn unmapped(state: &Value, cargo: bool) -> bool {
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
fn redirect_safe(state: &Value, cargo: bool, stack: ItemStack) -> bool {
    let key = if cargo { 131072 + stack.0 } else { stack.0 };
    redirect_material(stack.1)
        && stack.2 > 0
        && stack.2 <= material_stack_capacity(stack.1)
        && cargo
        && !unmapped(state, cargo)
        && !crate::tutorial_flags::locked(state, key)
        && exact_triple(state, cargo, stack)
        && !slot_evidence(state, key)
}

fn ordinary_recovery(item: i64) -> bool {
    matches!(
        item,
        8 | 8474 | 1107 | 1113 | 2660671 | 1110 | 1111 | 1116 | 1117
    )
}
// Already-held standalone warehouse tools only. This sorter never invokes
// their use/expansion rules or admits another item classification.
fn ordinary_cargo_tool_sort(item: i64) -> bool {
    matches!(item, 110 | 68)
}
// Exactly the previously observed material families in the fixed-source A/B
// matrix, not the complete plain-material catalog.
const TOOL_MATERIAL_SORT_IDS: [i64; 8] = [3027, 3028, 3030, 3142, 3151, 3156, 2680313, 3227];
fn ordinary_tool_material_sort(item: i64) -> bool {
    TOOL_MATERIAL_SORT_IDS.contains(&item)
}
fn tool_material_capacity(item: i64) -> Option<i64> {
    if !ordinary_tool_material_sort(item) {
        return None;
    }
    let entry = crate::plain_material_catalog::lookup(item)?;
    let expected_start = if item == 3227 { 233 } else { 121 };
    let expected_capacity = if item == 2680313 {
        1_000
    } else {
        i64::from(i32::MAX)
    };
    (entry.start == expected_start && entry.capacity == expected_capacity)
        .then_some(expected_capacity)
}
// The additional mixed scope is exactly the twelve already-held templates
// independently observed in the fixed source. With no tool present, the
// original title/recovery/material behavior is unaffected.
fn ordinary_cargo_tool_mixed_sort(item: i64) -> bool {
    ordinary_cargo_tool_sort(item)
        || matches!(
            item,
            8 | 8474 | 1107 | 1113 | 2660671 | 1110 | 1111 | 1116 | 1117 | 400330062
        )
}
fn supported(item: i64) -> bool {
    crate::main_bag_moves::growth_stack(item).is_some()
        || crate::main_bag_moves::growth_gear(item)
        || redirect_material(item)
        || ordinary_recovery(item)
        || ordinary_cargo_tool_sort(item)
        || matches!(item, 1065 | 3610 | 3619 | 6002 | 6004 | 10002610 | 10002617)
        || crate::period_inventory::classify(item) != 0
        || crate::ordinary_armor_catalog::lookup(item).is_some()
        || crate::main_bag_moves::bare_title(item)
        || crate::main_bag_moves::durable_charm(item)
}
// The existing source stable order applies to these ordinary stacks, not
// the material coalescer. Require original, unambiguous rows and preserve
// every locked entry; never discard an invisible/raw destination or attributes.
fn recovery_sort_safe(state: &Value, ordered: &[ItemStack], mapping: &Mapping) -> bool {
    exact_ordinary_stack_sort_safe(state, ordered, mapping, ordinary_recovery)
}

fn exact_ordinary_stack_sort_safe(
    state: &Value,
    ordered: &[ItemStack],
    mapping: &Mapping,
    accepts: impl Fn(i64) -> bool,
) -> bool {
    if !ordered.iter().any(|r| accepts(r.1)) {
        return true;
    }
    if unmapped(state, true)
        || state["personal_cargo_items"]
            .as_array()
            .is_none_or(|raw| raw.len() != ordered.len())
        || ordered.iter().any(|r| !exact_triple(state, true, *r))
    {
        return false;
    }
    let mut opaque = state.clone();
    let Some(root) = opaque.as_object_mut() else {
        return false;
    };
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        if state
            .get(name)
            .is_some_and(|v| !v.is_null() && !v.is_object())
        {
            return false;
        }
        root.shift_remove(name);
    }
    ordered.iter().filter(|r| accepts(r.1)).all(|r| {
        let from = 131072 + r.0;
        let Some(to) = mapping
            .iter()
            .find_map(|(source, target)| (*source == from).then_some(*target))
        else {
            return false;
        };
        r.2 > 0
            && r.2 <= i64::from(i32::MAX)
            && crate::period_inventory::classify(r.1) == 0
            && (!crate::tutorial_flags::locked(state, from) || from == to)
            && !slot_evidence(&opaque, from)
            && !slot_evidence(&opaque, to)
    })
}
// The fixed source additionally proved clean mixed rows from exactly the
// two tools, nine ordinary recovery templates, and the bare title. Other
// combinations or opaque state remain unsupported.
fn cargo_tool_sort_safe(
    state: &Value,
    ordered: &[ItemStack],
    mapping: &Mapping,
    merged: bool,
) -> bool {
    if !ordered.iter().any(|r| ordinary_cargo_tool_sort(r.1)) {
        return true;
    }
    if merged
        || ordered.iter().any(|r| !ordinary_cargo_tool_mixed_sort(r.1))
        || !tool_sort_metadata_safe(state)
    {
        return false;
    }
    exact_ordinary_stack_sort_safe(state, ordered, mapping, ordinary_cargo_tool_sort)
}

fn tool_sort_metadata_safe(state: &Value) -> bool {
    if state
        .get("personal_cargo_expansion_stage")
        .is_some_and(|value| {
            value
                .as_i64()
                .is_none_or(|stage| !(0..=16).contains(&stage))
        })
    {
        return false;
    }
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        if state
            .get(name)
            .filter(|v| !v.is_null())
            .is_some_and(|value| {
                value.as_object().is_none_or(|map| {
                    map.keys().any(|key| {
                        key.parse::<i32>()
                            .ok()
                            .is_none_or(|n| n < 0 || n.to_string() != *key)
                    })
                })
            })
        {
            return false;
        }
    }
    true
}

// A separate source-proven combination. Never broaden the previous twelve
// template scope or permit metadata on merged/deleted material positions.
fn tool_material_sort_safe(
    state: &Value,
    ordered: &[ItemStack],
    compact: &[ItemStack],
    prior: &Mapping,
    mapping: &Mapping,
) -> bool {
    exact_material_mix_safe(
        state,
        ordered,
        compact,
        prior,
        mapping,
        ordinary_cargo_tool_sort,
        i64::from(i32::MAX),
    )
}

// Shared physical conservation checks for the two isolated known-material
// mixtures. Each caller has a separate exact companion class and count cap.
fn exact_material_mix_safe(
    state: &Value,
    ordered: &[ItemStack],
    compact: &[ItemStack],
    prior: &Mapping,
    mapping: &Mapping,
    companion: impl Fn(i64) -> bool,
    companion_cap: i64,
) -> bool {
    if !tool_sort_metadata_safe(state)
        || ordered
            .iter()
            .any(|r| !ordinary_tool_material_sort(r.1) && !companion(r.1))
        || !exact_ordinary_stack_sort_safe(state, ordered, prior, |_| true)
        || ordered.iter().chain(compact.iter()).any(|r| {
            if companion(r.1) {
                r.2 <= 0 || r.2 > companion_cap
            } else {
                tool_material_capacity(r.1).is_none_or(|cap| r.2 <= 0 || r.2 > cap)
            }
        })
    {
        return false;
    }
    let mut opaque = state.clone();
    let Some(root) = opaque.as_object_mut() else {
        return false;
    };
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        root.shift_remove(name);
    }
    for &(from, to) in mapping {
        if slot_evidence(&opaque, from)
            || slot_evidence(&opaque, to)
            || (crate::tutorial_flags::locked(state, from) && from != to)
        {
            return false;
        }
    }
    material_mix_conserves(state, ordered, compact, companion)
}

fn material_mix_conserves(
    state: &Value,
    ordered: &[ItemStack],
    compact: &[ItemStack],
    companion: impl Fn(i64) -> bool,
) -> bool {
    // Only the exact confirmed materials may coalesce, independently at
    // each source limit. Companion and locked material rows remain exact.
    if ordered.iter().any(|old| {
        (companion(old.1) || crate::tutorial_flags::locked(state, 131072 + old.0))
            && !compact.contains(old)
    }) {
        return false;
    }
    if compact
        .iter()
        .any(|row| companion(row.1) && !ordered.contains(row))
    {
        return false;
    }
    let total = |rows: &[ItemStack], item| {
        rows.iter()
            .filter(|r| r.1 == item)
            .map(|r| i128::from(r.2))
            .sum::<i128>()
    };
    TOOL_MATERIAL_SORT_IDS
        .iter()
        .all(|&item| total(ordered, item) == total(compact, item))
}

fn material_mix_title(item: i64) -> bool {
    item == 400330062 && crate::main_bag_moves::bare_title(item)
}

// Independent source-proven bare individual title + known ordinary
// materials; do not admit tools, recovery, or durable/opaque instances.
// The original title's stricter clean-position guard applies to every
// old and new material/title source and target key, including dropped rows.
fn title_material_sort_safe(
    state: &Value,
    ordered: &[ItemStack],
    compact: &[ItemStack],
    prior: &Mapping,
    mapping: &Mapping,
) -> bool {
    if !exact_material_mix_safe(
        state,
        ordered,
        compact,
        prior,
        mapping,
        material_mix_title,
        1,
    ) {
        return false;
    }
    let mut neutral = state.clone();
    let Some(root) = neutral.as_object_mut() else {
        return false;
    };
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        root.shift_remove(name);
    }
    let mut keys = Vec::new();
    for &(from, to) in prior.iter().chain(mapping.iter()) {
        if from != to
            && (crate::tutorial_flags::locked(state, from)
                || crate::tutorial_flags::locked(state, to))
        {
            return false;
        }
        keys.extend([from, to]);
    }
    crate::main_bag_moves::bare_title_positions_clean(&neutral, &keys)
}

fn material_mix_charm(item: i64) -> bool {
    matches!(
        item,
        400360007
            | 400360011
            | 400360012
            | 400360018
            | 400360019
            | 400360020
            | 400360021
            | 400360022
            | 400360023
            | 400360024
            | 400360025
            | 400360026
            | 400360027
    ) && crate::main_bag_moves::durable_charm(item)
}

// The fixed-source four layouts admit only original known material rows
// and the thirteen ordinary durable charm instances. Unlike the clean
// title/tool modes, the original legitimate charm durability can make
// source compaction fall back to the unmerged stable mapping. Validate
// all original keys, including dropped material sources and both maps,
// on the same original lock-neutral image, never treating dirt as a charm.
fn charm_material_sort_safe(
    state: &Value,
    ordered: &[ItemStack],
    compact: &[ItemStack],
    prior: &Mapping,
    mapping: &Mapping,
) -> bool {
    if !tool_sort_metadata_safe(state)
        || state["personal_cargo_items"]
            .as_array()
            .is_none_or(|raw| raw.len() != ordered.len())
        || ordered
            .iter()
            .any(|r| !exact_triple(state, true, *r) || crate::period_inventory::classify(r.1) != 0)
        || ordered.iter().chain(compact.iter()).any(|r| {
            if material_mix_charm(r.1) {
                r.2 != 1 || crate::repair_catalog::max_durability(r.1 as u32).ok() != Some(100)
            } else {
                tool_material_capacity(r.1).is_none_or(|cap| r.2 <= 0 || r.2 > cap)
            }
        })
        || !material_mix_conserves(state, ordered, compact, material_mix_charm)
    {
        return false;
    }
    let mut neutral = state.clone();
    let Some(root) = neutral.as_object_mut() else {
        return false;
    };
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        root.shift_remove(name);
    }
    let mut keys = BTreeSet::new();
    for &(from, to) in prior.iter().chain(mapping.iter()) {
        if from != to
            && (crate::tutorial_flags::locked(state, from)
                || crate::tutorial_flags::locked(state, to))
        {
            return false;
        }
        keys.extend([from, to]);
    }
    let mut durable_or_vacant = Vec::new();
    let mut material_keys = Vec::new();
    for key in keys {
        let item = ordered
            .iter()
            .find(|r| 131072 + r.0 == key)
            .map_or(0, |r| r.1);
        if item == 0 || material_mix_charm(item) {
            durable_or_vacant.push((key, item));
        } else {
            material_keys.push(key);
        }
    }
    crate::main_bag_moves::durable_charm_positions_clean(&neutral, &durable_or_vacant)
        && crate::main_bag_moves::bare_title_positions_clean(&neutral, &material_keys)
}

// The ordinary bare title is independent of the worn/other instance
// catalogs. Preserve the existing clean recovery-only combination;
// admit tools only in the verified twelve-template mixed scope; never coalesce the title,
// interpret a positional attribute or move a locked original cell.
fn title_sort_safe(state: &Value, ordered: &[ItemStack], mapping: &Mapping, merged: bool) -> bool {
    if !ordered
        .iter()
        .any(|r| crate::main_bag_moves::bare_title(r.1))
    {
        return true;
    }
    let tool_mix = ordered.iter().any(|r| ordinary_cargo_tool_sort(r.1));
    if (tool_mix && ordered.iter().any(|r| !ordinary_cargo_tool_mixed_sort(r.1)))
        || merged
        || unmapped(state, true)
        || state["personal_cargo_items"]
            .as_array()
            .is_none_or(|rows| rows.len() != ordered.len())
        || ordered.iter().any(|r| {
            !exact_triple(state, true, *r)
                || if crate::main_bag_moves::bare_title(r.1) {
                    r.2 != 1 || crate::period_inventory::classify(r.1) != 0
                } else {
                    !(ordinary_recovery(r.1) || (tool_mix && ordinary_cargo_tool_sort(r.1)))
                }
        })
    {
        return false;
    }
    let mut neutral = state.clone();
    let Some(root) = neutral.as_object_mut() else {
        return false;
    };
    // The existing map_rows derives lock anchors from the actual original
    // row; remove only validated lock maps from the metadata evidence view.
    // Their original physical records are kept exactly during the save.
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        if let Some(value) = state.get(name).filter(|v| !v.is_null()) {
            let Some(map) = value.as_object() else {
                return false;
            };
            if map.keys().any(|key| {
                key.parse::<i32>()
                    .ok()
                    .is_none_or(|n| n < 0 || n.to_string() != *key)
            }) {
                return false;
            }
        }
        root.shift_remove(name);
    }
    let mut keys = Vec::new();
    for &(from, to) in mapping {
        if (crate::tutorial_flags::locked(state, from) || crate::tutorial_flags::locked(state, to))
            && from != to
        {
            return false;
        }
        keys.extend([from, to]);
    }
    crate::main_bag_moves::bare_title_positions_clean(&neutral, &keys)
}
// Only the thirteen already observed durable charms, as individual clean
// rows. Locked original slots stay anchored; absent durability remains absent.
fn durable_charm_sort_safe(
    state: &Value,
    ordered: &[ItemStack],
    mapping: &Mapping,
    merged: bool,
) -> bool {
    if merged
        || state
            .get("personal_cargo_expansion_stage")
            .is_some_and(|v| v.as_i64().is_none_or(|stage| !(0..=16).contains(&stage)))
        || state["personal_cargo_items"]
            .as_array()
            .is_none_or(|rows| rows.len() != ordered.len())
        || ordered.iter().any(|r| {
            !crate::main_bag_moves::durable_charm(r.1) || r.2 != 1 || !exact_triple(state, true, *r)
        })
    {
        return false;
    }
    let mut neutral = state.clone();
    let Some(root) = neutral.as_object_mut() else {
        return false;
    };
    // Locks are the existing original anchors, not transferable attributes.
    // Remove only canonical maps in this checking copy, never in the save.
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        if let Some(v) = state.get(name).filter(|v| !v.is_null()) {
            let Some(map) = v.as_object() else {
                return false;
            };
            if map.keys().any(|key| {
                key.parse::<i32>()
                    .ok()
                    .is_none_or(|n| n < 0 || n.to_string() != *key)
            }) {
                return false;
            }
        }
        root.shift_remove(name);
    }
    let mut keys = BTreeSet::new();
    for &(from, to) in mapping {
        if from != to
            && (crate::tutorial_flags::locked(state, from)
                || crate::tutorial_flags::locked(state, to))
        {
            return false;
        }
        keys.extend([from, to]);
    }
    let positions = keys
        .into_iter()
        .map(|key| {
            let item = ordered
                .iter()
                .find(|r| 131072 + r.0 == key)
                .map_or(0, |r| r.1);
            (key, item)
        })
        .collect::<Vec<_>>();
    crate::main_bag_moves::durable_charm_positions_clean(&neutral, &positions)
}

// Composition of the existing clean ordinary and durable scopes. Attribute
// evidence belongs to the ORIGINAL occupant of each source/destination key;
// a destination currently occupied by a charm may hold that charm's original
// durability, but no ordinary or vacant original position may have one.
fn mixed_known_charm_sort_safe(
    state: &Value,
    ordered: &[ItemStack],
    mapping: &Mapping,
    merged: bool,
) -> bool {
    if merged
        || state
            .get("personal_cargo_expansion_stage")
            .is_some_and(|v| v.as_i64().is_none_or(|stage| !(0..=16).contains(&stage)))
        || state["personal_cargo_items"]
            .as_array()
            .is_none_or(|rows| rows.len() != ordered.len())
        || ordered.iter().any(|r| {
            !exact_triple(state, true, *r)
                || crate::period_inventory::classify(r.1) != 0
                || if crate::main_bag_moves::durable_charm(r.1)
                    || crate::main_bag_moves::bare_title(r.1)
                {
                    r.2 != 1
                } else {
                    !ordinary_cargo_tool_mixed_sort(r.1)
                        || !(1..=i64::from(i32::MAX)).contains(&r.2)
                }
        })
    {
        return false;
    }
    let mut neutral = state.clone();
    let Some(root) = neutral.as_object_mut() else {
        return false;
    };
    for name in ["inventory_locks", "equipment_lock", "sort_lock"] {
        if let Some(value) = state.get(name).filter(|v| !v.is_null()) {
            let Some(map) = value.as_object() else {
                return false;
            };
            if map.keys().any(|key| {
                key.parse::<i32>()
                    .ok()
                    .is_none_or(|n| n < 0 || n.to_string() != *key)
            }) {
                return false;
            }
        }
        root.shift_remove(name);
    }
    let mut keys = BTreeSet::new();
    for &(from, to) in mapping {
        if from != to
            && (crate::tutorial_flags::locked(state, from)
                || crate::tutorial_flags::locked(state, to))
        {
            return false;
        }
        keys.extend([from, to]);
    }
    let mut durable_or_vacant = Vec::new();
    let mut ordinary_keys = Vec::new();
    for key in keys {
        let item = ordered
            .iter()
            .find(|r| 131072 + r.0 == key)
            .map_or(0, |r| r.1);
        if item == 0 || crate::main_bag_moves::durable_charm(item) {
            durable_or_vacant.push((key, item));
        } else {
            ordinary_keys.push(key);
        }
    }
    // Both validators operate on the SAME original lock-neutral image,
    // never on a staged row or a row with attributes stripped for admission.
    // The durable helper alone permits known original durability values.
    crate::main_bag_moves::durable_charm_positions_clean(&neutral, &durable_or_vacant)
        && crate::main_bag_moves::bare_title_positions_clean(&neutral, &ordinary_keys)
}

// Ordinary gear is a single, exact original instance. Sorting may only
// relocate known maps, never interpret unknown position-linked metadata.
fn gear_sort_safe(state: &Value, ordered: &[ItemStack], mapping: &Mapping, now: i64) -> bool {
    let gear = ordered
        .iter()
        .filter(|r| crate::main_bag_moves::ordinary_gear(r.1))
        .collect::<Vec<_>>();
    if gear.is_empty() {
        return true;
    }
    let mut opaque = state.clone();
    let Some(root) = opaque.as_object_mut() else {
        return false;
    };
    const ATTRS: [&str; 5] = [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ];
    for name in ATTRS
        .into_iter()
        .chain(["inventory_locks", "equipment_lock", "sort_lock"])
    {
        if state
            .get(name)
            .is_some_and(|v| !v.is_null() && !v.is_object())
        {
            return false;
        }
        root.shift_remove(name);
    }
    for &stack in gear {
        let from = 131072 + stack.0;
        let Some(to) = mapping.iter().find_map(|(f, t)| (*f == from).then_some(*t)) else {
            return false;
        };
        if stack.2 != 1 || !exact_triple(state, true, stack) {
            return false;
        }
        if from == to {
            continue;
        }
        if unmapped(state, true) || slot_evidence(&opaque, from) || slot_evidence(&opaque, to) {
            return false;
        }
        if let Some(craft) = state["equipment_craft"]
            .get(from.to_string())
            .filter(|v| !v.is_null())
            && (craft["Item"].as_i64() != Some(stack.1)
                || crate::ordinary_gear_wear::unsupported_options(craft)
                || craft
                    .get("GrowthUntil")
                    .is_some_and(|v| !v.is_null() && v.as_i64().is_none_or(|n| n > 0)))
        {
            return false;
        }
        if let Some(expiry) = state["adventure_item_expiry"]
            .get(from.to_string())
            .filter(|v| !v.is_null())
            && !expiry.as_array().is_some_and(|a| {
                a.len() == 2
                    && a[0].as_i64() == Some(stack.1)
                    && a[1].as_i64().is_some_and(|n| n > now)
            })
        {
            return false;
        }
        // No clearing stale/unknown raw row or attribute at an empty target.
        if !mapping.iter().any(|(f, _)| *f == to)
            && (state["personal_cargo_items"].as_array().is_none_or(|rows| {
                rows.iter()
                    .any(|r| r.get(0).and_then(Value::as_i64) == Some(i64::from(to - 131072)))
            }) || ATTRS.iter().any(|name| {
                state[*name]
                    .get(to.to_string())
                    .is_some_and(|v| !v.is_null())
            }))
        {
            return false;
        }
    }
    true
}
fn map_rows(state: &Value, items: &[ItemStack], capacity: i32) -> Result<Mapping, StoreError> {
    let mut available = (0..capacity)
        .filter(|slot| !crate::tutorial_flags::locked(state, 131072 + slot))
        .collect::<VecDeque<_>>();
    items
        .iter()
        .map(|r| {
            let source = 131072 + r.0;
            let dest = if crate::tutorial_flags::locked(state, source) {
                source
            } else {
                131072 + available.pop_front().ok_or_else(invalid)?
            };
            Ok((source, dest))
        })
        .collect()
}
fn dest(mapping: &Mapping, key: i32) -> Result<i32, StoreError> {
    mapping
        .iter()
        .find(|(from, _)| *from == key)
        .map(|(_, to)| *to)
        .ok_or_else(invalid)
}
fn compact_plain(state: &Value, ordered: &[ItemStack]) -> (Vec<ItemStack>, bool) {
    if unmapped(state, true) {
        return (ordered.to_vec(), false);
    }
    let safe = ordered
        .iter()
        .copied()
        .filter(|r| redirect_safe(state, true, *r))
        .map(|r| r.0)
        .collect::<BTreeSet<_>>();
    if safe.len() < 2 {
        return (ordered.to_vec(), false);
    }
    let mut compact: Vec<ItemStack> = Vec::new();
    let mut merged = false;
    for &raw in ordered {
        let mut item = raw;
        if let Some(prev) = compact.last_mut()
            && prev.1 == item.1
            && safe.contains(&prev.0)
            && safe.contains(&item.0)
        {
            let space = material_stack_capacity(item.1) - prev.2;
            if space > 0 {
                let quantity = space.min(item.2);
                prev.2 += quantity;
                item.2 -= quantity;
                merged = true;
            }
        }
        if item.2 > 0 {
            compact.push(item);
        }
    }
    if merged {
        (compact, true)
    } else {
        (ordered.to_vec(), false)
    }
}
fn safe_compacted(
    state: &Value,
    ordered: &[ItemStack],
    compact: &[ItemStack],
    prior: &Mapping,
    next: &Mapping,
) -> Result<bool, StoreError> {
    for item in compact {
        let from = 131072 + item.0;
        let to = dest(next, from)?;
        let old = ordered.iter().find(|r| r.0 == item.0).ok_or_else(invalid)?;
        if (old.2 != item.2 || to != dest(prior, from)?)
            && (slot_evidence(state, from) || slot_evidence(state, to))
        {
            return Ok(false);
        }
    }
    Ok(true)
}
fn move_attributes(
    original: &Value,
    next: &mut Value,
    mapping: &Mapping,
) -> Result<(), StoreError> {
    // Source ClearBagPosition only moves the four known craft maps. Cargo
    // canonical slots are distinct from worn positions, so no worn rehome.
    for &(_, target) in mapping {
        if mapping.iter().any(|(source, _)| *source == target) {
            continue;
        }
        for key in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            let Some(map) = next.get_mut(key).filter(|v| !v.is_null()) else {
                continue;
            };
            let map = map.as_object_mut().ok_or_else(invalid)?;
            let target = target.to_string();
            if map.get(&target).is_some_and(|v| !v.is_null()) {
                map.remove(&target);
            }
        }
    }
    for key in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        let Some(map) = next.get_mut(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let map = map.as_object_mut().ok_or_else(invalid)?;
        let values = mapping
            .iter()
            .map(|(source, _)| {
                map.get(&source.to_string())
                    .filter(|v| !v.is_null())
                    .cloned()
            })
            .collect::<Vec<_>>();
        for (source, _) in mapping {
            map.remove(&source.to_string());
        }
        for ((_, target), value) in mapping.iter().zip(values) {
            if let Some(v) = value {
                map.insert(target.to_string(), v);
            }
        }
    }
    if original.get("adventure_item_expiry").is_some()
        || next.get("adventure_item_expiry").is_some()
    {
        if next.get("adventure_item_expiry").is_none_or(Value::is_null) {
            next["adventure_item_expiry"] = json!({});
        }
        let map = next["adventure_item_expiry"]
            .as_object_mut()
            .ok_or_else(invalid)?;
        for (source, _) in mapping {
            map.remove(&source.to_string());
        }
        for (source, target) in mapping {
            if let Some(value) = original["adventure_item_expiry"]
                .get(source.to_string())
                .filter(|v| !v.is_null())
            {
                map.insert(target.to_string(), value.clone());
            } else {
                map.remove(&target.to_string());
            }
        }
        if map.is_empty() {
            next.as_object_mut()
                .ok_or_else(invalid)?
                .remove("adventure_item_expiry");
        }
    }
    Ok(())
}
pub enum Plan {
    Unsupported,
    Rejected,
    NoChange,
    Save(CharacterRecord),
}
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    order: u32,
    now: i64,
) -> Result<Plan, StoreError> {
    if order != 0 {
        return Ok(Plan::Rejected);
    }
    let state = crate::selection_switch::commit_view(snapshot, row)?;
    let mut ordered = rows(&state, now)?;
    let capacity = i32::from(cargo_capacity(&state));
    if ordered.len() > capacity as usize
        || ordered.iter().any(|r| r.0 < 0 || r.0 >= capacity)
        || ordered.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != ordered.len()
    {
        return Ok(Plan::Rejected);
    }
    if ordered.iter().any(|r| !supported(r.1)) {
        return Ok(Plan::Unsupported);
    }
    let tool_sort = ordered.iter().any(|r| ordinary_cargo_tool_sort(r.1));
    let mixed_tool_material = tool_sort && ordered.iter().any(|r| ordinary_tool_material_sort(r.1));
    let mixed_title_material = ordered.iter().any(|r| material_mix_title(r.1))
        && ordered.iter().any(|r| ordinary_tool_material_sort(r.1));
    let charm_sort = ordered
        .iter()
        .any(|r| crate::main_bag_moves::durable_charm(r.1));
    let mixed_charm = charm_sort
        && ordered
            .iter()
            .any(|r| !crate::main_bag_moves::durable_charm(r.1));
    let mixed_charm_material =
        charm_sort && ordered.iter().any(|r| ordinary_tool_material_sort(r.1));
    if (tool_sort || charm_sort || mixed_title_material)
        && ((mixed_title_material
            && (tool_sort
                || charm_sort
                || ordered
                    .iter()
                    .any(|r| !material_mix_title(r.1) && !ordinary_tool_material_sort(r.1))))
            || (mixed_charm_material
                && (tool_sort
                    || mixed_title_material
                    || ordered
                        .iter()
                        .any(|r| !material_mix_charm(r.1) && !ordinary_tool_material_sort(r.1))))
            || (mixed_charm
                && !mixed_charm_material
                && ordered.iter().any(|r| {
                    !crate::main_bag_moves::durable_charm(r.1)
                        && !ordinary_cargo_tool_mixed_sort(r.1)
                }))
            || (!mixed_charm
                && tool_sort
                && ordered.iter().any(|r| {
                    if mixed_tool_material {
                        !ordinary_tool_material_sort(r.1) && !ordinary_cargo_tool_sort(r.1)
                    } else {
                        !ordinary_cargo_tool_mixed_sort(r.1)
                    }
                }))
            || row.account_id != snapshot.account.id
            || snapshot
                .characters
                .iter()
                .filter(|r| r.id == row.id)
                .count()
                != 1
            || !snapshot.characters.iter().any(|current| current == row)
            || crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id))
    {
        return Ok(Plan::Unsupported);
    }
    ordered.sort_by_key(|r| (r.1, r.0));
    let prior = match map_rows(&state, &ordered, capacity) {
        Ok(value) => value,
        Err(_) if tool_sort || charm_sort || mixed_title_material => return Ok(Plan::Unsupported),
        Err(error) => return Err(error),
    };
    let (mut compact, mut merged) = compact_plain(&state, &ordered);
    let mut mapping = if merged {
        map_rows(&state, &compact, capacity)?
    } else {
        prior.clone()
    };
    if merged && !safe_compacted(&state, &ordered, &compact, &prior, &mapping)? {
        merged = false;
        compact = ordered.clone();
        mapping = prior.clone();
    }
    if mixed_charm_material {
        if !charm_material_sort_safe(&state, &ordered, &compact, &prior, &mapping) {
            return Ok(Plan::Unsupported);
        }
    } else if mixed_title_material {
        if !title_material_sort_safe(&state, &ordered, &compact, &prior, &mapping) {
            return Ok(Plan::Unsupported);
        }
    } else if mixed_tool_material {
        if !tool_material_sort_safe(&state, &ordered, &compact, &prior, &mapping) {
            return Ok(Plan::Unsupported);
        }
    } else if mixed_charm {
        if !mixed_known_charm_sort_safe(&state, &ordered, &mapping, merged) {
            return Ok(Plan::Unsupported);
        }
    } else {
        if !cargo_tool_sort_safe(&state, &ordered, &mapping, merged)
            || (charm_sort && !durable_charm_sort_safe(&state, &ordered, &mapping, merged))
        {
            return Ok(Plan::Unsupported);
        }
        if !recovery_sort_safe(&state, &ordered, &mapping)
            || !gear_sort_safe(&state, &ordered, &mapping, now)
            || !title_sort_safe(&state, &ordered, &mapping, merged)
        {
            return Ok(Plan::Rejected);
        }
    }
    if !merged && mapping.iter().all(|(from, to)| from == to) {
        return Ok(Plan::NoChange);
    }
    let mapped = compact
        .iter()
        .map(|r| Ok((dest(&mapping, 131072 + r.0)? - 131072, r.1, r.2)))
        .collect::<Result<Vec<_>, StoreError>>()?;
    let mut next = state.clone();
    next["personal_cargo_items"] = json!(mapped);
    if move_attributes(&state, &mut next, &mapping).is_err() {
        return Ok(if tool_sort || charm_sort || mixed_title_material {
            Plan::Unsupported
        } else {
            Plan::Rejected
        });
    }
    if !mixed_charm
        && (tool_sort
            || ordered
                .iter()
                .any(|r| crate::main_bag_moves::bare_title(r.1)))
    {
        let mut original = state.clone();
        let mut candidate = next.clone();
        original
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("personal_cargo_items");
        candidate
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("personal_cargo_items");
        let mut actual = rows(&next, now)?;
        let mut expected = mapped.clone();
        actual.sort_unstable();
        expected.sort_unstable();
        if original != candidate || actual != expected {
            return Ok(Plan::Rejected);
        }
    }
    if charm_sort {
        let slots = mapping
            .iter()
            .chain(prior.iter().filter(|_| mixed_charm_material))
            .flat_map(|&(from, to)| [from - 131072, to - 131072])
            .collect::<Vec<_>>();
        let mut actual = rows(&next, now)?;
        let mut expected = mapped.clone();
        actual.sort_unstable();
        expected.sort_unstable();
        if actual != expected
            || !crate::main_bag_moves::durable_charm_unchanged(&state, &next, &[], &slots, &mapping)
        {
            return Ok(Plan::Rejected);
        }
    }
    let candidate = crate::ordinary3_pickup::commit_candidate(snapshot, row, next, now)?;
    if (charm_sort || mixed_tool_material || mixed_title_material)
        && personal_cargo_body(&candidate, now).is_err()
    {
        return Ok(Plan::Rejected);
    }
    Ok(Plan::Save(candidate))
}
fn sort_field(body: &[u8], at: &mut usize, tag: u8) -> Option<u32> {
    if *body.get(*at)? != tag {
        return None;
    }
    *at += 1;
    let mut result = 0u32;
    for shift in [0, 7, 14, 21, 28] {
        let x = *body.get(*at)?;
        *at += 1;
        if shift == 28 && x > 15 {
            return None;
        }
        result |= u32::from(x & 127) << shift;
        if x < 128 {
            return Some(result);
        }
    }
    None
}
/// A recognized list-2 request can fail after its list field. Other sorting
/// lists are outside this module; do not pretend they have been implemented.
pub fn request(body: &[u8]) -> Option<Option<u32>> {
    if !(10..=22).contains(&body.len())
        || u32::from_le_bytes(body[..4].try_into().ok()?) as usize != body.len() - 4
    {
        return None;
    }
    let mut at = 4;
    if sort_field(body, &mut at, 16) != Some(2) {
        return None;
    }
    if sort_field(body, &mut at, 24).is_none() {
        return Some(None);
    }
    let order = sort_field(body, &mut at, 32);
    Some(order.filter(|_| at == body.len()))
}
pub struct SortResult {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn ack(ok: bool) -> EntryPacket {
    let mut body = vec![u8::from(ok)];
    if !ok {
        body.extend(0u16.to_le_bytes());
    }
    body.extend(4u32.to_le_bytes());
    body.extend([8, 2, 16, 0]);
    EntryPacket {
        class: 1,
        opcode: 20,
        body,
        compressed: false,
    }
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    phase: &str,
    order: Option<u32>,
    now: i64,
) -> Result<Option<SortResult>, StoreError> {
    let reject = || SortResult {
        prepared: None,
        packets: vec![ack(false)],
    };
    let (Some(row), Some(order)) = (selected, order) else {
        return Ok(Some(reject()));
    };
    if phase != "Town" {
        return Ok(Some(reject()));
    }
    let snapshot = store.account_snapshot(&row.account_id)?;
    let physical = crate::selection_switch::source_selected_physical(&snapshot, row).ok();
    let Some(current) = snapshot
        .characters
        .iter()
        .find(|r| *r == row || (crate::campaign86::k_profile() && Some(*r) == physical.as_ref()))
    else {
        return Ok(Some(reject()));
    };
    let prepared = match plan(&snapshot, current, order, now)? {
        Plan::Unsupported => return Ok(crate::campaign86::k_profile().then(reject)),
        Plan::Rejected => return Ok(Some(reject())),
        Plan::NoChange => None,
        Plan::Save(candidate) => {
            match store.save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true) {
                Ok(saved) => Some(saved),
                Err(_) => return Ok(Some(reject())),
            }
        }
    };
    let row = prepared.as_ref().map_or(current, |r| &r.character);
    let body = personal_cargo_body(row, now)?;
    let mut packets = vec![
        EntryPacket {
            class: 0,
            opcode: 13,
            body,
            compressed: false,
        },
        ack(true),
    ];
    packets.extend(crate::bag_protection::cargo_pins(row, now)?);
    Ok(Some(SortResult { prepared, packets }))
}

#[cfg(test)]
mod ordinary_gear_sort_tests {
    use super::*;
    #[test]
    fn recovery_sort_retains_exact_nonmaterial_rows() {
        let original = json!({"personal_cargo_items":[[5,1107,4],[6,1107,3],[3,8474,1]],"inventory_locks":{"131075":true}});
        let rows = vec![(5, 1107, 4), (6, 1107, 3), (3, 8474, 1)];
        let mapping = vec![(131077, 131072), (131078, 131073), (131075, 131075)];
        assert!(recovery_sort_safe(&original, &rows, &mapping));
        assert!(!redirect_material(1107));
        assert!(!redirect_material(8474));
        for (name, value) in [
            ("unknown_slot_metadata", json!({"131077":{"opaque":1}})),
            ("adventure_item_expiry", json!({"131072":[1107,1800000000]})),
            ("durability", json!({"131075":1})),
        ] {
            let mut bad = original.clone();
            bad[name] = value;
            assert!(!recovery_sort_safe(&bad, &rows, &mapping));
        }
        let mut extra = original.clone();
        extra["personal_cargo_items"]
            .as_array_mut()
            .unwrap()
            .push(json!([1, 10302653, 1]));
        assert!(!recovery_sort_safe(&extra, &rows, &mapping));
        let invalid_mapping = vec![(131077, 131072), (131078, 131073), (131075, 131074)];
        assert!(!recovery_sort_safe(&original, &rows, &invalid_mapping));
    }
    fn existing_ordinary_personal_sort_case(item: i64) {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;

        let now = 1_800_000_000;
        let owner = "remy-sort-fixture".to_owned();
        let state = json!({
            "inventory": [[65, 1107, 1]],
            "personal_cargo_expansion_stage": 0,
            "personal_cargo_items": [[5, item, 4], [6, item, 3], [3, 8474, 1], [2, 1107, 2]],
            "inventory_locks": {"131075":true},
            "gold": 7,
            "cera": 0
        });
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({
                "AccountFixedMaterials": {
                    (owner.clone()): {"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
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
                name: "fixture".into(),
                level: 1,
                job: 0,
                favorite_slot: 0,
                state_json: state.to_string(),
                other: BTreeMap::new(),
            }],
        };
        let original = snapshot.clone();
        let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap() else {
            panic!("original ordinary personal sort expected")
        };
        let sorted_state = sorted.state().unwrap();
        let mut actual = rows(&sorted_state, now).unwrap();
        actual.sort_unstable();
        let expected = if item < 1107 {
            vec![(0, item, 4), (1, item, 3), (2, 1107, 2), (3, 8474, 1)]
        } else {
            vec![(0, 1107, 2), (1, item, 4), (2, item, 3), (3, 8474, 1)]
        };
        assert_eq!(actual, expected);
        assert_eq!(sorted_state["inventory"], state["inventory"]);
        assert_eq!(sorted_state["inventory_locks"], state["inventory_locks"]);
        assert_eq!(sorted_state["gold"], state["gold"]);
        assert_eq!(sorted_state["cera"], state["cera"]);
        assert!(!redirect_material(item));
        let mut unchanged = snapshot.clone();
        unchanged.characters[0] = sorted;
        assert!(matches!(
            plan(&unchanged, &unchanged.characters[0], 0, now).unwrap(),
            Plan::NoChange
        ));
        for (key, value) in [
            ("adventure_item_expiry", json!({"131077":[item,now+1]})),
            ("unknown_slot_metadata", json!({"131077":{"opaque":1}})),
        ] {
            let mut invalid = snapshot.clone();
            let mut state = invalid.characters[0].state().unwrap();
            state[key] = value;
            invalid.characters[0].state_json = state.to_string();
            assert!(matches!(
                plan(&invalid, &invalid.characters[0], 0, now).unwrap(),
                Plan::Rejected | Plan::Unsupported
            ));
        }
        assert_eq!(snapshot.characters, original.characters);
        assert_eq!(snapshot.globals, original.globals);
        assert_eq!(snapshot.revision, original.revision);
    }

    #[test]
    fn existing_remy_personal_sort_preserves_distinct_stacks_and_locked_slot() {
        existing_ordinary_personal_sort_case(2660671);
    }

    #[test]
    fn existing_alchemy_personal_sort_preserves_distinct_stacks_and_locked_slot() {
        for item in [1110, 1111, 1116, 1117] {
            existing_ordinary_personal_sort_case(item);
        }
    }

    #[test]
    fn existing_group2_item_personal_sort_preserves_distinct_stacks_and_locked_slot() {
        existing_ordinary_personal_sort_case(8);
    }

    #[test]
    fn existing_cargo_tools_personal_sort_preserves_source_stacks_and_lock() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "tool-sort-fixture".to_owned();
        let state = json!({
            "inventory":[[65,1107,1]],
            "personal_cargo_expansion_stage":0,
            "personal_cargo_items":[[6,110,3],[5,68,4],[3,110,2],[2,68,1],[7,110,1]],
            "inventory_locks":{"131075":true},
            "gold":7,"cera":0
        });
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({
                "AccountFixedMaterials": {
                    (owner.clone()): {"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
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
                state_json: state.to_string(),
                other: BTreeMap::new(),
            }],
        };
        let original = snapshot.clone();
        assert!(ordinary_cargo_tool_sort(110) && ordinary_cargo_tool_sort(68));
        assert!(!redirect_material(110) && !redirect_material(68));
        let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap() else {
            panic!("source ordinary warehouse tool sort expected")
        };
        let result = sorted.state().unwrap();
        assert_eq!(
            result["personal_cargo_items"],
            json!([
                [0, 68, 1],
                [1, 68, 4],
                [3, 110, 2],
                [2, 110, 3],
                [4, 110, 1]
            ])
        );
        let mut actual = rows(&result, now).unwrap();
        actual.sort_unstable();
        assert_eq!(
            actual,
            vec![
                (0, 68, 1),
                (1, 68, 4),
                (2, 110, 3),
                (3, 110, 2),
                (4, 110, 1)
            ]
        );
        let mut before = state.clone();
        let mut after = result.clone();
        before
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        after
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        assert_eq!(before, after);
        assert_eq!(cargo_capacity(&result), 8);
        let body = personal_cargo_body(&sorted, now).unwrap();
        assert_eq!(&body[..5], &[2, 8, 0, 5, 0]);
        for (slot, item, count) in actual {
            let at = 5 + slot as usize * 153;
            assert_eq!(
                u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
                slot as u16
            );
            assert_eq!(
                u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
                item as u32
            );
            assert_eq!(
                u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
                count as u32
            );
            assert_eq!(&body[at + 11..at + 13], &[0, 0]);
        }
        let mut saved = snapshot.clone();
        saved.characters[0] = sorted;
        assert!(matches!(
            plan(&saved, &saved.characters[0], 0, now).unwrap(),
            Plan::NoChange
        ));
        for (key, value) in [
            (
                "personal_cargo_items",
                json!([[6, 110, 1], [5, 68, 1], [3, 3019, 1]]),
            ),
            (
                "personal_cargo_items",
                json!([[6, 110, 1], [5, 400330062, 2]]),
            ),
            (
                "personal_cargo_items",
                json!([[6, 110, 1], [5, 400360008, 1]]),
            ),
            ("personal_cargo_items", json!([[6, 110, 1], [6, 68, 1]])),
            ("personal_cargo_items", json!([[8, 110, 1], [5, 68, 1]])),
            ("personal_cargo_items", json!([[6, 110, 0], [5, 68, 1]])),
            (
                "personal_cargo_items",
                json!([[6, 110, 2147483648i64], [5, 68, 1]]),
            ),
            (
                "personal_cargo_items",
                json!([[6, 110, 1, "legacy"], [5, 68, 1]]),
            ),
            ("personal_cargo_expansion_stage", json!(-1)),
            ("inventory_locks", json!({" +131075\0":true})),
            ("durability", json!({"131078":0})),
            ("adventure_item_expiry", json!({"131077":[68,now+1]})),
            ("unknown_slot_metadata", json!({"131077":1})),
        ] {
            let mut invalid = snapshot.clone();
            let mut bad = state.clone();
            bad[key] = value;
            invalid.characters[0].state_json = bad.to_string();
            let unchanged = invalid.clone();
            assert!(!matches!(
                plan(&invalid, &invalid.characters[0], 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            assert_eq!(invalid.characters, unchanged.characters);
            assert_eq!(invalid.globals, unchanged.globals);
            assert_eq!(invalid.revision, unchanged.revision);
        }
        let mut blocked = snapshot.clone();
        blocked.globals["AccountFixedMaterialBlocks"] =
            json!({"tool-sort-fixture":"existing-conflict"});
        assert!(!matches!(
            plan(&blocked, &blocked.characters[0], 0, now),
            Ok(Plan::Save(_) | Plan::NoChange)
        ));
        let mut duplicate = snapshot.clone();
        let mut other = duplicate.characters[0].clone();
        other.name = "noncurrent".into();
        duplicate.characters.push(other);
        assert!(!matches!(
            plan(&duplicate, &duplicate.characters[0], 0, now),
            Ok(Plan::Save(_) | Plan::NoChange)
        ));
        assert_eq!(snapshot.characters, original.characters);
        assert_eq!(snapshot.globals, original.globals);
        assert_eq!(snapshot.revision, original.revision);
    }

    #[test]
    fn known_material_tools_sort_matches_source_merge_and_cap() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "material-tool-sort-fixture".to_owned();
        for (first, expected) in [
            (
                2i64,
                json!([
                    [0, 68, 2],
                    [1, 68, 1],
                    [2, 110, 4],
                    [4, 3027, 5],
                    [3, 3027, 4],
                    [5, 3027, 1]
                ]),
            ),
            (
                i64::from(i32::MAX) - 1,
                json!([
                    [0, 68, 2],
                    [1, 68, 1],
                    [2, 110, 4],
                    [4, 3027, i32::MAX],
                    [5, 3027, 2],
                    [3, 3027, 4],
                    [6, 3027, 1]
                ]),
            ),
        ] {
            let state = json!({
                "inventory":[[65,1107,1]],
                "personal_cargo_expansion_stage":0,
                "personal_cargo_items":[[7,68,1],[6,68,2],[5,110,4],[4,3027,1],[3,3027,4],[2,3027,3],[1,3027,first]],
                "inventory_locks":{"131075":true},
                "gold":7,"cera":0
            });
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
                account: AccountRecord {
                    id: owner.clone(),
                    created: 0,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: vec![CharacterRecord {
                    id: 1,
                    account_id: owner.clone(),
                    slot: 0,
                    favorite_slot: 0,
                    name: "fixture".into(),
                    level: 1,
                    job: 0,
                    state_json: state.to_string(),
                    other: BTreeMap::new(),
                }],
            };
            let original = snapshot.clone();
            let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap()
            else {
                panic!("expected exact original material-tool source sorting")
            };
            let result = sorted.state().unwrap();
            assert_eq!(result["personal_cargo_items"], expected);
            let mut rest = result.clone();
            rest["personal_cargo_items"] = state["personal_cargo_items"].clone();
            assert_eq!(rest, state);
            assert_eq!(cargo_capacity(&result), 8);
            assert!(personal_cargo_body(&sorted, now).is_ok());
            let mut saved = snapshot.clone();
            saved.characters[0] = sorted;
            let Plan::Save(second) = plan(&saved, &saved.characters[0], 0, now).unwrap() else {
                panic!("expected the original second-pass material coalescing")
            };
            let second_state = second.state().unwrap();
            assert_eq!(
                second_state["personal_cargo_items"],
                if first == 2 {
                    json!([
                        [0, 68, 2],
                        [1, 68, 1],
                        [2, 110, 4],
                        [3, 3027, 4],
                        [4, 3027, 6]
                    ])
                } else {
                    json!([
                        [0, 68, 2],
                        [1, 68, 1],
                        [2, 110, 4],
                        [3, 3027, 4],
                        [4, 3027, i32::MAX],
                        [5, 3027, 3]
                    ])
                }
            );
            let mut second_rest = second_state.clone();
            second_rest["personal_cargo_items"] = state["personal_cargo_items"].clone();
            assert_eq!(second_rest, state);
            assert!(personal_cargo_body(&second, now).is_ok());
            saved.characters[0] = second;
            assert!(matches!(
                plan(&saved, &saved.characters[0], 0, now),
                Ok(Plan::NoChange)
            ));
            for (field, value) in [
                ("durability", json!({"131076":0})),
                ("unknown_slot_metadata", json!({"131074":1})),
                ("inventory_locks", json!({" +131075\\0":true})),
                (
                    "personal_cargo_items",
                    json!([[6, 68, 1], [5, 110, 1], [4, 3019, 2]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[6, 68, 1], [5, 110, 1], [4, 3027, 2], [3, 1107, 1]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[6, 68, 1], [5, 110, 1], [4, 3027, 2147483648i64]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[6, 68, 1], [5, 110, 1], [4, 3027, 2, "legacy"]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[6, 68, 1], [5, 110, 1], [8, 3027, 2]]),
                ),
            ] {
                let mut bad = snapshot.clone();
                let mut raw = state.clone();
                raw[field] = value;
                bad.characters[0].state_json = raw.to_string();
                let unchanged = bad.clone();
                assert!(!matches!(
                    plan(&bad, &bad.characters[0], 0, now),
                    Ok(Plan::Save(_) | Plan::NoChange)
                ));
                assert_eq!(bad.characters, unchanged.characters);
                assert_eq!(bad.globals, unchanged.globals);
                assert_eq!(bad.revision, unchanged.revision);
            }
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
    }

    #[test]
    fn known_material_tools_sort_source_all_eight() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "known-material-matrix-fixture".to_owned();
        for (lock, initial, expected) in [
            (
                6,
                json!([
                    [7, 68, 1],
                    [6, 110, 4],
                    [5, 3028, 2],
                    [0, 3028, 3],
                    [4, 3030, 4],
                    [3, 3142, 1],
                    [1, 3151, i64::from(i32::MAX) - 1],
                    [2, 3151, 3]
                ]),
                json!([
                    [0, 68, 1],
                    [6, 110, 4],
                    [1, 3028, 5],
                    [2, 3030, 4],
                    [3, 3142, 1],
                    [4, 3151, i32::MAX],
                    [5, 3151, 2]
                ]),
            ),
            (
                3,
                json!([
                    [7, 68, 1],
                    [6, 110, 4],
                    [5, 3156, 1],
                    [4, 2680313, 10],
                    [0, 2680313, 995],
                    [2, 3227, 4],
                    [1, 3227, 6],
                    [3, 3027, 6]
                ]),
                json!([
                    [0, 68, 1],
                    [1, 110, 4],
                    [3, 3027, 6],
                    [2, 3156, 1],
                    [4, 3227, 10],
                    [5, 2680313, 1000],
                    [6, 2680313, 5]
                ]),
            ),
        ] {
            let state = json!({
                "inventory":[[65,1107,1]],
                "personal_cargo_expansion_stage":0,
                "personal_cargo_items":initial,
                "inventory_locks":{((131072+lock).to_string()):true},
                "gold":7,"cera":0
            });
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
                account: AccountRecord {
                    id: owner.clone(),
                    created: 0,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: vec![CharacterRecord {
                    id: 1,
                    account_id: owner.clone(),
                    slot: 0,
                    favorite_slot: 0,
                    name: "fixture".into(),
                    level: 1,
                    job: 0,
                    state_json: state.to_string(),
                    other: BTreeMap::new(),
                }],
            };
            let original = snapshot.clone();
            let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap()
            else {
                panic!("expected original A/B material-tool sorting")
            };
            let result = sorted.state().unwrap();
            assert_eq!(result["personal_cargo_items"], expected);
            let mut rest = result.clone();
            rest["personal_cargo_items"] = state["personal_cargo_items"].clone();
            assert_eq!(rest, state);
            let original_rows = rows(&state, now).unwrap();
            let final_rows = rows(&result, now).unwrap();
            for item in TOOL_MATERIAL_SORT_IDS.into_iter().chain([68, 110]) {
                let total = |values: &[ItemStack]| {
                    values
                        .iter()
                        .filter(|r| r.1 == item)
                        .map(|r| r.2)
                        .sum::<i64>()
                };
                assert_eq!(total(&original_rows), total(&final_rows));
            }
            assert_eq!(cargo_capacity(&result), 8);
            assert!(personal_cargo_body(&sorted, now).is_ok());
            let mut saved = snapshot.clone();
            saved.characters[0] = sorted;
            assert!(matches!(
                plan(&saved, &saved.characters[0], 0, now),
                Ok(Plan::NoChange)
            ));
            for (field, value) in [
                ("durability", json!({"131076":0})),
                ("unsealed", json!({"131072":{"count":1}})),
                ("unknown_slot_metadata", json!({"131073":1})),
                (
                    "personal_cargo_items",
                    json!([[7, 68, 1], [6, 110, 4], [4, 3019, 2]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, 68, 1], [6, 110, 4], [4, 2680313, 1001]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, 68, 1], [6, 110, 4], [4, 3227, 2147483648i64]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, 68, 1], [6, 110, 4], [4, 3227, 1], [3, 400330062, 1]]),
                ),
            ] {
                let mut bad = snapshot.clone();
                let mut raw = state.clone();
                raw[field] = value;
                bad.characters[0].state_json = raw.to_string();
                let unchanged = bad.clone();
                assert!(!matches!(
                    plan(&bad, &bad.characters[0], 0, now),
                    Ok(Plan::Save(_) | Plan::NoChange)
                ));
                assert_eq!(bad.characters, unchanged.characters);
                assert_eq!(bad.globals, unchanged.globals);
                assert_eq!(bad.revision, unchanged.revision);
            }
            let mut foreign = snapshot.characters[0].clone();
            foreign.account_id = "different-owner".to_owned();
            assert!(!matches!(
                plan(&snapshot, &foreign, 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
    }

    #[test]
    fn known_title_material_sort_source_all_eight() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "title-material-matrix-fixture".to_owned();
        let title = 400330062;
        for (lock, initial, expected) in [
            (
                6,
                json!([
                    [7, title, 1],
                    [6, title, 1],
                    [5, 3028, 2],
                    [0, 3028, 3],
                    [4, 3030, 4],
                    [3, 3142, 1],
                    [1, 3151, i64::from(i32::MAX) - 1],
                    [2, 3151, 3]
                ]),
                json!([
                    [0, 3028, 5],
                    [1, 3030, 4],
                    [2, 3142, 1],
                    [3, 3151, i32::MAX],
                    [4, 3151, 2],
                    [6, title, 1],
                    [5, title, 1]
                ]),
            ),
            (
                3,
                json!([
                    [7, title, 1],
                    [6, title, 1],
                    [5, 3156, 1],
                    [4, 2680313, 10],
                    [0, 2680313, 995],
                    [2, 3227, 4],
                    [1, 3227, 6],
                    [3, 3027, 6]
                ]),
                json!([
                    [3, 3027, 6],
                    [0, 3156, 1],
                    [1, 3227, 10],
                    [2, 2680313, 1000],
                    [4, 2680313, 5],
                    [5, title, 1],
                    [6, title, 1]
                ]),
            ),
        ] {
            let state = json!({
                "inventory":[[65,1107,1]],
                "personal_cargo_expansion_stage":0,
                "personal_cargo_items":initial,
                "inventory_locks":{((131072+lock).to_string()):true},
                "gold":7,"cera":0
            });
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
                account: AccountRecord {
                    id: owner.clone(),
                    created: 0,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: vec![CharacterRecord {
                    id: 1,
                    account_id: owner.clone(),
                    slot: 0,
                    favorite_slot: 0,
                    name: "fixture".into(),
                    level: 1,
                    job: 0,
                    state_json: state.to_string(),
                    other: BTreeMap::new(),
                }],
            };
            let original = snapshot.clone();
            let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap()
            else {
                panic!("expected original A/B title-material sorting")
            };
            let result = sorted.state().unwrap();
            assert_eq!(result["personal_cargo_items"], expected);
            let mut rest = result.clone();
            rest["personal_cargo_items"] = state["personal_cargo_items"].clone();
            assert_eq!(rest, state);
            let original_rows = rows(&state, now).unwrap();
            let final_rows = rows(&result, now).unwrap();
            assert_eq!(
                final_rows
                    .iter()
                    .filter(|r| r.1 == title && r.2 == 1)
                    .count(),
                2
            );
            for item in TOOL_MATERIAL_SORT_IDS.into_iter().chain([title]) {
                let total = |values: &[ItemStack]| {
                    values
                        .iter()
                        .filter(|r| r.1 == item)
                        .map(|r| r.2)
                        .sum::<i64>()
                };
                assert_eq!(total(&original_rows), total(&final_rows));
            }
            assert_eq!(cargo_capacity(&result), 8);
            assert!(personal_cargo_body(&sorted, now).is_ok());
            let mut saved = snapshot.clone();
            saved.characters[0] = sorted;
            assert!(matches!(
                plan(&saved, &saved.characters[0], 0, now),
                Ok(Plan::NoChange)
            ));
            for (field, value) in [
                ("durability", json!({"131076":0})),
                ("unsealed", json!({"131078":{"count":1}})),
                (
                    "equipment_craft",
                    json!({"131079":{"Item":title,"Upgrade":1}}),
                ),
                ("change_ability", json!({" +131076\0":[title,1]})),
                ("skill_switch_cn", json!({})),
                ("unknown_slot_metadata", json!({"131073":1})),
                (
                    "personal_cargo_items",
                    json!([[7, title, 2], [6, title, 1], [4, 3027, 2]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, title, 1], [6, title, 1], [4, 3019, 2]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, title, 1], [6, title, 1], [4, 2680313, 1001]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, title, 1], [6, title, 1], [4, 3227, 2147483648i64]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, title, 1], [6, title, 1], [4, 3227, 1], [3, 68, 1]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, title, 1], [6, title, 1], [4, 3227, 1], [3, 1107, 1]]),
                ),
                (
                    "personal_cargo_items",
                    json!([
                        [7, title, 1],
                        [6, title, 1],
                        [4, 3227, 1],
                        [3, 400360007, 1]
                    ]),
                ),
            ] {
                let mut bad = snapshot.clone();
                let mut raw = state.clone();
                raw[field] = value;
                bad.characters[0].state_json = raw.to_string();
                let unchanged = bad.clone();
                assert!(!matches!(
                    plan(&bad, &bad.characters[0], 0, now),
                    Ok(Plan::Save(_) | Plan::NoChange)
                ));
                assert_eq!(bad.characters, unchanged.characters);
                assert_eq!(bad.globals, unchanged.globals);
                assert_eq!(bad.revision, unchanged.revision);
            }
            let mut foreign = snapshot.characters[0].clone();
            foreign.account_id = "different-owner".to_owned();
            assert!(!matches!(
                plan(&snapshot, &foreign, 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            let mut blocked = snapshot.clone();
            blocked.globals["AccountFixedMaterialBlocks"] =
                json!({(owner.clone()):"existing-conflict"});
            assert!(!matches!(
                plan(&blocked, &blocked.characters[0], 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
    }

    #[test]
    fn known_charm_material_sort_source_four_groups() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "charm-material-matrix-fixture".to_owned();
        let c = [
            400360007i64,
            400360011,
            400360012,
            400360018,
            400360019,
            400360020,
            400360021,
            400360022,
            400360023,
            400360024,
            400360025,
            400360026,
            400360027,
        ];
        let cases = [
            (
                7,
                json!([
                    [0, c[2], 1],
                    [1, c[0], 1],
                    [2, c[1], 1],
                    [3, 3027, 2],
                    [4, 3027, 3],
                    [5, 3028, 4],
                    [6, 3030, 1],
                    [7, c[3], 1]
                ]),
                None,
                json!([
                    [0, 3027, 5],
                    [1, 3028, 4],
                    [2, 3030, 1],
                    [3, c[0], 1],
                    [4, c[1], 1],
                    [5, c[2], 1],
                    [7, c[3], 1]
                ]),
                None,
            ),
            (
                3,
                json!([
                    [0, c[6], 1],
                    [1, c[4], 1],
                    [2, c[5], 1],
                    [3, c[7], 1],
                    [4, 3142, 1],
                    [5, 3151, 2],
                    [6, 3151, 3],
                    [7, 3156, 4]
                ]),
                Some(json!({"131072":0,"131074":37,"131075":65})),
                json!([
                    [0, 3142, 1],
                    [1, 3151, 2],
                    [2, 3151, 3],
                    [4, 3156, 4],
                    [5, c[4], 1],
                    [6, c[5], 1],
                    [7, c[6], 1],
                    [3, c[7], 1]
                ]),
                Some(json!({"131079":0,"131078":37,"131075":65})),
            ),
            (
                6,
                json!([
                    [0, 3227, 4],
                    [1, 2680313, 995],
                    [2, 2680313, 10],
                    [3, c[10], 1],
                    [4, c[8], 1],
                    [5, c[9], 1],
                    [6, c[11], 1],
                    [7, c[12], 1]
                ]),
                Some(json!({"131075":0,"131077":37,"131078":65})),
                json!([
                    [0, 3227, 4],
                    [1, 2680313, 1000],
                    [2, 2680313, 5],
                    [3, c[8], 1],
                    [4, c[9], 1],
                    [5, c[10], 1],
                    [6, c[11], 1],
                    [7, c[12], 1]
                ]),
                Some(json!({"131077":0,"131076":37,"131078":65})),
            ),
            (
                7,
                json!([
                    [0, 3027, 1],
                    [1, 3030, 2],
                    [2, 3151, i64::from(i32::MAX) - 1],
                    [3, 3151, 3],
                    [4, c[12], 1],
                    [5, c[0], 1],
                    [6, c[12], 1],
                    [7, c[1], 1]
                ]),
                Some(json!({"131077":0,"131078":37,"131079":65})),
                json!([
                    [0, 3027, 1],
                    [1, 3030, 2],
                    [2, 3151, i32::MAX],
                    [3, 3151, 2],
                    [4, c[0], 1],
                    [7, c[1], 1],
                    [5, c[12], 1],
                    [6, c[12], 1]
                ]),
                Some(json!({"131076":0,"131078":37,"131079":65})),
            ),
        ];
        let mut explicit = 0;
        let mut implicit = 0;
        let mut final_count = 0;
        for (lock, initial, wear, expected, expected_wear) in cases {
            let mut state = json!({
                "inventory":[[65,1107,1]],
                "personal_cargo_expansion_stage":0,
                "personal_cargo_items":initial,
                "inventory_locks":{((131072+lock).to_string()):true},
                "gold":7,"cera":0
            });
            if let Some(ref value) = wear {
                state["durability"] = value.clone();
            }
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
                account: AccountRecord {
                    id: owner.clone(),
                    created: 0,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: vec![CharacterRecord {
                    id: 1,
                    account_id: owner.clone(),
                    slot: 0,
                    favorite_slot: 0,
                    name: "fixture".into(),
                    level: 1,
                    job: 0,
                    state_json: state.to_string(),
                    other: BTreeMap::new(),
                }],
            };
            let original = snapshot.clone();
            let original_rows = rows(&state, now).unwrap();
            let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap()
            else {
                panic!("expected original material/charm mapping or legitimate fallback")
            };
            let result = sorted.state().unwrap();
            assert_eq!(result["personal_cargo_items"], expected);
            assert_eq!(result.get("durability"), expected_wear.as_ref());
            let mut rest = result.clone();
            rest["personal_cargo_items"] = state["personal_cargo_items"].clone();
            if let Some(ref value) = wear {
                rest["durability"] = value.clone();
            } else {
                rest.as_object_mut().unwrap().shift_remove("durability");
            }
            assert_eq!(rest, state);
            let mut final_rows = rows(&result, now).unwrap();
            for item in TOOL_MATERIAL_SORT_IDS.into_iter().chain(c) {
                let total = |values: &[ItemStack]| {
                    values
                        .iter()
                        .filter(|r| r.1 == item)
                        .map(|r| r.2)
                        .sum::<i64>()
                };
                assert_eq!(total(&original_rows), total(&final_rows));
            }
            assert_eq!(cargo_capacity(&result), 8);
            final_rows.sort_by_key(|r| r.0);
            let body = personal_cargo_body(&sorted, now).unwrap();
            assert_eq!(body.len(), 5 + final_rows.len() * 153 + 1);
            assert_eq!(u16::from_le_bytes(body[1..3].try_into().unwrap()), 8);
            assert_eq!(
                u16::from_le_bytes(body[3..5].try_into().unwrap()),
                final_rows.len() as u16
            );
            for (index, &(slot, item, count)) in final_rows.iter().enumerate() {
                let key = (131072 + slot).to_string();
                let current = expected_wear
                    .as_ref()
                    .and_then(|v| v.get(&key))
                    .and_then(Value::as_i64);
                let amount = if material_mix_charm(item) {
                    assert_eq!(count, 1);
                    if current.is_some() {
                        explicit += 1;
                    } else {
                        implicit += 1;
                    }
                    current.unwrap_or(100)
                } else {
                    assert!(current.is_none());
                    0
                };
                let at = 5 + index * 153;
                assert_eq!(
                    u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
                    slot as u16
                );
                assert_eq!(
                    u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
                    item as u32
                );
                assert_eq!(
                    u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
                    count as u32
                );
                assert_eq!(
                    u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
                    amount as u16
                );
            }
            final_count += final_rows.len();
            let mut saved = snapshot.clone();
            saved.characters[0] = sorted;
            assert!(matches!(
                plan(&saved, &saved.characters[0], 0, now),
                Ok(Plan::NoChange)
            ));
            let material_key = (131072
                + original_rows
                    .iter()
                    .find(|r| ordinary_tool_material_sort(r.1))
                    .unwrap()
                    .0)
                .to_string();
            let charm_key = (131072
                + original_rows
                    .iter()
                    .find(|r| material_mix_charm(r.1))
                    .unwrap()
                    .0)
                .to_string();
            for (field, value) in [
                ("durability", json!({(material_key.clone()):0})),
                ("durability", json!({(charm_key.clone()):101})),
                ("durability", json!({" +131075\0":37})),
                ("unsealed", json!({(material_key.clone()):{"count":1}})),
                ("skill_switch_cn", json!({})),
                ("unknown_slot_metadata", json!({"131073":1})),
                (
                    "personal_cargo_items",
                    json!([[7, c[0], 2], [6, c[1], 1], [4, 3027, 2]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, c[0], 1], [6, c[1], 1], [4, 3019, 2]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, c[0], 1], [6, c[1], 1], [4, 2680313, 1001]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, c[0], 1], [6, c[1], 1], [4, 3227, 2147483648i64]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, c[0], 1], [6, c[1], 1], [4, 3227, 1], [3, 68, 1]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, c[0], 1], [6, c[1], 1], [4, 3227, 1], [3, 1107, 1]]),
                ),
                (
                    "personal_cargo_items",
                    json!([[7, c[0], 1], [6, c[1], 1], [4, 3227, 1], [3, 400330062, 1]]),
                ),
            ] {
                let mut bad = snapshot.clone();
                let mut raw = state.clone();
                raw[field] = value;
                bad.characters[0].state_json = raw.to_string();
                let unchanged = bad.clone();
                assert!(!matches!(
                    plan(&bad, &bad.characters[0], 0, now),
                    Ok(Plan::Save(_) | Plan::NoChange)
                ));
                assert_eq!(bad.characters, unchanged.characters);
                assert_eq!(bad.globals, unchanged.globals);
                assert_eq!(bad.revision, unchanged.revision);
            }
            let mut foreign = snapshot.characters[0].clone();
            foreign.account_id = "different-owner".into();
            assert!(!matches!(
                plan(&snapshot, &foreign, 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            let mut blocked = snapshot.clone();
            blocked.globals["AccountFixedMaterialBlocks"] =
                json!({(owner.clone()):"existing-conflict"});
            assert!(!matches!(
                plan(&blocked, &blocked.characters[0], 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
        assert_eq!((final_count, explicit, implicit), (31, 9, 8));
    }

    #[test]
    fn known_mixed_charm_sort_source_four_groups() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "known-mixed-charm-sort".to_owned();
        let c = [
            400360007i64,
            400360011,
            400360012,
            400360018,
            400360019,
            400360020,
            400360021,
            400360022,
            400360023,
            400360024,
            400360025,
            400360026,
            400360027,
        ];
        let title = 400330062;
        let snapshot_for = |state: Value| NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
            account: AccountRecord {
                id: owner.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![CharacterRecord {
                id: 1,
                account_id: owner.clone(),
                slot: 0,
                favorite_slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 0,
                state_json: state.to_string(),
                other: BTreeMap::new(),
            }],
        };
        let state_for = |input: Value| {
            json!({"inventory":[[65,1107,2]],"personal_cargo_expansion_stage":0,
            "personal_cargo_items":input,"inventory_locks":{"131075":true,"131076":true},
            "durability":{"131072":0,"131073":37,"131075":65},"gold":7,"cera":0})
        };
        let check = |input: Value, expected_raw: Value, zero: u32| {
            let state = state_for(input);
            let snapshot = snapshot_for(state.clone());
            let original = snapshot.clone();
            let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap()
            else {
                panic!("known mixed durable and ordinary personal sort expected")
            };
            let next = sorted.state().unwrap();
            let expected_dur = json!({"131075":65,"131077":37,((131072+zero).to_string()):0});
            assert_eq!(next["personal_cargo_items"], expected_raw);
            assert_eq!(next["durability"], expected_dur);
            let mut before = state;
            let mut after = next;
            for field in ["personal_cargo_items", "durability"] {
                before.as_object_mut().unwrap().shift_remove(field);
                after.as_object_mut().unwrap().shift_remove(field);
            }
            assert_eq!(before, after);
            let body = personal_cargo_body(&sorted, now).unwrap();
            assert_eq!(&body[..5], &[2, 8, 0, 8, 0]);
            assert_eq!(body.len(), 5 + 8 * 153 + 1);
            for r in expected_raw.as_array().unwrap() {
                let slot = r[0].as_u64().unwrap() as usize;
                let item = r[1].as_i64().unwrap();
                let count = r[2].as_u64().unwrap();
                let at = 5 + slot * 153;
                assert_eq!(
                    u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
                    slot as u16
                );
                assert_eq!(
                    u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
                    item as u32
                );
                assert_eq!(
                    u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
                    count as u32
                );
                let durability = if c.contains(&item) {
                    expected_dur[(131072 + slot).to_string()]
                        .as_u64()
                        .unwrap_or(100)
                } else {
                    0
                };
                assert_eq!(
                    u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
                    durability as u16
                );
            }
            let mut saved = snapshot.clone();
            saved.characters[0] = sorted;
            assert!(matches!(
                plan(&saved, &saved.characters[0], 0, now).unwrap(),
                Plan::NoChange
            ));
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        };
        let group_a = json!([
            [0, c[2], 1],
            [1, c[0], 1],
            [2, c[1], 1],
            [3, c[3], 1],
            [4, title, 1],
            [5, 1107, 3],
            [6, 110, 2],
            [7, 68, 4]
        ]);
        check(
            group_a.clone(),
            json!([
                [0, 68, 4],
                [1, 110, 2],
                [2, 1107, 3],
                [4, title, 1],
                [5, c[0], 1],
                [6, c[1], 1],
                [7, c[2], 1],
                [3, c[3], 1]
            ]),
            7,
        );
        check(
            json!([
                [0, c[6], 1],
                [1, c[4], 1],
                [2, c[5], 1],
                [3, c[7], 1],
                [4, 2660671, 1],
                [5, 1113, 3],
                [6, 8474, 2],
                [7, 8, 4]
            ]),
            json!([
                [0, 8, 4],
                [1, 1113, 3],
                [2, 8474, 2],
                [4, 2660671, 1],
                [5, c[4], 1],
                [6, c[5], 1],
                [7, c[6], 1],
                [3, c[7], 1]
            ]),
            7,
        );
        check(
            json!([
                [0, c[10], 1],
                [1, c[8], 1],
                [2, c[9], 1],
                [3, c[11], 1],
                [4, 1117, 1],
                [5, 1116, 3],
                [6, 1111, 2],
                [7, 1110, 4]
            ]),
            json!([
                [0, 1110, 4],
                [1, 1111, 2],
                [2, 1116, 3],
                [4, 1117, 1],
                [5, c[8], 1],
                [6, c[9], 1],
                [7, c[10], 1],
                [3, c[11], 1]
            ]),
            7,
        );
        check(
            json!([
                [0, c[12], 1],
                [1, c[0], 1],
                [2, c[12], 1],
                [3, c[1], 1],
                [4, title, 1],
                [5, 1107, 3],
                [6, 1107, 2],
                [7, 68, 4]
            ]),
            json!([
                [0, 68, 4],
                [1, 1107, 3],
                [2, 1107, 2],
                [4, title, 1],
                [5, c[0], 1],
                [3, c[1], 1],
                [6, c[12], 1],
                [7, c[12], 1]
            ]),
            6,
        );
        let state = state_for(group_a);
        for (key, value) in [
            (
                "durability",
                json!({"131072":0,"131073":37,"131075":65,"131076":0}),
            ),
            ("durability", json!({"131072":101,"131073":37,"131075":65})),
            (
                "durability",
                json!({"131072":0,"131073":37,"131075":65,"+131078":37}),
            ),
            ("inventory_locks", json!({"+131075":true})),
            (
                "equipment_craft",
                json!({"131072":{"Item":c[2],"Upgrade":1}}),
            ),
            ("change_ability", json!({"131077":[1107,1]})),
            ("adventure_item_expiry", json!({"131072":[c[2],now+1]})),
            ("unknown_slot_metadata", json!({"131078":1})),
            ("skill_switch_cn", json!({})),
            ("personal_cargo_items", json!([[0, c[0], 1], [1, 3019, 1]])),
            (
                "personal_cargo_items",
                json!([[0, c[0], 1], [1, 400360008, 1], [2, 1107, 1]]),
            ),
            ("personal_cargo_items", json!([[0, c[0], 2], [1, 1107, 1]])),
            ("personal_cargo_items", json!([[0, c[0], 1], [1, title, 2]])),
            (
                "personal_cargo_items",
                json!([[0, c[0], 1], [1, 1107, 2147483648i64]]),
            ),
            ("personal_cargo_items", json!([[0, c[0], 1], [0, 68, 1]])),
            ("personal_cargo_items", json!([[0, c[0], 1], [8, 68, 1]])),
            ("personal_cargo_expansion_stage", json!(17)),
        ] {
            let mut bad = state.clone();
            bad[key] = value;
            let snapshot = snapshot_for(bad);
            let original = snapshot.clone();
            assert!(!matches!(
                plan(&snapshot, &snapshot.characters[0], 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
        let snapshot = snapshot_for(state);
        let mut stale = snapshot.characters[0].clone();
        stale.state_json = json!({"personal_cargo_items":[[0,c[0],1],[1,1107,1]]}).to_string();
        assert!(!matches!(
            plan(&snapshot, &stale, 0, now),
            Ok(Plan::Save(_) | Plan::NoChange)
        ));
    }

    #[test]
    fn existing_durable_charm_sort_source_fourteen_layouts() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "durable-sort-fixture".to_owned();
        let ids = [
            400360007i64,
            400360011,
            400360012,
            400360018,
            400360019,
            400360020,
            400360021,
            400360022,
            400360023,
            400360024,
            400360025,
            400360026,
            400360027,
        ];
        let snapshot_for = |state: Value| NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
            account: AccountRecord {
                id: owner.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![CharacterRecord {
                id: 1,
                account_id: owner.clone(),
                slot: 0,
                favorite_slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 0,
                state_json: state.to_string(),
                other: BTreeMap::new(),
            }],
        };
        let check = |input: Value,
                     dur: Value,
                     expected_raw: Value,
                     expected_dur: Value,
                     display: [u16; 4]| {
            let state = json!({"inventory":[[65,1107,2]],"personal_cargo_expansion_stage":0,
                "personal_cargo_items":input,"inventory_locks":{"131075":true},"durability":dur,"gold":7,"cera":0});
            let snapshot = snapshot_for(state.clone());
            let original = snapshot.clone();
            let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap()
            else {
                panic!("source durable charm sort expected")
            };
            let next = sorted.state().unwrap();
            assert_eq!(next["personal_cargo_items"], expected_raw);
            assert_eq!(next["durability"], expected_dur);
            let mut before = state;
            let mut after = next;
            for field in ["personal_cargo_items", "durability"] {
                before.as_object_mut().unwrap().shift_remove(field);
                after.as_object_mut().unwrap().shift_remove(field);
            }
            assert_eq!(before, after);
            let body = personal_cargo_body(&sorted, now).unwrap();
            assert_eq!(&body[..5], &[2, 8, 0, 4, 0]);
            assert_eq!(body.len(), 5 + 4 * 153 + 1);
            for (slot, value) in display.into_iter().enumerate() {
                let at = 5 + slot * 153;
                assert_eq!(
                    u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
                    slot as u16
                );
                let item = expected_raw
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r[0].as_u64() == Some(slot as u64))
                    .unwrap()[1]
                    .as_u64()
                    .unwrap();
                assert_eq!(
                    u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
                    item as u32
                );
                assert_eq!(
                    u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
                    1
                );
                assert_eq!(
                    u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
                    value
                );
            }
            let mut saved = snapshot.clone();
            saved.characters[0] = sorted;
            assert!(matches!(
                plan(&saved, &saved.characters[0], 0, now).unwrap(),
                Plan::NoChange
            ));
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        };
        for item in ids {
            check(
                json!([[7, item, 1], [6, item, 1], [5, item, 1], [3, item, 1]]),
                json!({"131079":0,"131078":37,"131075":65}),
                json!([[3, item, 1], [0, item, 1], [1, item, 1], [2, item, 1]]),
                json!({"131073":37,"131074":0,"131075":65}),
                [100, 37, 0, 65],
            );
        }
        check(
            json!([
                [0, ids[12], 1],
                [1, ids[0], 1],
                [2, ids[6], 1],
                [3, ids[0], 1]
            ]),
            json!({"131072":0,"131073":37,"131075":65}),
            json!([
                [0, ids[0], 1],
                [3, ids[0], 1],
                [1, ids[6], 1],
                [2, ids[12], 1]
            ]),
            json!({"131072":37,"131074":0,"131075":65}),
            [37, 100, 0, 65],
        );
        let basic = json!({"inventory":[[65,1107,2]],"personal_cargo_expansion_stage":0,
            "personal_cargo_items":[[7,ids[0],1],[6,ids[0],1],[5,ids[0],1],[3,ids[0],1]],
            "inventory_locks":{"131075":true},"durability":{"131079":0,"131078":37,"131075":65}});
        for (field, value) in [
            ("personal_cargo_items", json!([[7, ids[0], 2]])),
            (
                "personal_cargo_items",
                json!([[7, 400360008, 1], [6, ids[0], 1]]),
            ),
            (
                "personal_cargo_items",
                json!([[7, 400330062, 1], [6, ids[0], 1]]),
            ),
            (
                "personal_cargo_items",
                json!([[7, 1107, 1], [6, ids[0], 1]]),
            ),
            (
                "personal_cargo_items",
                json!([[7, ids[0], 1], [7, ids[0], 1]]),
            ),
            ("personal_cargo_items", json!([[8, ids[0], 1]])),
            ("durability", json!({"131079":101})),
            ("durability", json!({"131079":-1})),
            ("durability", json!({"131079":0,"131072":1})),
            ("durability", json!({"+131079":37})),
            ("inventory_locks", json!({"+131075":true})),
            (
                "equipment_craft",
                json!({"131079":{"Item":ids[0],"Upgrade":1}}),
            ),
            ("adventure_item_expiry", json!({"131079":[ids[0],now+1]})),
            ("unknown_slot_metadata", json!({"131079":1})),
            ("skill_switch_cn", json!({})),
            ("personal_cargo_expansion_stage", json!(17)),
        ] {
            let mut state = basic.clone();
            state[field] = value;
            let snapshot = snapshot_for(state);
            let original = snapshot.clone();
            assert!(!matches!(
                plan(&snapshot, &snapshot.characters[0], 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
        let snapshot = snapshot_for(basic);
        let mut stale = snapshot.characters[0].clone();
        stale.state_json = json!({"personal_cargo_items":[[7,ids[0],1]]}).to_string();
        assert!(!matches!(
            plan(&snapshot, &stale, 0, now),
            Ok(Plan::Save(_) | Plan::NoChange)
        ));
        assert!(matches!(
            plan(&snapshot, &snapshot.characters[0], 1, now).unwrap(),
            Plan::Rejected
        ));
    }

    // These independent detached layouts reproduce the two source-only
    // capacity-eight groups. No account, character or stored data is changed.
    fn check_all_known_cargo_mixed_sort(
        input: Value,
        locks: Value,
        expected_raw: Value,
        expected_rows: Vec<ItemStack>,
    ) {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "all-known-sort-fixture".to_owned();
        let state = json!({
            "inventory":[[65,1107,1]], "personal_cargo_expansion_stage":0,
            "personal_cargo_items":input, "inventory_locks":locks,
            "gold":7,"cera":0
        });
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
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
                state_json: state.to_string(),
                other: BTreeMap::new(),
            }],
        };
        let original = snapshot.clone();
        let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap() else {
            panic!("known mixed existing sort expected")
        };
        let next = sorted.state().unwrap();
        assert_eq!(next["personal_cargo_items"], expected_raw);
        let mut actual = rows(&next, now).unwrap();
        actual.sort_unstable();
        assert_eq!(actual, expected_rows);
        let mut before_rest = state;
        let mut after_rest = next;
        before_rest
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        after_rest
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        assert_eq!(before_rest, after_rest);
        let body = personal_cargo_body(&sorted, now).unwrap();
        assert_eq!(&body[..5], &[2, 8, 0, 8, 0]);
        assert_eq!(body.len(), 5 + 8 * 153 + 1);
        for (slot, item, count) in actual {
            let at = 5 + slot as usize * 153;
            assert_eq!(
                u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
                slot as u16
            );
            assert_eq!(
                u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
                item as u32
            );
            assert_eq!(
                u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
                count as u32
            );
            assert_eq!(&body[at + 11..at + 13], &[0, 0]);
        }
        let mut saved = snapshot.clone();
        saved.characters[0] = sorted;
        assert!(matches!(
            plan(&saved, &saved.characters[0], 0, now).unwrap(),
            Plan::NoChange
        ));
        assert_eq!(snapshot.characters, original.characters);
        assert_eq!(snapshot.globals, original.globals);
        assert_eq!(snapshot.revision, original.revision);
    }

    #[test]
    fn all_known_cargo_mixed_sort_source_group_a() {
        check_all_known_cargo_mixed_sort(
            json!([
                [7, 68, 3],
                [6, 110, 4],
                [5, 8, 2],
                [4, 1113, 1],
                [3, 2660671, 5],
                [2, 8474, 3],
                [1, 8474, 2],
                [0, 400330062, 1]
            ]),
            json!({"131072":true,"131076":true}),
            json!([
                [1, 8, 2],
                [2, 68, 3],
                [3, 110, 4],
                [4, 1113, 1],
                [5, 8474, 2],
                [6, 8474, 3],
                [7, 2660671, 5],
                [0, 400330062, 1]
            ]),
            vec![
                (0, 400330062, 1),
                (1, 8, 2),
                (2, 68, 3),
                (3, 110, 4),
                (4, 1113, 1),
                (5, 8474, 2),
                (6, 8474, 3),
                (7, 2660671, 5),
            ],
        );
    }

    #[test]
    fn all_known_cargo_mixed_sort_source_group_b() {
        check_all_known_cargo_mixed_sort(
            json!([
                [7, 68, 3],
                [6, 110, 4],
                [5, 1110, 2],
                [4, 1111, 1],
                [3, 1116, 5],
                [2, 1117, 3],
                [1, 1107, 2],
                [0, 400330062, 1]
            ]),
            json!({"131072":true,"131078":true}),
            json!([
                [1, 68, 3],
                [6, 110, 4],
                [2, 1107, 2],
                [3, 1110, 2],
                [4, 1111, 1],
                [5, 1116, 5],
                [7, 1117, 3],
                [0, 400330062, 1]
            ]),
            vec![
                (0, 400330062, 1),
                (1, 68, 3),
                (2, 1107, 2),
                (3, 1110, 2),
                (4, 1111, 1),
                (5, 1116, 5),
                (6, 110, 4),
                (7, 1117, 3),
            ],
        );
    }

    #[test]
    fn existing_cargo_mixed_sort_matches_four_source_templates_and_anchors() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "mixed-sort-fixture".to_owned();
        let state = json!({
            "inventory":[[65,1107,1]], "personal_cargo_expansion_stage":0,
            "personal_cargo_items":[[7,68,3],[6,68,2],[5,110,4],[4,110,1],
                [3,1107,2],[2,1107,3],[1,400330062,1],[0,400330062,1]],
            "inventory_locks":{"131072":true,"131076":true},
            "gold":7,"cera":0
        });
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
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
                state_json: state.to_string(),
                other: BTreeMap::new(),
            }],
        };
        let original = snapshot.clone();
        let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap() else {
            panic!("source mixed existing personal sort expected")
        };
        let next = sorted.state().unwrap();
        assert_eq!(
            next["personal_cargo_items"],
            json!([
                [1, 68, 2],
                [2, 68, 3],
                [4, 110, 1],
                [3, 110, 4],
                [5, 1107, 3],
                [6, 1107, 2],
                [0, 400330062, 1],
                [7, 400330062, 1]
            ])
        );
        let mut actual = rows(&next, now).unwrap();
        actual.sort_unstable();
        let expected = vec![
            (0, 400330062, 1),
            (1, 68, 2),
            (2, 68, 3),
            (3, 110, 4),
            (4, 110, 1),
            (5, 1107, 3),
            (6, 1107, 2),
            (7, 400330062, 1),
        ];
        assert_eq!(actual, expected);
        let mut before = state.clone();
        let mut after = next.clone();
        before
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        after
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        assert_eq!(before, after);
        let body = personal_cargo_body(&sorted, now).unwrap();
        assert_eq!(&body[..5], &[2, 8, 0, 8, 0]);
        for (slot, item, count) in actual {
            let at = 5 + slot as usize * 153;
            assert_eq!(
                u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
                slot as u16
            );
            assert_eq!(
                u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
                item as u32
            );
            assert_eq!(
                u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
                count as u32
            );
            assert_eq!(&body[at + 11..at + 13], &[0, 0]);
        }
        let mut saved = snapshot.clone();
        saved.characters[0] = sorted;
        assert!(matches!(
            plan(&saved, &saved.characters[0], 0, now).unwrap(),
            Plan::NoChange
        ));
        // Mixed scope never admits the other catalog categories,
        // an unknown or durable item, a merged title, or opaque slot data.
        for (key, value) in [
            (
                "personal_cargo_items",
                json!([[6, 68, 1], [5, 110, 1], [4, 3019, 2]]),
            ),
            (
                "personal_cargo_items",
                json!([[6, 68, 1], [5, 400360008, 1]]),
            ),
            (
                "personal_cargo_items",
                json!([[6, 68, 1], [5, 400330062, 2]]),
            ),
            ("personal_cargo_items", json!([[6, 68, 1], [5, 1107, 0]])),
            (
                "personal_cargo_items",
                json!([[6, 68, 1], [5, 1107, 2147483648i64]]),
            ),
            (
                "personal_cargo_items",
                json!([[6, 68, 1], [6, 400330062, 1]]),
            ),
            (
                "personal_cargo_items",
                json!([[8, 68, 1], [5, 400330062, 1]]),
            ),
            ("inventory_locks", json!({" +131076":true})),
            ("durability", json!({"131072":0})),
            ("unknown_slot_metadata", json!({"131079":1})),
            ("adventure_item_expiry", json!({"131078":[68,now+1]})),
        ] {
            let mut bad = snapshot.clone();
            let mut bad_state = state.clone();
            bad_state[key] = value;
            bad.characters[0].state_json = bad_state.to_string();
            let unchanged = bad.clone();
            assert!(!matches!(
                plan(&bad, &bad.characters[0], 0, now),
                Ok(Plan::Save(_) | Plan::NoChange)
            ));
            assert_eq!(bad.characters, unchanged.characters);
            assert_eq!(bad.globals, unchanged.globals);
            assert_eq!(bad.revision, unchanged.revision);
        }
        assert_eq!(snapshot.characters, original.characters);
        assert_eq!(snapshot.globals, original.globals);
        assert_eq!(snapshot.revision, original.revision);
    }

    #[test]
    fn existing_bare_title_personal_sort_keeps_individuals_and_lock_anchor() {
        use crate::store::AccountRecord;
        use std::collections::BTreeMap;
        let now = 1_800_000_000;
        let owner = "title-sort-fixture".to_owned();
        let title = 400330062i64;
        let state = json!({
            "inventory":[[65,1107,1]],
            "personal_cargo_expansion_stage":0,
            "personal_cargo_items":[[6,title,1],[5,title,1],[3,title,1],[2,1107,2]],
            "inventory_locks":{"131075":true},
            "gold":7,"cera":0
        });
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(owner.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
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
                state_json: state.to_string(),
                other: BTreeMap::new(),
            }],
        };
        let original = snapshot.clone();
        assert!(!redirect_material(title));
        assert!(supported(title));
        assert!(supported(400360007) && !supported(400360008));
        assert!(ordinary_cargo_tool_sort(110) && ordinary_cargo_tool_sort(68));
        let Plan::Save(sorted) = plan(&snapshot, &snapshot.characters[0], 0, now).unwrap() else {
            panic!("original stable title-only individual sort")
        };
        let result = sorted.state().unwrap();
        let mut actual = rows(&result, now).unwrap();
        actual.sort_unstable();
        assert_eq!(
            actual,
            vec![(0, 1107, 2), (1, title, 1), (2, title, 1), (3, title, 1)]
        );
        let mut before = state.clone();
        let mut after = result.clone();
        before
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        after
            .as_object_mut()
            .unwrap()
            .shift_remove("personal_cargo_items");
        assert_eq!(before, after);
        let mut saved = snapshot.clone();
        saved.characters[0] = sorted;
        assert!(matches!(
            plan(&saved, &saved.characters[0], 0, now).unwrap(),
            Plan::NoChange
        ));
        for (key, value) in [
            (
                "personal_cargo_items",
                json!([[6, title, 2], [5, title, 1], [3, title, 1], [2, 1107, 2]]),
            ),
            (
                "personal_cargo_items",
                json!([
                    [6, 400360008, 1],
                    [5, title, 1],
                    [3, title, 1],
                    [2, 1107, 2]
                ]),
            ),
            (
                "personal_cargo_items",
                json!([[6, 110, 1], [5, title, 1], [3, title, 1], [2, 3027, 2]]),
            ),
            ("inventory_locks", json!({" +131075\0":true})),
            ("durability", json!({"131077":0})),
            ("change_ability", json!({"131073":[title,1]})),
            ("adventure_item_expiry", json!({"131077":[title,now+60]})),
            ("skill_switch_cn", json!({})),
            ("unknown_slot_metadata", json!({"131077":1})),
        ] {
            let mut invalid = snapshot.clone();
            let mut state = invalid.characters[0].state().unwrap();
            state[key] = value;
            invalid.characters[0].state_json = state.to_string();
            let unchanged = invalid.clone();
            assert!(matches!(
                plan(&invalid, &invalid.characters[0], 0, now).unwrap(),
                Plan::Rejected | Plan::Unsupported
            ));
            assert_eq!(invalid.characters, unchanged.characters);
            assert_eq!(invalid.globals, unchanged.globals);
            assert_eq!(invalid.revision, unchanged.revision);
        }
        assert_eq!(snapshot.characters, original.characters);
        assert_eq!(snapshot.globals, original.globals);
        assert_eq!(snapshot.revision, original.revision);
    }

    #[test]
    fn exact_ordinary_instances_only() {
        for item in [14000, 20000, 27000] {
            assert!(supported(item));
        }
        for item in [10416, 10420, 0] {
            assert!(!supported(item));
        }
        let rows = [(5, 14000, 1), (6, 14000, 1)];
        let mapping = vec![(131077, 131072), (131078, 131073)];
        let original = json!({"personal_cargo_items":[[5,14000,1],[6,14000,1]],
          "durability":{"131077":11,"131078":15},
          "equipment_craft":{"131077":{"Item":14000,"Upgrade":2}}});
        assert!(gear_sort_safe(&original, &rows, &mapping, 1800000000));
        for (key, value) in [
            ("unknown_slot_metadata", json!({"131077":1})),
            ("equipment_craft", json!({"131077":{"Item":14000,"Myth":1}})),
            ("durability", json!({"131072":10})),
        ] {
            let mut bad = original.clone();
            bad[key] = value;
            assert!(!gear_sort_safe(&bad, &rows, &mapping, 1800000000), "{key}");
        }
        assert!(!gear_sort_safe(
            &original,
            &[(5, 14000, 2), (6, 14000, 1)],
            &mapping,
            1800000000
        ));
    }
}
