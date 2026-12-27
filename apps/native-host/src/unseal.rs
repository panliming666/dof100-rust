//! Original C393 magic-seal equipment opening (one instance, no tool).
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

#[derive(Clone, Copy)]
struct Rule {
    item: u32,
    group: i32,
    rarity: u8,
    level: u8,
}
type Rules = Result<Vec<Rule>, StoreError>;
static RULES: OnceLock<Rules> = OnceLock::new();
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn rules() -> Result<&'static Vec<Rule>, StoreError> {
    RULES
        .get_or_init(|| {
            let mut out: Vec<Rule> = Vec::new();
            for line in include_str!("../resources/native-entry/unseal-catalog.csv").lines() {
                if line.starts_with('#') {
                    continue;
                }
                let cells = line
                    .split(',')
                    .map(|v| v.parse::<i32>().map_err(|_| invalid()))
                    .collect::<Result<Vec<_>, _>>()?;
                let [item, group, rarity, level] = cells[..] else {
                    return Err(invalid());
                };
                let row = Rule {
                    item: u32::try_from(item).map_err(|_| invalid())?,
                    group,
                    rarity: u8::try_from(rarity).map_err(|_| invalid())?,
                    level: u8::try_from(level).map_err(|_| invalid())?,
                };
                if row.item == 0
                    || !matches!(row.group, -1 | 1000..=1004)
                    || !matches!(row.rarity, 2 | 3)
                    || out.last().is_some_and(|r| r.item >= row.item)
                {
                    return Err(invalid());
                }
                out.push(row);
            }
            if out.len() != 3655 {
                return Err(invalid());
            }
            Ok(out)
        })
        .as_ref()
        .map_err(|e| *e)
}
fn rule(item: i64) -> Result<Option<Rule>, StoreError> {
    let Ok(item) = u32::try_from(item) else {
        return Ok(None);
    };
    let rules = rules()?;
    Ok(rules
        .binary_search_by_key(&item, |r| r.item)
        .ok()
        .map(|i| rules[i]))
}
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Seal {
    pub count: u8,
    pub ids: Vec<u8>,
    pub w1: Vec<u8>,
    pub w2: Vec<u8>,
}
const GROUP1000: &[(u8, i64)] = &[
    (15, 908),
    (16, 908),
    (25, 908),
    (27, 908),
    (41, 908),
    (42, 908),
    (240, 908),
    (241, 908),
    (242, 908),
    (243, 908),
    (244, 3),
    (245, 3),
    (246, 3),
    (247, 3),
    (64, 1),
    (21, 908),
];
const GROUP1001: &[(u8, i64)] = &[
    (15, 908),
    (16, 908),
    (26, 908),
    (27, 908),
    (41, 908),
    (42, 908),
    (240, 908),
    (241, 908),
    (242, 908),
    (243, 908),
    (244, 3),
    (245, 3),
    (246, 3),
    (247, 3),
    (64, 1),
    (21, 908),
];
const GROUP1002: &[(u8, i64)] = &[
    (70, 1250),
    (71, 1250),
    (72, 1250),
    (73, 1250),
    (74, 1250),
    (75, 1250),
    (77, 1250),
    (80, 625),
    (81, 625),
];
const GROUP1003: &[(u8, i64)] = &[
    (96, 385),
    (100, 769),
    (101, 769),
    (102, 769),
    (103, 769),
    (104, 769),
    (105, 769),
    (117, 769),
    (118, 769),
    (119, 769),
    (120, 769),
    (130, 385),
    (131, 385),
    (132, 385),
    (133, 385),
    (134, 385),
];
const GROUP1004: &[(u8, i64)] = &[
    (140, 1000),
    (141, 1000),
    (142, 1000),
    (143, 1000),
    (144, 1000),
    (145, 1000),
    (150, 1000),
    (151, 1000),
    (152, 1000),
    (153, 1000),
];
fn pool(group: i32, kind: usize) -> &'static [(u8, i64)] {
    match group {
        1000 => GROUP1000,
        1001 => GROUP1001,
        1002 => GROUP1002,
        1003 => GROUP1003,
        1004 => GROUP1004,
        -1 if kind == 2 => GROUP1001,
        -1 => GROUP1000,
        _ => &[],
    }
}
fn choose(weights: &[i64], random: &mut impl LootRandom) -> Result<usize, StoreError> {
    let total = weights.iter().sum();
    let mut roll = random.draw(DrawKind::NextMax, 0, total)?;
    if roll < 0 || roll >= total {
        return Err(invalid());
    }
    for (i, &weight) in weights.iter().enumerate() {
        if roll < weight {
            return Ok(i);
        }
        roll -= weight;
    }
    Err(invalid())
}
fn ranges(rule: Rule) -> [(i64, i64); 3] {
    if rule.rarity == 3 {
        [(10, 35), (20, 40), (40, 65)]
    } else {
        [(0, 25), (10, 30), (30, 55)]
    }
}
/// Source's four RNG calls per option: kind, unique id, first and second weight.
pub fn roll(item: i64, random: &mut impl LootRandom) -> Result<Seal, StoreError> {
    let rule = rule(item)?.ok_or_else(invalid)?;
    let count = choose(
        if rule.rarity == 3 {
            &[10000, 3000, 200]
        } else {
            &[10000, 600]
        },
        random,
    )? + 1;
    let mut result = Seal {
        count: count as u8,
        ids: Vec::new(),
        w1: Vec::new(),
        w2: Vec::new(),
    };
    for _ in 0..count {
        let kinds = [
            7000,
            7000,
            if rule.rarity == 2 && rule.level <= 30 {
                3000
            } else {
                2500
            },
        ];
        let kind = choose(&kinds, random)?;
        let options = pool(rule.group, kind);
        let weights: Vec<_> = options
            .iter()
            .map(|(id, weight)| if result.ids.contains(id) { 0 } else { *weight })
            .collect();
        let id = options[choose(&weights, random)?].0;
        result.ids.push(id);
        let (low, high) = ranges(rule)[kind];
        for field in [&mut result.w1, &mut result.w2] {
            let value = random.draw(DrawKind::NextMax, 0, high - low + 1)?;
            if !(0..=high - low).contains(&value) {
                return Err(invalid());
            }
            field.push((low + value) as u8);
        }
    }
    Ok(result)
}
/// Test an observed source or runtime roll without treating random output as a constant.
pub fn valid_roll(item: i64, seal: &Seal) -> Result<bool, StoreError> {
    let Some(rule) = rule(item)? else {
        return Ok(false);
    };
    let count = usize::from(seal.count);
    if count == 0
        || count > if rule.rarity == 2 { 2 } else { 3 }
        || seal.ids.len() != count
        || seal.w1.len() != count
        || seal.w2.len() != count
        || seal.ids.iter().collect::<BTreeSet<_>>().len() != count
    {
        return Ok(false);
    }
    Ok((0..count).all(|i| {
        (0..3).any(|kind| {
            let (lo, hi) = ranges(rule)[kind];
            pool(rule.group, kind)
                .iter()
                .any(|(id, _)| *id == seal.ids[i])
                && (lo..=hi).contains(&i64::from(seal.w1[i]))
                && (lo..=hi).contains(&i64::from(seal.w2[i]))
        })
    }))
}
fn request_slot(body: &[u8]) -> Option<i32> {
    if body.len() != 4 || body[2..] != [255, 255] {
        None
    } else {
        Some(i32::from(u16::from_le_bytes([body[0], body[1]])))
    }
}
fn int_field(state: &Value, field: &str) -> i32 {
    state
        .get(field)
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
}
fn inventory_target(state: &Value, slot: i32, now: i64) -> Option<(i64, i64)> {
    let inventory = state.get("inventory")?.as_array()?;
    let mut target = None;
    // Original GetInventory skips malformed shapes/nonnumeric fields, and a
    // numeric overflow aborts the entire getter. Check all rows, before target.
    for cells in inventory
        .iter()
        .filter_map(Value::as_array)
        .filter(|v| v.len() >= 3)
    {
        let s = if cells[0].is_number() {
            i32::try_from(cells[0].as_i64()?).ok()?
        } else {
            -1
        };
        let item = if cells[1].is_number() {
            cells[1].as_i64()?
        } else {
            0
        };
        let count = if cells[2].is_number() {
            cells[2].as_i64()?
        } else {
            0
        };
        if s != slot || item <= 0 || count <= 0 {
            continue;
        }
        if item >= 100000000 && crate::craft::growth_expired(state, s, item, now) {
            continue;
        }
        if !crate::period_inventory::visible(state, s, item, false, now) {
            continue;
        }
        if target.is_some() {
            return None;
        }
        target = Some((item, count));
    }
    target
}
/// Prepare the source mutation. No failure response exists for C393.
pub fn plan(
    selected: &CharacterRecord,
    body: &[u8],
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<CharacterRecord>, StoreError> {
    let Some(slot) = request_slot(body) else {
        return Ok(None);
    };
    let mut state = selected.state()?;
    let end = 40 + 8 * int_field(&state, "inventory_expansion_stage").clamp(0, 3);
    let key = slot.to_string();
    if !(9..=end).contains(&slot)
        || ["equipment_lock", "inventory_locks", "sort_lock", "unsealed"]
            .iter()
            .any(|field| {
                state
                    .get(field)
                    .filter(|v| !v.is_null())
                    .is_some_and(|v| v.as_object().is_none_or(|map| map.contains_key(&key)))
            })
    {
        return Ok(None);
    }
    let Some((item, 1)) = inventory_target(&state, slot, now) else {
        return Ok(None);
    };
    if rule(item)?.is_none() {
        return Ok(None);
    }
    // All catalog rows are source equipment, therefore the ordinary equipment tab.
    let gold = int_field(&state, "gold").max(0);
    if gold < 150 {
        return Ok(None);
    }
    let seal = roll(item, random)?;
    if state.get("unsealed").is_none_or(Value::is_null) {
        state["unsealed"] = json!({});
    }
    state["unsealed"][&key] = serde_json::to_value(&seal).map_err(|_| invalid())?;
    state["gold"] = json!(gold - 150);
    // GetUnsealed reads in key order and can stop on a malformed older value.
    // Require the newly rolled result to be readable, as the original does.
    let mut attributes = [0; 143];
    if !crate::personal_cargo::apply_slot_seal(&mut attributes, &state, slot)
        || attributes[61] != seal.count
        || [&seal.ids, &seal.w1, &seal.w2]
            .into_iter()
            .enumerate()
            .any(|(i, bytes)| attributes[62 + i * 3..62 + i * 3 + bytes.len()] != bytes[..])
    {
        return Ok(None);
    }
    let mut next = selected.clone();
    next.state_json = state.to_string();
    Ok(Some(next))
}
/// C393 commits then emits two N14 frames, without a class-1 C393 success ACK.
pub fn execute(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    body: &[u8],
    now: i64,
    selected_fixed_revision: Option<i64>,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    if request_slot(body).is_none() {
        return Ok(None);
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(None);
    };
    // Hosted sessions maintain the physical row and the separate source
    // logical fixed-material authority. Direct C# oracle rows may already be
    // projected. Never synthesize a fresh hidden revision for an old peer.
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    let Some(mut next) = plan(&runtime, body, now, &mut TrustedLootRandom)? else {
        return Ok(None);
    };
    if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
        != selected_fixed_revision
    {
        return Ok(None);
    }
    // The original CommitCharacterState compares exact old bytes, not merely
    // JSON equality. The authority view strips only verified fixed rows.
    let selected_physical =
        match crate::selection_switch::source_selected_physical(&snapshot, &runtime) {
            Ok(row) => row,
            Err(StoreError::InvalidRecord) => return Ok(None),
            Err(error) => return Err(error),
        };
    if physical.state_json != selected_physical.state_json {
        return Ok(None);
    }
    next = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
    next = crate::selection_switch::commit_projection(&snapshot, physical, &next, now)?;
    let mut prepared =
        match store.save_native_world_stage(&snapshot, &next, &snapshot.globals, true) {
            Ok(value) => value,
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(None),
            Err(e) => return Err(e),
        };
    let slot = request_slot(body).ok_or_else(invalid)?;
    let state = prepared.character.state()?;
    let (item, count) = inventory_target(&state, slot, now).ok_or_else(invalid)?;
    let maximum =
        crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
    let item_body = crate::ordinary3_pickup::item_update(&state, slot, item, count, maximum)?;
    let mut wallet = vec![0; 156];
    wallet[1] = 1;
    wallet[9..13].copy_from_slice(&(int_field(&state, "gold").max(0) as u32).to_le_bytes());
    prepared.packets = [item_body, wallet]
        .into_iter()
        .map(|body| EntryPacket {
            class: 0,
            opcode: 14,
            body,
            compressed: false,
        })
        .collect();
    Ok(Some(prepared))
}

/// Publish exactly the planned source notification prefix on the caller's
/// real native writer. A transport error stops subsequent notifications, but
/// the prior SQL commit must never be undone.
pub fn publish<E>(
    prepared: &PreparedSessionCommand,
    mut publish: impl FnMut(&EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    for packet in &prepared.packets {
        publish(packet)?;
    }
    Ok(())
}
