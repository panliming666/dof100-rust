//! Original deterministic ordinary material production. Reuses the pinned
//! domain recipes and the native source writer; no new material source or access.
use crate::{
    land_assembly_ordinary::Outcome,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::{RogerRecipe, roger_material_stack_limit};
use dof100_wire::{
    Production25Accepted, Production25Debit, Production25Reply, Production25Request,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
const INVALID: &str = "请在罗杰或梅尔文的生产窗口确认有效配方与数量。";
const LOCATION: &str = "请回到城镇的罗杰或梅尔文生产窗口。";
const GOLD: &str = "金币不足，未进行生产。";
const MATERIAL: &str = "配方材料数量不足，或所在格位已锁定。";
const CAPACITY: &str = "请为成品留出可用的材料栏空间。";
const CHANGED: &str = "背包已变化，请重新打开生产窗口。";
const SAVE: &str = "生产未保存，请重新确认材料和金币。";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) struct Context {
    pub(crate) current: bool,
    pub(crate) ordinary_town: bool,
    pub(crate) town: u32,
    pub(crate) area: u32,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) publish_quests: bool,
}
fn location(row: &CharacterRecord, town: u32, area: u32) -> Result<bool, StoreError> {
    if !crate::town_movement::resume::TownResumeCatalog::pinned()?
        .contains_public_region(town, area)
    {
        return Ok(false);
    }
    Ok(match (town, area) {
        (40, 0 | 3) => {
            row.level >= 17
                && crate::quests::NativeQuestCatalog::pinned()?
                    .effective_completed(row)?
                    .contains(&if area == 0 { 3156 } else { 3159 })
        }
        (6, 0) => {
            row.level >= 63
                && crate::quests::ids(&row.state()?, "completed_quests")?.contains(&3515)
        }
        _ => false,
    })
}
type Bag = Vec<(i32, i64, i64)>;
fn plain(state: &Value, slot: i32) -> bool {
    ![
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ]
    .iter()
    .any(|name| {
        state.get(*name).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_object()
                .is_none_or(|map| map.keys().any(|k| k.parse::<i32>().ok() == Some(slot)))
        })
    })
}
fn totals(bag: &Bag) -> Result<BTreeMap<i64, i64>, StoreError> {
    let mut map = BTreeMap::<i64, i64>::new();
    for &(_, item, count) in bag {
        let old = map.entry(item).or_default();
        *old = old.checked_add(count).ok_or_else(invalid)?;
    }
    Ok(map)
}
struct Plan {
    row: CharacterRecord,
    debits: Vec<Production25Debit>,
    output: u32,
    slot: i32,
    quantity: u16,
}
fn plan(
    row: &CharacterRecord,
    request: Production25Request,
    c: &Context,
    reason: &mut String,
) -> Result<Option<Plan>, StoreError> {
    *reason = INVALID.into();
    if row.level < 1
        || !(0..16).contains(&row.job)
        || !location(row, c.town, c.area)?
        || request.quantity == 0
    {
        return Ok(None);
    }
    let Some(recipe) = RogerRecipe::lookup(request.recipe) else {
        return Ok(None);
    };
    let Some(input_cap) =
        roger_material_stack_limit(recipe.ingredient).and_then(|v| i64::try_from(v).ok())
    else {
        return Ok(None);
    };
    let Some(output_cap) =
        roger_material_stack_limit(recipe.output).and_then(|v| i64::try_from(v).ok())
    else {
        return Ok(None);
    };
    let input = i64::from(recipe.ingredient);
    let output = i64::from(recipe.output);
    let quantity = i64::from(request.quantity);
    let price = i64::from(recipe.gold) * quantity;
    let required = i64::from(recipe.required) * quantity;
    if input == output
        || price <= 0
        || required <= 0
        || required > i64::from(i32::MAX)
        || quantity > output_cap
        || [input, output].into_iter().any(|item| {
            crate::period_inventory::classify(item) != 0
                || crate::period_inventory::voucher_days(item) != 0
        })
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let before = state.clone();
    *reason = GOLD.into();
    let Some(gold) = state
        .get("gold")
        .and_then(Value::as_i64)
        .filter(|n| (0..=i64::from(i32::MAX)).contains(n))
    else {
        return Ok(None);
    };
    if price > gold {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&state, c.now);
    *reason = MATERIAL.into();
    let Some(raw) = state.get("inventory").and_then(Value::as_array) else {
        return Ok(None);
    };
    if raw.iter().any(|entry| {
        let Some(fields) = entry.as_array().filter(|v| v.len() == 3) else {
            return true;
        };
        let (Some(pos), Some(item), Some(count)) = (
            fields[0].as_i64().and_then(|v| i32::try_from(v).ok()),
            fields[1].as_i64(),
            fields[2].as_i64(),
        ) else {
            return true;
        };
        !(pos >= 3 || pos == 1 && item == 1) || item <= 0 || count <= 0
    }) || bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len()
    {
        return Ok(None);
    }
    let old = bag.clone();
    let last = 152 + crate::tutorial_flags::expansion(&state);
    let mut inputs = bag
        .iter()
        .copied()
        .filter(|v| {
            v.1 == input
                && (121..=last).contains(&v.0)
                && (1..=input_cap).contains(&v.2)
                && plain(&state, v.0)
        })
        .collect::<Vec<_>>();
    inputs.sort_unstable_by_key(|v| v.0);
    let mut debits = vec![];
    let mut left = required;
    for (slot, _, count) in inputs {
        let take = count.min(left);
        let at = bag.iter().position(|v| v.0 == slot).ok_or_else(invalid)?;
        bag[at].2 -= take;
        if bag[at].2 == 0 {
            bag.remove(at);
            if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, c.now) {
                return Ok(None);
            }
        }
        debits.push(Production25Debit {
            slot: u16::try_from(slot).map_err(|_| invalid())?,
            quantity: u32::try_from(take).map_err(|_| invalid())?,
        });
        left -= take;
        if left == 0 {
            break;
        }
    }
    if left != 0 {
        return Ok(None);
    }
    debits.push(Production25Debit {
        slot: 0,
        quantity: u32::try_from(price).map_err(|_| invalid())?,
    });
    *reason = CAPACITY.into();
    // Original PlaceInBag chooses first compatible existing stack in stored order.
    let slot = if let Some(at) = bag.iter().position(|v| {
        v.1 == output
            && (121..=last).contains(&v.0)
            && v.2 > 0
            && v.2 <= output_cap - quantity
            && plain(&before, v.0)
    }) {
        bag[at].2 += quantity;
        bag[at].0
    } else {
        let Some(pos) =
            (121..=last).find(|pos| plain(&before, *pos) && !bag.iter().any(|v| v.0 == *pos))
        else {
            return Ok(None);
        };
        bag.push((pos, output, quantity));
        pos
    };
    state["gold"] = serde_json::json!(gold - price);
    *reason = CHANGED.into();
    let Some(mut next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, c.now, |item| {
            (item == output).then_some(0)
        })?
    else {
        return Ok(None);
    };
    let checked = next.state()?;
    let mut actual = crate::tutorial_flags::inventory(&checked, c.now);
    actual.sort_unstable();
    bag.sort_unstable();
    let mut expected = totals(&old)?;
    *expected.get_mut(&input).ok_or_else(invalid)? -= required;
    expected.retain(|_, n| *n != 0);
    let added = expected.entry(output).or_default();
    *added = added.checked_add(quantity).ok_or_else(invalid)?;
    if checked.get("gold").and_then(Value::as_i64) != Some(gold - price)
        || actual != bag
        || totals(&actual)? != expected
        || [
            "equipment",
            "pet_inventory",
            "skill_switch_cn",
            "completed_quests",
            "accepted_quests",
        ]
        .into_iter()
        .any(|key| checked.get(key) != before.get(key))
    {
        return Ok(None);
    }
    next.state_json = crate::pet_artifact_moves::source_state(&checked)?;
    Ok(Some(Plan {
        row: next,
        debits,
        output: recipe.output,
        slot,
        quantity: request.quantity,
    }))
}
#[cfg(test)]
pub(crate) fn quest_material(row: &CharacterRecord, now: i64) -> CharacterRecord {
    let mut reason = String::new();
    plan(
        row,
        Production25Request {
            recipe: 5072,
            quantity: 50,
        },
        &Context {
            current: true,
            ordinary_town: true,
            town: 40,
            area: 0,
            now,
            fixed_revision: None,
            publish_quests: true,
        },
        &mut reason,
    )
    .unwrap()
    .unwrap_or_else(|| panic!("production 5072: {reason}"))
    .row
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(packets: &mut Vec<EntryPacket>, text: &str) -> Result<(), StoreError> {
    for short in [false, true] {
        packets.push(packet(
            0,
            488,
            crate::town_entry::activity_body(text, short)?,
        ));
    }
    Ok(())
}
fn reject(current: bool, reason: &str) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 25, Production25Reply::Rejected.encode())];
    if current {
        feedback(&mut packets, &format!("{reason}未扣材料或金币。"))?;
    }
    Ok(Outcome {
        prepared: None,
        packets,
    })
}
fn replies(
    snapshot: &NativeAccountSnapshot,
    p: &Plan,
    c: &Context,
) -> Result<Vec<EntryPacket>, StoreError> {
    let raw = crate::ordinary3_pickup::item_update(
        &p.row.state()?,
        p.slot,
        i64::from(p.output),
        i64::from(p.quantity),
        0,
    )?;
    let item = dof100_wire::InventoryRow153::decode(raw.get(3..).ok_or_else(invalid)?)
        .map_err(|_| invalid())?;
    let ack = Production25Accepted::new(p.debits.clone(), item).map_err(|_| invalid())?;
    let mut packets = vec![packet(1, 25, Production25Reply::Accepted(ack).encode())];
    if c.publish_quests {
        let runtime = crate::inventory::runtime_row(snapshot, &p.row, c.now)?;
        packets.push(packet(
            0,
            561,
            crate::quest_progress::NativeQuestProgressView::new(
                &runtime,
                crate::quests::NativeQuestCatalog::pinned()?,
                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                c.now,
            )?
            .active561()?,
        ));
    }
    feedback(
        &mut packets,
        &format!("材料生产完成，成品 ×{} 已放入材料栏。", p.quantity),
    )?;
    Ok(packets)
}
pub(crate) fn handle(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: Context,
) -> Result<Outcome, StoreError> {
    let Ok(request) = Production25Request::decode(body) else {
        return reject(context.current && selected.is_some(), LOCATION);
    };
    execute(store, selected, request, context)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Production25Request,
    c: Context,
) -> Result<Outcome, StoreError> {
    let current = c.current && selected.is_some();
    let Some(selected) = selected.filter(|_| c.current && c.ordinary_town) else {
        return reject(current, LOCATION);
    };
    if !location(selected, c.town, c.area)? {
        return reject(current, LOCATION);
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return reject(current, SAVE);
    };
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return reject(current, SAVE);
    }
    let mut reason = INVALID.to_string();
    let p = match plan(&runtime, request, &c, &mut reason) {
        Ok(Some(p)) => p,
        Ok(None) | Err(StoreError::InvalidRecord) => return reject(current, &reason),
        Err(e) => return Err(e),
    };
    let packets = match replies(&snapshot, &p, &c) {
        Ok(p) => p,
        Err(StoreError::InvalidRecord) => return reject(current, SAVE),
        Err(e) => return Err(e),
    };
    let mut next = crate::selection_switch::source_selected_physical(&snapshot, &p.row)
        .and_then(|v| crate::selection_switch::commit_projection(&snapshot, physical, &v, c.now))?;
    next.state_json = crate::pet_artifact_moves::source_state(&next.state()?)?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => Ok(Outcome {
            prepared: Some(saved),
            packets,
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            reject(current, SAVE)
        }
        Err(e) => Err(e),
    }
}
#[cfg(test)]
pub(crate) fn metadata() -> Vec<Value> {
    dof100_domain::ROGER_RECIPE_IDS
        .iter()
        .map(|id| {
            let r = RogerRecipe::lookup(*id).expect("pinned rule");
            serde_json::json!([id, r.ingredient, r.required, r.gold, r.output])
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn root(inventory: Value, gold: i64) -> CharacterRecord {
        CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:100,job:0,state_json:json!({"gold":gold,"inventory":inventory,"equipment":[],"pet_inventory":[],"completed_quests":[3156,3159]}).to_string(),favorite_slot:0,other:Default::default()}
    }
    fn ctx(town: u32, area: u32) -> Context {
        Context {
            current: true,
            ordinary_town: true,
            town,
            area,
            now: 1790000000,
            fixed_revision: None,
            publish_quests: false,
        }
    }
    #[test]
    fn all_fixed_recipes_actual_costs_and_one_output_stack() {
        for id in dof100_domain::ROGER_RECIPE_IDS {
            let r = RogerRecipe::lookup(id).unwrap();
            let role = root(
                json!([
                    [121, r.ingredient, 2 * i64::from(r.required)],
                    [122, r.output, 17]
                ]),
                100000,
            );
            let plan = plan(
                &role,
                Production25Request {
                    recipe: id,
                    quantity: 2,
                },
                &ctx(40, 0),
                &mut String::new(),
            )
            .unwrap()
            .unwrap();
            assert_eq!((plan.output, plan.slot, plan.quantity), (r.output, 122, 2));
            let state = plan.row.state().unwrap();
            assert_eq!(state["gold"], 100000 - 2 * i64::from(r.gold));
            assert_eq!(
                crate::tutorial_flags::inventory(&state, 1790000000),
                vec![(122, i64::from(r.output), 19)]
            );
        }
    }
    #[test]
    fn existing_melvin_qualification_locks_split_capacity_gold() {
        let mut role = root(
            json!([[121, 3228, 4], [122, 3228, 6], [123, 3241, 7]]),
            1500,
        );
        let request = Production25Request {
            recipe: 5101,
            quantity: 1,
        };
        assert!(!location(&role, 6, 0).unwrap());
        let mut state = role.state().unwrap();
        state["completed_quests"] = json!([3156, 3159, 3515]);
        role.state_json = state.to_string();
        assert!(location(&role, 6, 0).unwrap());
        role.level = 62;
        assert!(!location(&role, 6, 0).unwrap());
        role.level = 63;
        let p = plan(&role, request, &ctx(6, 0), &mut String::new())
            .unwrap()
            .unwrap();
        assert_eq!(
            p.debits
                .iter()
                .map(|v| (v.slot, v.quantity))
                .collect::<Vec<_>>(),
            [(121, 4), (122, 6), (0, 1500)]
        );
        assert_eq!(p.row.state().unwrap()["gold"], 0);
        state["sort_lock"] = json!({"122":true});
        role.state_json = state.to_string();
        let mut reason = String::new();
        assert!(
            plan(&role, request, &ctx(40, 0), &mut reason)
                .unwrap()
                .is_none()
        );
        assert_eq!(reason, MATERIAL);
        state["gold"] = json!(1499);
        role.state_json = state.to_string();
        assert!(
            plan(&role, request, &ctx(40, 0), &mut reason)
                .unwrap()
                .is_none()
        );
        assert_eq!(reason, GOLD);
        let mut inv = vec![[121, 3228, 11]];
        for slot in 122..=152 {
            inv.push([slot, 3135, 1]);
        }
        let full = root(json!(inv), 1500);
        assert!(
            plan(&full, request, &ctx(40, 0), &mut reason)
                .unwrap()
                .is_none()
        );
        assert_eq!(reason, CAPACITY);
        assert!(!location(&role, 40, 1).unwrap());
    }
}
