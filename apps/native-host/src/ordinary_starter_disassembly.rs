//! NPC C26. Preserve the #483 starter transaction outside the optional
//! story campaign. Both paths require pre-existing owner equipment.
#[path = "ordinary_story_disassembly.rs"]
mod story;
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

const ITEM: i64 = 14400;
const REMAINING_STARTER_ARMOR: [(i64, i64); 4] =
    [(13, 10400), (14, 16400), (15, 12400), (16, 18400)];
const BAD_SLOT: &str = "该位置没有可用装备，请刷新背包后重选。";
const DUPLICATE: &str = "同一件装备不能重复选择。";
const BAD_SELECTION: &str = "请重新选择装备栏中要分解的物品。";
const SAVE_FAILED: &str = "未能保存分解结果，请刷新背包后重试。";
const LOCKED: &str = "所选装备或所在格已锁定，请先解除锁定。";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

pub(crate) struct Outcome {
    pub(crate) saved: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}

fn reject(notice: Option<&str>) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 26, vec![0, 20, 0])];
    if let Some(notice) = notice {
        crate::mailbox_commands::activity(&mut packets, notice, true)?;
    }
    Ok(Outcome {
        saved: None,
        packets,
    })
}

fn slot(body: &[u8]) -> Result<u16, Option<&'static str>> {
    if body.len() < 8 {
        return Err(None);
    }
    // Exact observed original NPC11/no extractor, ordinary gear list.
    if body[..7] != [0, 255, 255, 11, 0, 0, 0] {
        return Err(Some(BAD_SELECTION));
    }
    if body.len() == 12 && body[7] == 2 && body[8..10] == body[10..12] {
        return Err(Some(DUPLICATE));
    }
    if body.len() != 10 || body[7] != 1 {
        return Err(Some(BAD_SELECTION));
    }
    let slot = u16::from_le_bytes([body[8], body[9]]);
    if !(9..=40).contains(&slot) {
        return Err(Some(BAD_SLOT));
    }
    Ok(slot)
}

/// C# GetInventory rejects the whole getter on numeric overflow; its
/// WriteReceivedItems rejects duplicate projected positions and WithInventory
/// emits sorted triples. This exact source fixture may not consume a legal
/// target while silently retaining a malformed/hidden sibling row.
pub(crate) fn canonical_inventory(state: &Value, now: i64, campaign: bool) -> bool {
    use dof100_domain::native_shared_materials::SharedMaterialKind;
    let Some(rows) = state.get("inventory").and_then(Value::as_array) else {
        return false;
    };
    let mut canonical = Vec::with_capacity(rows.len());
    let mut last = 0;
    for raw in rows {
        let Some(row) = raw.as_array().filter(|r| r.len() == 3) else {
            return false;
        };
        let Some(slot) = row[0].as_i64().and_then(|n| i32::try_from(n).ok()) else {
            return false;
        };
        let Some(item) = row[1]
            .as_i64()
            .filter(|n| *n > 0 && *n <= i64::from(u32::MAX))
        else {
            return false;
        };
        let Some(count) = row[2]
            .as_i64()
            .filter(|n| *n > 0 && *n <= i64::from(i32::MAX))
        else {
            return false;
        };
        // Fixed material entries belong to the separate authoritative pool.
        let allowed = slot == 1 && item == 1
            || if campaign {
                (3..=362).contains(&slot)
            } else {
                matches!(slot,3..=8|9..=40|65..=96|121..=152)
            };
        if !allowed
            || slot <= last
            || SharedMaterialKind::ALL
                .iter()
                .any(|kind| i64::from(kind.item()) == item)
        {
            return false;
        }
        last = slot;
        canonical.push((slot, item, count));
    }
    // The source-compatible getter also observes periods/growth, and may
    // fold old aliases. Refuse any filtered/folded or unprojectable sibling.
    crate::period_inventory::effective_inventory(state, now) == canonical
        && crate::inventory::rows_at(state, now).is_ok_and(|rows| rows == canonical)
}

/// Source durability/craft readers parse integer dictionary keys, not
/// literal JSON property names. A signed/zero-padded/whitespace alias can
/// affect the actual target while remaining invisible to literal removal.
/// Refuse any noncanonical key in these known maps and all fixed-cell keys;
/// never normalize aliases or erase them as part of this narrow operation.
pub(crate) fn canonical_position_metadata(state: &Value) -> bool {
    for name in [
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        let Some(value) = state.get(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = value.as_object() else {
            return false;
        };
        if map.keys().any(|key| {
            key.parse::<i32>().ok().is_none_or(|slot| {
                slot < 0 || key != &slot.to_string() || (363..=374).contains(&slot)
            })
        }) {
            return false;
        }
    }
    true
}
struct Plan {
    row: CharacterRecord,
    globals: Value,
    packets: Vec<EntryPacket>,
}

fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    slot: u16,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Result<Plan, &'static str>, StoreError> {
    let owner = &row.account_id;
    if row.job != 2
        || row.level != 1
        || snapshot.account.id != *owner
        || !snapshot.characters.iter().any(|r| r == row)
        || crate::legacy_fixed::blocked(&snapshot.globals, owner)
        || crate::ordinary_armor_catalog::lookup(ITEM).is_none()
    {
        return Ok(Err(BAD_SLOT));
    }
    let mut state = row.state()?;
    if state["grow_type"].as_i64() != Some(1)
        || state
            .get("inventory_expansion_stage")
            .is_some_and(|v| !v.is_null() && v.as_i64() != Some(0))
    {
        return Ok(Err(BAD_SLOT));
    }
    if !canonical_inventory(&state, now, false) || !canonical_position_metadata(&state) {
        return Ok(Err(BAD_SLOT));
    }
    let slot_i32 = i32::from(slot);
    let key = slot.to_string();
    let Some(inventory) = state["inventory"].as_array() else {
        return Ok(Err(BAD_SLOT));
    };
    // Original input is an existing unique actual bag instance; no source
    // is inferred from the request, and the other starter armor remains worn.
    if !crate::personal_cargo_sort::exact_triple(&state, false, (slot_i32, ITEM, 1))
        || inventory
            .iter()
            .filter(|r| r[1].as_i64() == Some(ITEM))
            .count()
            != 1
        || !crate::main_bag_moves::gear_positions_known(&state, &[slot_i32, 367, 369])
    {
        return Ok(Err(BAD_SLOT));
    }
    let Some(worn) = state["equipment"].as_array() else {
        return Ok(Err(BAD_SLOT));
    };
    if worn
        .iter()
        .any(|r| r[0].as_i64() == Some(12) || r[1].as_i64() == Some(ITEM))
        || REMAINING_STARTER_ARMOR.iter().any(|&(part, id)| {
            worn.iter().filter(|r| r[0].as_i64() == Some(part)).count() != 1
                || !worn.iter().any(|r| r == &json!([part, id]))
        })
    {
        return Ok(Err(BAD_SLOT));
    }
    // This source fixture has no protection entries. Do not mispublish an
    // unsupported ReplayBagProtection suffix or consume opaque instance data.
    for name in ["equipment_lock", "inventory_locks", "sort_lock"] {
        if state
            .get(name)
            .is_some_and(|v| !v.is_null() && !v.as_object().is_some_and(serde_json::Map::is_empty))
        {
            return Ok(Err(LOCKED));
        }
    }
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        if state
            .get(name)
            .is_some_and(|v| !v.is_null() && !v.is_object())
        {
            return Ok(Err(BAD_SLOT));
        }
        for fixed in ["367", "369"] {
            if state[name].get(fixed).is_some() {
                return Ok(Err(BAD_SLOT));
            }
        }
    }
    // Actual source ordinary starter has no seal/craft/ability/expiry at
    // its bag position. Reject rather than destroy a non-original instance.
    for name in [
        "unsealed",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        if state[name].get(&key).is_some_and(|v| !v.is_null()) {
            return Ok(Err(BAD_SLOT));
        }
    }
    if state["durability"]
        .get(&key)
        .is_some_and(|v| v.as_i64() != Some(25))
    {
        return Ok(Err(BAD_SLOT));
    }
    let pool = &snapshot.globals["AccountFixedMaterials"][owner];
    let Some(rev) = pool["Revision"].as_i64().filter(|v| *v >= 0) else {
        return Ok(Err(BAD_SLOT));
    };
    if pool["Version"].as_i64() != Some(1)
        || pool.as_object().is_none_or(|m| m.len() != 3)
        || pool["Counts"]
            .as_array()
            .is_none_or(|counts| counts.len() != 12 || counts.iter().any(|v| v.as_i64() != Some(0)))
    {
        return Ok(Err(BAD_SLOT));
    }
    // Validate the canonical existing physical pool and projection before
    // any draw. Never normalize a legacy material row into new entitlement.
    crate::selection_switch::commit_view(snapshot, row)?;
    let next_rev = rev.checked_add(1).ok_or_else(invalid)?;
    let inventory = state["inventory"].as_array_mut().ok_or_else(invalid)?;
    let Some(index) = inventory.iter().position(|r| r == &json!([slot, ITEM, 1])) else {
        return Ok(Err(BAD_SLOT));
    };
    inventory.remove(index);
    if let Some(map) = state.get_mut("durability").and_then(Value::as_object_mut) {
        map.shift_remove(&key);
    }
    // Source CommitCharacterState can prune a skill switch. The actual #483
    // owner had no such change; don't make a wider skill-switch mutation.
    let selected = crate::selection_switch::source_selected_runtime(snapshot, row)?;
    if crate::skill_switch_projection::prune_missing_on_commit(&selected, &state, now)? != state {
        return Ok(Err(BAD_SLOT));
    }
    // Source Random.Next(5,11), no extra color and one white soul.
    let quantity = random.draw(DrawKind::NextRange, 5, 11)?;
    if !(5..=10).contains(&quantity) {
        return Err(invalid());
    }
    let mut globals = snapshot.globals.clone();
    globals["AccountFixedMaterials"][owner]["Revision"] = json!(next_rev);
    globals["AccountFixedMaterials"][owner]["Counts"][4] = json!(quantity);
    globals["AccountFixedMaterials"][owner]["Counts"][6] = json!(1);
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    let mut planned = snapshot.clone();
    planned.globals = globals.clone();
    let mut ack = vec![1, 1];
    ack.extend(slot.to_le_bytes());
    ack.extend([0, 255, 255, 2]);
    for (slot, item, count) in [(367u16, 3037u32, quantity as u32), (369, 10100115, 1)] {
        ack.extend(slot.to_le_bytes());
        ack.extend(item.to_le_bytes());
        ack.extend(count.to_le_bytes());
    }
    let bag = crate::inventory::main_bag_body(&planned, &candidate, now)?;
    Ok(Ok(Plan {
        row: candidate,
        globals,
        packets: vec![packet(1, 26, ack), packet(0, 13, bag)],
    }))
}

pub(crate) struct Context {
    pub(crate) current: bool,
    pub(crate) original_town: bool,
    pub(crate) activities_closed: bool,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}

pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| c.current && c.original_town && c.activities_closed)
    else {
        return reject(None);
    };
    let campaign = crate::campaign86::configured()?.is_some();
    let parsed = if campaign {
        story::slots(body)
    } else {
        slot(body).map(|slot| vec![slot])
    };
    let slots = match parsed {
        Ok(slots) => slots,
        Err(reason) => return reject(reason),
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
    else {
        return reject(Some(BAD_SLOT));
    };
    if !(selected == physical
        || crate::selection_switch::source_selected_physical(&snapshot, selected)
            .ok()
            .as_ref()
            == Some(physical))
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return reject(Some(BAD_SLOT));
    }
    let candidate = if campaign {
        story::plan(&snapshot, physical, &slots, c.now, &mut TrustedLootRandom)
    } else {
        plan(&snapshot, physical, slots[0], c.now, &mut TrustedLootRandom)
    };
    let planned = match candidate {
        Ok(Ok(plan)) => plan,
        Ok(Err(reason)) => return reject(Some(reason)),
        Err(StoreError::InvalidRecord) => return reject(Some(BAD_SLOT)),
        Err(error) => return Err(error),
    };
    // Single existing role/world CAS: destruction and all material
    // outputs must survive together. No material-only write path exists.
    let saved = match store.save_native_world_stage(&snapshot, &planned.row, &planned.globals, true)
    {
        Ok(saved) => saved,
        Err(StoreError::RevisionConflict | StoreError::InvalidRecord | StoreError::Unavailable) => {
            return reject(Some(SAVE_FAILED));
        }
        Err(error) => return Err(error),
    };
    Ok(Outcome {
        saved: Some(saved),
        packets: planned.packets,
    })
}

#[cfg(test)]
pub(crate) fn recycle_story_fixture(
    s: &mut NativeAccountSnapshot,
    row: &mut CharacterRecord,
    now: i64,
) {
    struct Minimum;
    impl LootRandom for Minimum {
        fn draw(&mut self, _kind: DrawKind, min: i64, _max: i64) -> Result<i64, StoreError> {
            Ok(min)
        }
    }
    recycle_loot(s, row, now, &mut Minimum);
}
#[cfg(test)]
pub(crate) fn recycle_loot(
    s: &mut NativeAccountSnapshot,
    row: &mut CharacterRecord,
    now: i64,
    random: &mut impl LootRandom,
) {
    let bag = crate::tutorial_flags::inventory(&row.state().unwrap(), now);
    let catalog = crate::quest_progress::NativeQuestProgressCatalog::pinned().unwrap();
    let slots: Vec<u16> = bag
        .iter()
        .filter_map(|&(pos, id, _)| {
            let (part, rarity) = story::equipment(catalog, id);
            ((9..=40).contains(&pos) && matches!(part,11..=16|21..=23) && (0..=2).contains(&rarity))
                .then_some(pos as u16)
        })
        .collect();
    if !slots.is_empty() {
        s.characters[0] = row.clone();
        let next = story::plan(s, row, &slots, now, random).unwrap().unwrap();
        s.globals = next.globals;
        *row = next.row;
        s.characters[0] = row.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct NoDraw;
    impl LootRandom for NoDraw {
        fn draw(&mut self, _: DrawKind, _: i64, _: i64) -> Result<i64, StoreError> {
            panic!("malformed source state must be rejected before any draw")
        }
    }

    #[test]
    #[ignore = "actual #483 source-owned pre-C26 fixture; no SQL mutation or fabricated entitlement"]
    fn source_owned_malformed_siblings_and_aliases_reject_before_plan() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_ARAD_BOX_SHOP_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        assert_eq!(source["OrdinaryStarterDisassembly"], true);
        let source_case = source["Steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["Name"] == "ordinary-disassembly")
            .unwrap();
        let before = &source_case["Before"];
        let row: CharacterRecord =
            serde_json::from_str(before["Characters"][0].as_str().unwrap()).unwrap();
        let account: crate::store::AccountRecord =
            serde_json::from_str(before["Accounts"][0].as_str().unwrap()).unwrap();
        assert_eq!(row.account_id, account.id);
        assert_eq!(
            row.account_id,
            std::env::var("CN100_TEST_GAME_OWNER").unwrap()
        );
        let globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
        let slot = u16::try_from(source["Destination"].as_u64().unwrap()).unwrap();
        let now = (source_case["Now"].as_u64().unwrap() / 1000) as i64;
        let genuine = row.state().unwrap();
        assert!(canonical_inventory(&genuine, now, false));
        assert!(canonical_position_metadata(&genuine));
        let mut negatives = Vec::new();
        for sibling in [
            json!([2147483648u64, 1110, 1]),        // original GetInt32 overflow
            json!([65, 9223372036854775808u64, 1]), // GetInt64 item overflow
            json!([65, 1110, 9223372036854775808u64]), // count overflow
            json!([65, 1110, 0]),                   // silently filtered source row
            json!([65, 1110, 1, 0]),                // WithInventory would erase extra data
            json!([65, "1110", 1]),                 // nonnumeric row
            json!([367, 3037, 1]),                  // unauthorized physical shared slot
            json!([121, 10100115, 1]),              // misplaced original soul alias
        ] {
            let mut state = genuine.clone();
            state["inventory"].as_array_mut().unwrap().push(sibling);
            negatives.push(state);
        }
        let mut duplicate = genuine.clone();
        duplicate["inventory"]
            .as_array_mut()
            .unwrap()
            .extend([json!([65, 1110, 1]), json!([65, 1111, 1])]);
        negatives.push(duplicate);
        let mut unsorted = genuine.clone();
        unsorted["inventory"]
            .as_array_mut()
            .unwrap()
            .extend([json!([66, 1111, 1]), json!([65, 1110, 1])]);
        negatives.push(unsorted);
        for (map, key, value) in [
            ("durability", format!("0{slot}"), json!(25)),
            ("durability", format!("+{slot}"), json!(25)),
            (
                "equipment_craft",
                format!(" {slot} "),
                json!({"Item":ITEM,"NoDisassembly":true}),
            ),
            ("change_ability", "0367".to_owned(), json!([3037, 0])),
            ("unsealed", "+369".to_owned(), json!({"count":1})),
            ("adventure_item_expiry", " 369 ".to_owned(), json!(1)),
            ("equipment_lock", format!("0{slot}"), json!(true)),
            ("sort_lock", "367".to_owned(), json!(true)),
            ("equipment_craft", "2147483648".to_owned(), json!({})),
        ] {
            let mut state = genuine.clone();
            if !state[map].is_object() {
                state[map] = json!({});
            }
            state[map][key] = value;
            negatives.push(state);
        }
        assert_eq!(negatives.len(), 19);
        for state in negatives {
            let mut malformed = row.clone();
            malformed.state_json = state.to_string();
            let baseline = NativeAccountSnapshot {
                revision: before["Revision"].as_i64().unwrap(),
                globals: globals.clone(),
                account: account.clone(),
                characters: vec![malformed.clone()],
            };
            assert!(matches!(
                plan(&baseline, &malformed, slot, now, &mut NoDraw),
                Ok(Err(_))
            ));
            // The private planner has no store connection, no draw and
            // returned no commit candidate. Keep the entire malformed
            // snapshot verbatim; no normalization, deletion or credit.
            assert_eq!(baseline.characters[0], malformed);
            assert_eq!(baseline.globals, globals);
        }
        println!("STARTER_DISASSEMBLY_MALFORMED_PASS cases=19 draws=0 candidates=0 writes=0");
    }
}
