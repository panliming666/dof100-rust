//! Nine original ordinary fixed jewelry assembly recipes. Only the current
//! owner's existing drawing and three real fragments can pay for one fixed result.
//! No dungeon, source grant, store, quest advancement, random recipe or other assembly mode.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Copy)]
struct Recipe {
    drawing: u32,
    output: u32,
    ingredients: [u32; 3],
    name: &'static str,
}
const RECIPES: [Recipe; 9] = [
    Recipe {
        drawing: 10092904,
        output: 100300097,
        ingredients: [10092857, 10092858, 10092859],
        name: "梦幻水晶项链",
    },
    Recipe {
        drawing: 10092905,
        output: 100321882,
        ingredients: [10092863, 10092864, 10092865],
        name: "梦幻水晶戒指",
    },
    Recipe {
        drawing: 10092906,
        output: 100312032,
        ingredients: [10092860, 10092861, 10092862],
        name: "梦幻水晶手镯",
    },
    Recipe {
        drawing: 10092907,
        output: 100300098,
        ingredients: [10092866, 10092867, 10092868],
        name: "遗忘水晶项链",
    },
    Recipe {
        drawing: 10092908,
        output: 100321883,
        ingredients: [10092872, 10092873, 10092874],
        name: "遗忘水晶戒指",
    },
    Recipe {
        drawing: 10092909,
        output: 100312033,
        ingredients: [10092869, 10092870, 10092871],
        name: "遗忘水晶手镯",
    },
    Recipe {
        drawing: 10092910,
        output: 100300099,
        ingredients: [10092875, 10092876, 10092877],
        name: "堕落水晶项链",
    },
    Recipe {
        drawing: 10092911,
        output: 100321884,
        ingredients: [10092881, 10092882, 10092883],
        name: "堕落水晶戒指",
    },
    Recipe {
        drawing: 10092912,
        output: 100312034,
        ingredients: [10092878, 10092879, 10092880],
        name: "堕落水晶手镯",
    },
];
#[cfg(test)]
pub(crate) fn metadata() -> Vec<Value> {
    RECIPES
        .iter()
        .map(|r| serde_json::json!([r.drawing, r.output, r.ingredients, r.name]))
        .collect()
}
fn recipe(item: i64) -> Option<Recipe> {
    RECIPES
        .iter()
        .copied()
        .find(|r| i64::from(r.drawing) == item)
}
fn protected(state: &Value, slot: i32, names: &[&str]) -> bool {
    names.iter().any(|name| {
        state.get(*name).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_object()
                .is_none_or(|m| m.keys().any(|k| k.parse::<i32>().ok() == Some(slot)))
        })
    })
}
fn unlocked(state: &Value, slot: i32) -> bool {
    !protected(
        state,
        slot,
        &[
            "equipment_lock",
            "inventory_locks",
            "sort_lock",
            "adventure_item_expiry",
        ],
    )
}
fn plain_position(state: &Value, slot: i32) -> bool {
    !protected(
        state,
        slot,
        &[
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ],
    )
}
fn drawing_slot(pos: i32, extra: i32) -> bool {
    (3..=8).contains(&pos) || (65..=96 + extra).contains(&pos)
}
fn material_slot(pos: i32, extra: i32) -> bool {
    (121..=152 + extra).contains(&pos)
}
type Bag = Vec<(i32, i64, i64)>;
fn totals(bag: &Bag) -> Result<BTreeMap<i64, i64>, StoreError> {
    let mut total = BTreeMap::<i64, i64>::new();
    for &(_, item, count) in bag {
        let old = total.entry(item).or_default();
        *old = old.checked_add(count).ok_or_else(invalid)?;
    }
    Ok(total)
}
#[derive(Clone, Copy)]
struct Cost {
    slot: i32,
    item: i64,
}
struct Plan {
    row: CharacterRecord,
    recipe: Recipe,
    costs: Vec<Cost>,
    destination: i32,
}
pub(crate) fn parse(body: &[u8]) -> Option<i32> {
    if body.len() != 9 || body[4] != 0 || body[5..7] != [1, 0] || body[7] != 0 || body[8] != 1 {
        return None;
    }
    Some(i32::from_le_bytes(body[..4].try_into().ok()?))
}
const INITIAL: &str = "请检查所选组装图的栏位和道具锁。";
const CAPACITY: &str = "请为成品留出一个可用的装备栏空位。";
const SAVE: &str = "背包已发生变化，请重新打开图纸再试。";
fn plan(
    row: &CharacterRecord,
    slot: i32,
    now: i64,
    reason: &mut String,
) -> Result<Option<Plan>, StoreError> {
    *reason = INITIAL.into();
    if row.level < 1 {
        return Ok(None);
    }
    let mut state = row.state()?;
    let before = state.clone();
    let extra = crate::tutorial_flags::expansion(&state);
    if !drawing_slot(slot, extra) || !unlocked(&state, slot) || !plain_position(&state, slot) {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    // The source writer serializes effective rows as exactly three integers.
    // Reject malformed or unknown extended rows rather than losing their data.
    // Valid fixed materials and normal source period handling stay unchanged.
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
    }) || bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len()
    {
        return Ok(None);
    }
    let Some(drawing) = bag.iter().find(|r| r.0 == slot).copied() else {
        return Ok(None);
    };
    let Some(recipe) = recipe(drawing.1) else {
        return Ok(None);
    };
    if !(1..=i64::from(i32::MAX)).contains(&drawing.2)
        || crate::period_inventory::classify(drawing.1) != 0
    {
        return Ok(None);
    }
    let mut costs = vec![Cost {
        slot,
        item: drawing.1,
    }];
    for (i, id) in recipe.ingredients.iter().copied().enumerate() {
        let material = i64::from(id);
        let Some(entry) = bag
            .iter()
            .filter(|v| {
                v.1 == material
                    && (1..=100).contains(&v.2)
                    && material_slot(v.0, extra)
                    && unlocked(&state, v.0)
                    && plain_position(&state, v.0)
                    && crate::period_inventory::classify(v.1) == 0
            })
            .min_by_key(|v| v.0)
        else {
            *reason = format!("需要未锁定的{}碎片 {} ×1。", recipe.name, i + 1);
            return Ok(None);
        };
        costs.push(Cost {
            slot: entry.0,
            item: material,
        });
    }
    if costs.iter().map(|c| c.slot).collect::<BTreeSet<_>>().len() != 4 {
        return Ok(None);
    }
    let old = bag.clone();
    for cost in &costs {
        let Some(at) = bag
            .iter()
            .position(|r| r.0 == cost.slot && r.1 == cost.item && r.2 > 0)
        else {
            return Ok(None);
        };
        bag[at].2 -= 1;
        if bag[at].2 == 0 {
            bag.remove(at);
            if !crate::tutorial_flags::clear_position(&mut state, &before, cost.slot, false, now) {
                return Ok(None);
            }
        }
    }
    *reason = CAPACITY.into();
    let Some(destination) = (9..=40 + extra).find(|pos| bag.iter().all(|v| v.0 != *pos)) else {
        return Ok(None);
    };
    if !unlocked(&state, destination) || !plain_position(&state, destination) {
        return Ok(None);
    }
    let output = i64::from(recipe.output);
    // All nine source results are old Lv70 rarity-3 independent gear, never
    // mythology (which would roll), rental, remodeled or a special container.
    if !crate::purify::ordinary_target(output)? || crate::period_inventory::classify(output) != 0 {
        return Ok(None);
    }
    let Some(range) =
        crate::skill_switch_projection::SkillSwitchCatalog::pinned()?.known_equipment_range(output)
    else {
        return Ok(None);
    };
    if range.0 != 9 {
        return Ok(None);
    }
    let maximum = crate::repair_catalog::max_durability(recipe.output)?;
    bag.push((destination, output, 1));
    *reason = SAVE.into();
    let Some(mut next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |id| {
            (id == output).then_some(maximum)
        })?
    else {
        return Ok(None);
    };
    let checked = next.state()?;
    let expected = crate::tutorial_flags::inventory(&checked, now);
    let mut compare: Bag = bag.clone();
    compare.sort_by_key(|r| r.0);
    let mut actual = expected;
    actual.sort_by_key(|r| r.0);
    let mut expected_totals = totals(&old)?;
    for cost in &costs {
        let count = expected_totals.get_mut(&cost.item).ok_or_else(invalid)?;
        *count -= 1;
    }
    expected_totals.retain(|_, n| *n != 0);
    let added = expected_totals.entry(output).or_default();
    *added = added.checked_add(1).ok_or_else(invalid)?;
    if totals(&actual)? != expected_totals
        || actual != compare
        || checked.get("equipment") != before.get("equipment")
        || checked.get("gold") != before.get("gold")
        || checked.get("pet_inventory") != before.get("pet_inventory")
        || checked.get("skill_switch_cn") != before.get("skill_switch_cn")
    {
        return Ok(None);
    }
    if crate::craft::NativeCraftView::read(&checked)?
        .states
        .contains_key(&destination)
    {
        return Ok(None);
    }
    next.state_json = crate::pet_artifact_moves::source_state(&checked)?;
    Ok(Some(Plan {
        row: next,
        recipe,
        costs,
        destination,
    }))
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
pub(crate) struct Context {
    pub(crate) current: bool,
    pub(crate) town: bool,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) publish_quests: bool,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn reject(current: bool, reason: &str) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 25, vec![0, 1, 0])];
    if current {
        feedback(&mut packets, &format!("{reason}图纸和材料未扣除。"))?;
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
    let mut ack = vec![1, p.costs.len() as u8];
    for cost in &p.costs {
        ack.push(0);
        ack.extend(
            u16::try_from(cost.slot)
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        ack.extend(1u32.to_le_bytes());
    }
    ack.extend([0, 1, 0]);
    let maximum = crate::repair_catalog::max_durability(p.recipe.output)?;
    let body = crate::ordinary3_pickup::item_update(
        &p.row.state()?,
        p.destination,
        i64::from(p.recipe.output),
        1,
        maximum,
    )?;
    if body.len() != 156 {
        return Err(invalid());
    }
    ack.extend_from_slice(&body[3..]);
    let mut packets = vec![packet(1, 25, ack)];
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
        &format!("组装完成，{} ×1 已放入装备栏。", p.recipe.name),
    )?;
    Ok(packets)
}
pub(crate) fn handle(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: Context,
) -> Result<Outcome, StoreError> {
    let Some(slot) = parse(body) else {
        return reject(
            context.current && selected.is_some(),
            "请在原版组装窗口确认单张图纸。",
        );
    };
    execute(store, selected, slot, context)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    slot: i32,
    c: Context,
) -> Result<Outcome, StoreError> {
    let current = c.current && selected.is_some();
    let Some(selected) = selected.filter(|_| c.current && c.town) else {
        return reject(current, "请在原版组装窗口确认单张图纸。");
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return reject(current, INITIAL);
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
    let mut reason = INITIAL.to_string();
    let plan = match plan(&runtime, slot, c.now, &mut reason) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return reject(current, &reason),
        Err(e) => return Err(e),
    };
    let packets = match replies(&snapshot, &plan, &c) {
        Ok(v) => v,
        Err(StoreError::InvalidRecord) => return reject(current, SAVE),
        Err(e) => return Err(e),
    };
    let mut next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row)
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
mod tests {
    use super::*;
    use serde_json::json;
    fn row(inventory: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 100,
            job: 0,
            state_json: json!({
                "gold":12345,"inventory":inventory,"equipment":[],"pet_inventory":[]
            })
            .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    #[test]
    fn nine_fixed_recipes_each_require_four_items_and_produce_one_independent_old_gear() {
        let mut reason = String::new();
        for source in RECIPES {
            let r = row(json!([
                [9, source.output, 1],
                [65, source.drawing, 2],
                [121, source.ingredients[0], 1],
                [122, source.ingredients[1], 2],
                [123, source.ingredients[2], 1]
            ]));
            let p = plan(&r, 65, 1790000000, &mut reason).unwrap().unwrap();
            assert_eq!(p.destination, 10);
            assert_eq!(p.costs.len(), 4);
            let next = p.row.state().unwrap();
            let bag = crate::tutorial_flags::inventory(&next, 1790000000);
            assert!(
                bag.contains(&(9, i64::from(source.output), 1))
                    && bag.contains(&(10, i64::from(source.output), 1))
            );
            assert!(
                bag.contains(&(65, i64::from(source.drawing), 1))
                    && bag.contains(&(122, i64::from(source.ingredients[1]), 1))
            );
            assert!(bag.iter().all(|v| v.0 != 121 && v.0 != 123));
            assert_eq!(next["gold"], 12345);
            assert!(plan(&p.row, 65, 1790000000, &mut reason).unwrap().is_none());
        }
    }
    #[test]
    fn locked_source_missing_fragment_full_bag_and_unknown_form_never_consume() {
        let mut reason = String::new();
        let source = RECIPES[0];
        let r = row(json!([
            [65, source.drawing, 1],
            [121, source.ingredients[0], 1],
            [122, source.ingredients[1], 1]
        ]));
        assert!(plan(&r, 65, 1790000000, &mut reason).unwrap().is_none());
        assert!(reason.contains("碎片 3"));
        let mut inv = vec![
            [65, i64::from(source.drawing), 1],
            [121, i64::from(source.ingredients[0]), 1],
            [122, i64::from(source.ingredients[1]), 1],
            [123, i64::from(source.ingredients[2]), 1],
        ];
        for pos in 9..=40 {
            inv.push([pos, i64::from(source.output), 1]);
        }
        let full = row(json!(inv));
        assert!(plan(&full, 65, 1790000000, &mut reason).unwrap().is_none());
        assert_eq!(reason, CAPACITY);
        let mut changed = r.clone();
        let mut state = r.state().unwrap();
        state["inventory"] = json!([
            [65, source.drawing, 1],
            [121, source.ingredients[0], 1],
            [148, source.ingredients[0], 2],
            [122, source.ingredients[1], 1],
            [123, source.ingredients[2], 1]
        ]);
        state["sort_lock"] = json!({"121":true});
        changed.state_json = state.to_string();
        let result = plan(&changed, 65, 1790000000, &mut reason)
            .unwrap()
            .unwrap()
            .row
            .state()
            .unwrap();
        let bag = crate::tutorial_flags::inventory(&result, 1790000000);
        assert!(
            bag.contains(&(121, i64::from(source.ingredients[0]), 1))
                && bag.contains(&(148, i64::from(source.ingredients[0]), 1))
        );
        let mut malformed = changed.clone();
        let mut invalid_state = changed.state().unwrap();
        invalid_state["inventory"]
            .as_array_mut()
            .unwrap()
            .push(json!([149, 10319635, 1, "unknown"]));
        malformed.state_json = invalid_state.to_string();
        assert!(
            plan(&malformed, 65, 1790000000, &mut reason)
                .unwrap()
                .is_none()
        );
        let wrong = row(json!([[65, 10006118, 1]]));
        assert!(plan(&wrong, 65, 1790000000, &mut reason).unwrap().is_none());
        assert_eq!(
            r,
            row(json!([
                [65, source.drawing, 1],
                [121, source.ingredients[0], 1],
                [122, source.ingredients[1], 1]
            ]))
        );
    }
}
