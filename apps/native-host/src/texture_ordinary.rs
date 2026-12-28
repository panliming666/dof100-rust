//! Ordinary C1538 old armor texture conversion. One existing owned piece,
//! the exact fixed material and soul costs, no ticket or high-tier path.
use crate::{
    craft::NativeCraftView,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const SOUL: i64 = 10099775;
const GOLD: i64 = 500_000;
const AMOUNT: i64 = 80;
const COSTS: [i64; 5] = [3137, 3141, 3146, 3160, 3150];
const NAMES: [&str; 5] = ["布甲", "皮甲", "轻甲", "重甲", "板甲"];
const MATERIALS: [&str; 5] = ["高级布片", "上等皮革", "上等碎骨", "特级砥石", "钢铁片"];
const INITIAL: &str = "请确认防具未锁定，且支持转换为所选材质。";
const GOLD_FAIL: &str = "普通材质转换需要50万金币。";
const SOUL_FAIL: &str = "普通材质转换需要1个传说灵魂。";
const MATERIAL_FAIL: &str = "请备好所选材质对应的80个未锁定材料。";
const SAVE: &str = "防具或登记记录已变化，请重新打开材质转换窗口。";
const LOCATION: &str = "请在普通城镇检查活动开关和转换器。";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SourceCatalog {
    source_commit: String,
    costs: [i64; 5],
    rows: Vec<(i64, u8, u8, [i64; 5])>,
}
type Catalog = BTreeMap<i64, (u8, u8, [i64; 5])>;
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let raw: SourceCatalog = serde_json::from_str(include_str!(
            "../resources/native-entry/texture-ordinary.json"
        ))
        .map_err(|_| invalid())?;
        if raw.source_commit != SOURCE
            || raw.costs != COSTS
            || raw.rows.len() != 700
            || raw.rows.iter().filter(|v| v.1 == 85).count() != 300
            || raw.rows.iter().filter(|v| v.1 == 95).count() != 400
        {
            return Err(invalid());
        }
        let wear = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
        let mut data = Catalog::new();
        for (item, level, part, outputs) in raw.rows {
            if !(12..=16).contains(&part)
                || !matches!(level, 85 | 95)
                || !outputs.contains(&item)
                || outputs.iter().collect::<BTreeSet<_>>().len() != 5
                || outputs.iter().any(|id| {
                    wear.known_equipment_rule(*id).is_none_or(|r| {
                        r[0] != i32::from(part)
                            || r[1] != i32::from(level)
                            || r[2] != 9
                            || r[3] != 64
                    })
                })
                || data.insert(item, (level, part, outputs)).is_some()
            {
                return Err(invalid());
            }
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
#[cfg(test)]
pub(crate) fn metadata() -> Value {
    serde_json::from_str(include_str!(
        "../resources/native-entry/texture-ordinary.json"
    ))
    .expect("pinned metadata")
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub(crate) slot: i32,
    pub(crate) texture: u8,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 7 {
        return None;
    }
    // Original ordinary selectors use either zero or -1; no tool is admitted.
    let ticket = u32::from_le_bytes(body[3..].try_into().ok()?);
    matches!(ticket, 0 | u32::MAX).then_some(Request {
        slot: i32::from(u16::from_le_bytes([body[0], body[1]])),
        texture: body[2],
    })
}
type Bag = Vec<(i32, i64, i64)>;
fn protected(state: &Value, slot: i32, names: &[&str]) -> bool {
    names.iter().any(|name| {
        state.get(*name).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_object()
                .is_none_or(|m| m.keys().any(|k| k.parse::<i32>().ok() == Some(slot)))
        })
    })
}
fn locked(state: &Value, slot: i32) -> bool {
    protected(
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
fn plain(state: &Value, slot: i32) -> bool {
    !locked(state, slot)
        && !protected(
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
fn totals(bag: &Bag) -> Result<BTreeMap<i64, i64>, StoreError> {
    let mut map = BTreeMap::<i64, i64>::new();
    for &(_, item, count) in bag {
        let old = map.entry(item).or_default();
        *old = old.checked_add(count).ok_or_else(invalid)?;
    }
    Ok(map)
}
fn change_registered_item(
    state: &mut Value,
    slot: i32,
    old: i64,
    new: i64,
) -> Result<bool, StoreError> {
    let Some(data) = state.get_mut("skill_switch_cn") else {
        return Ok(true);
    };
    let Some(data) = data.as_object_mut() else {
        return Ok(false);
    };
    if data
        .keys()
        .any(|k| !matches!(k.as_str(), "Skill" | "Parts"))
        || data
            .get("Skill")
            .and_then(Value::as_u64)
            .is_none_or(|v| v > u64::from(u16::MAX))
    {
        return Ok(false);
    }
    let Some(parts) = data.get_mut("Parts").and_then(Value::as_array_mut) else {
        return Ok(false);
    };
    let mut targets = BTreeSet::new();
    if parts.len() > 25 {
        return Ok(false);
    }
    for part in parts {
        let Some(raw) = part.as_object_mut() else {
            return Ok(false);
        };
        let typed = match serde_json::from_value::<crate::skill_switch_projection::SwitchPart>(
            Value::Object(raw.clone()),
        ) {
            Ok(v) => v,
            Err(_) => return Ok(false),
        };
        if raw.len() != 7
            || raw.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "Target" | "List" | "Slot" | "Item" | "Mark" | "Period" | "Ability"
                )
            })
            || typed.item <= 0
            || typed.item >= i64::from(u32::MAX)
            || !targets.insert(typed.target)
        {
            return Ok(false);
        }
        if typed.list == 0 && i32::from(typed.slot) == slot {
            if typed.item != old || typed.mark != 0 || typed.period != 0 || typed.ability != 0 {
                return Ok(false);
            }
            raw.insert("Item".into(), json!(new));
        }
    }
    Ok(true)
}
struct Plan {
    row: CharacterRecord,
    request: Request,
    old: i64,
    new: i64,
}
fn plan(
    row: &CharacterRecord,
    r: Request,
    now: i64,
    reason: &mut String,
) -> Result<Option<Plan>, StoreError> {
    *reason = INITIAL.into();
    if row.level < 1 || r.texture > 4 {
        return Ok(None);
    }
    let mut state = row.state()?;
    let before = state.clone();
    let last = 40 + crate::tutorial_flags::expansion(&state);
    if !(9..=last).contains(&r.slot) || locked(&state, r.slot) {
        return Ok(None);
    }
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
    }) {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(None);
    }
    let old_bag = bag.clone();
    let Some(target) = bag.iter().find(|v| v.0 == r.slot && v.2 == 1).copied() else {
        return Ok(None);
    };
    let Some((_, _, outputs)) = catalog()?.get(&target.1) else {
        return Ok(None);
    };
    let output = outputs[usize::from(r.texture)];
    if output == target.1
        || [target.1, output].iter().any(|&id| {
            crate::period_inventory::classify(id) != 0
                || crate::period_inventory::voucher_days(id) != 0
        })
    {
        return Ok(None);
    }
    let key = r.slot.to_string();
    let view = NativeCraftView::read(&state)?;
    if let Some(c) = view.states.get(&r.slot) {
        if c.item != target.1
            || c.growth_until != 0
            || c.privilege_lease != 0
            || c.fusion.is_some()
            || (!c.myth.is_empty() && c.myth != "0000000000")
        {
            return Ok(None);
        }
        if state
            .get("equipment_craft")
            .and_then(|v| v.get(&key))
            .and_then(|raw| raw.get("Item"))
            .and_then(Value::as_i64)
            != Some(target.1)
        {
            return Ok(None);
        }
    } else if protected(&state, r.slot, &["equipment_craft"]) {
        return Ok(None);
    }
    // Old ordinary gear has no proved high-tier Purgatory record. Leave such
    // imports untouched instead of reinterpreting their template references.
    if protected(&state, r.slot, &["change_ability"]) {
        return Ok(None);
    }
    *reason = GOLD_FAIL.into();
    let Some(gold) = state
        .get("gold")
        .and_then(Value::as_i64)
        .filter(|v| (GOLD..=i64::from(i32::MAX)).contains(v))
    else {
        return Ok(None);
    };
    let material = COSTS[usize::from(r.texture)];
    *reason = MATERIAL_FAIL.into();
    let last_material = 152 + crate::tutorial_flags::expansion(&state);
    let mut sources = bag
        .iter()
        .filter(|v| {
            v.1 == material
                && (121..=last_material).contains(&v.0)
                && v.2 > 0
                && v.2 <= i64::from(i32::MAX)
                && plain(&state, v.0)
        })
        .copied()
        .collect::<Vec<_>>();
    sources.sort_unstable_by_key(|v| v.0);
    let mut left = AMOUNT;
    for (slot, _, amount) in sources {
        let at = bag.iter().position(|v| v.0 == slot).ok_or_else(invalid)?;
        let spend = left.min(amount);
        bag[at].2 -= spend;
        if bag[at].2 == 0 {
            bag.remove(at);
            if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, now) {
                return Ok(None);
            }
        }
        left -= spend;
        if left == 0 {
            break;
        }
    }
    if left != 0 {
        return Ok(None);
    }
    *reason = SOUL_FAIL.into();
    let soul_slot = i32::from(SharedMaterialKind::LegendarySoul.slot());
    if !plain(&state, soul_slot) {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == soul_slot && v.1 == SOUL && (1..=i64::from(i32::MAX)).contains(&v.2))
    else {
        return Ok(None);
    };
    bag[at].2 -= 1;
    if bag[at].2 == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, soul_slot, false, now) {
            return Ok(None);
        }
    }
    *reason = SAVE.into();
    // WriteReceivedUntimed only removes paid costs while the old armor still
    // occupies the position. Replace the exact item subsequently, not a
    // newly obtained gear row: never initialize or clear its attributes.
    let Some(mut next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let mut state = next.state()?;
    let Some(raw) = state["inventory"].as_array_mut().and_then(|rows| {
        rows.iter_mut()
            .find(|v| v.get(0).and_then(Value::as_i64) == Some(i64::from(r.slot)))
    }) else {
        return Ok(None);
    };
    if raw.get(1).and_then(Value::as_i64) != Some(target.1)
        || raw.get(2).and_then(Value::as_i64) != Some(1)
    {
        return Ok(None);
    }
    raw[1] = json!(output);
    if view.states.contains_key(&r.slot) {
        state["equipment_craft"][&key]["Item"] = json!(output);
    }
    if !change_registered_item(&mut state, r.slot, target.1, output)? {
        return Ok(None);
    }
    state["gold"] = json!(gold - GOLD);
    if crate::skill_switch_projection::prune_missing_on_commit(row, &state, now)?
        .get("skill_switch_cn")
        != state.get("skill_switch_cn")
    {
        return Ok(None);
    }
    let actual = crate::tutorial_flags::inventory(&state, now);
    let mut expected = totals(&old_bag)?;
    for (item, count) in [(target.1, 1), (SOUL, 1), (material, AMOUNT)] {
        let Some(n) = expected.get_mut(&item) else {
            return Ok(None);
        };
        *n -= count;
    }
    expected.retain(|_, n| *n != 0);
    let n = expected.entry(output).or_default();
    *n = n.checked_add(1).ok_or_else(invalid)?;
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == r.slot && v.1 == target.1 && v.2 == 1)
    else {
        return Ok(None);
    };
    bag[at].1 = output;
    bag.sort_unstable();
    let mut ordered = actual.clone();
    ordered.sort_unstable();
    if totals(&actual)? != expected
        || ordered != bag
        || [
            "equipment",
            "pet_inventory",
            "durability",
            "unsealed",
            "change_ability",
            "equipment_lock",
            "inventory_locks",
            "sort_lock",
            "completed_quests",
            "accepted_quests",
        ]
        .into_iter()
        .any(|k| before.get(k) != state.get(k))
    {
        return Ok(None);
    }
    if let Some(old) = view.states.get(&r.slot) {
        let mut expected = old.clone();
        expected.item = output;
        if NativeCraftView::read(&state)?.states.get(&r.slot) != Some(&expected) {
            return Ok(None);
        }
    }
    next.state_json = crate::pet_artifact_moves::source_state(&state)?;
    Ok(Some(Plan {
        row: next,
        request: r,
        old: target.1,
        new: output,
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
    pub(crate) ordinary_town: bool,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn reject(current: bool, reason: &str) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 1538, vec![0, 19, 0])];
    if current {
        feedback(&mut packets, &format!("{reason} 未扣除费用。"))?;
    }
    Ok(Outcome {
        prepared: None,
        packets,
    })
}
fn replies(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    plan: &Plan,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let old = before.state()?;
    let after = plan.row.state()?;
    let a = crate::tutorial_flags::inventory(&old, now);
    let b = crate::tutorial_flags::inventory(&after, now);
    if !a.contains(&(plan.request.slot, plan.old, 1))
        || !b.contains(&(plan.request.slot, plan.new, 1))
    {
        return Err(invalid());
    }
    let mut packets = vec![packet(1, 1538, vec![1])];
    for slot in a.iter().chain(&b).map(|v| v.0).collect::<BTreeSet<_>>() {
        let prior = a.iter().find(|v| v.0 == slot);
        let next = b.iter().find(|v| v.0 == slot);
        if prior == next {
            continue;
        }
        let (item, count) = next.map_or((i64::from(u32::MAX), 0), |v| (v.1, v.2));
        let max =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&after, slot, item, count, max)?,
        ));
    }
    let gold = after["gold"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(invalid)?;
    packets.push(packet(
        0,
        14,
        dof100_wire::GoldWallet14::new(gold)
            .map_err(|_| invalid())?
            .encode()
            .to_vec(),
    ));
    if old.get("skill_switch_cn").is_some() {
        let premium =
            crate::premium_state::PremiumView::read(&snapshot.globals, &before.account_id)?;
        let active =
            crate::skill_switch_projection::active_switch(&plan.row, now, premium.active(22, now))?;
        packets.push(packet(
            0,
            1361,
            crate::skill_switch_projection::inventory_body(&active)?,
        ));
    }
    let texture = usize::from(plan.request.texture);
    feedback(
        &mut packets,
        &format!(
            "已转换为{}，装备仍在原格。消耗50万金币、传说灵魂 ×1、{} ×80。",
            NAMES[texture], MATERIALS[texture]
        ),
    )?;
    Ok(packets)
}
pub(crate) fn handle(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: Context,
) -> Result<Outcome, StoreError> {
    let Some(r) = parse(body) else {
        return reject(context.current && selected.is_some(), LOCATION);
    };
    execute(store, selected, r, context)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context,
) -> Result<Outcome, StoreError> {
    let current = c.current && selected.is_some();
    let Some(selected) = selected.filter(|_| c.current && c.ordinary_town) else {
        return reject(current, LOCATION);
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return reject(current, SAVE);
    };
    if crate::legacy_fixed::blocked(&snapshot.globals, &selected.account_id) {
        return reject(current, SOUL_FAIL);
    }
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
    let p = match plan(&runtime, r, c.now, &mut reason) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return reject(current, &reason),
        Err(e) => return Err(e),
    };
    let mut expected = crate::expert_production::fixed_counts(&runtime.state()?)?;
    let index = SharedMaterialKind::LegendarySoul as usize;
    if expected[index] < 1 {
        return reject(current, SOUL_FAIL);
    }
    expected[index] -= 1;
    let counts = crate::expert_production::fixed_counts(&p.row.state()?)?;
    if counts != expected {
        return reject(current, SAVE);
    }
    let Some(globals) =
        crate::expert_production::updated_globals(&snapshot, &selected.account_id, counts)?
    else {
        return reject(current, SAVE);
    };
    let mut next =
        crate::quest_shared_cube::physical_after(physical, &p.row, &snapshot, &globals, c.now)?;
    next.state_json = crate::pet_artifact_moves::source_state(&next.state()?)?;
    let packets = match replies(&snapshot, &runtime, &p, c.now) {
        Ok(v) => v,
        Err(StoreError::InvalidRecord) => return reject(current, SAVE),
        Err(e) => return Err(e),
    };
    match store.save_native_texture_stage(&snapshot, &next, counts) {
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
    fn role(item: i64, texture: usize) -> CharacterRecord {
        CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:100,job:0,state_json:json!({"gold":GOLD,"inventory":[[9,item,1],[121,COSTS[texture],30],[122,COSTS[texture],50],[373,SOUL,1]],"equipment":[],"pet_inventory":[],"durability":{"9":12},"equipment_craft":{"9":{"Item":item,"Upgrade":3}}}).to_string(),favorite_slot:0,other:Default::default()}
    }
    #[test]
    fn all_pinned_old_templates_preserve_level_part_and_real_costs() {
        for (&item, (_, _, outputs)) in catalog().unwrap() {
            for (texture, &output) in outputs.iter().enumerate() {
                if output == item {
                    continue;
                }
                let r = role(item, texture);
                let p = plan(
                    &r,
                    Request {
                        slot: 9,
                        texture: texture as u8,
                    },
                    1790000000,
                    &mut String::new(),
                )
                .unwrap()
                .unwrap();
                assert_eq!((p.old, p.new), (item, output));
                let state = p.row.state().unwrap();
                assert_eq!(state["inventory"], json!([[9, output, 1]]));
                assert_eq!(state["gold"], 0);
                assert_eq!(
                    state["equipment_craft"]["9"],
                    json!({"Item":output,"Upgrade":3})
                );
                assert_eq!(state["durability"]["9"], 12);
            }
        }
    }
    #[test]
    fn ordinary_cost_lock_same_texture_and_invalid_record_reject() {
        let (&item, (_, _, outputs)) = catalog().unwrap().iter().next().unwrap();
        let texture = outputs.iter().position(|v| *v != item).unwrap();
        let r = role(item, texture);
        let req = Request {
            slot: 9,
            texture: texture as u8,
        };
        let mut reason = String::new();
        let mut changed = r.clone();
        let mut state = r.state().unwrap();
        state["sort_lock"] = json!({"121":true});
        changed.state_json = state.to_string();
        assert!(
            plan(&changed, req, 1790000000, &mut reason)
                .unwrap()
                .is_none()
        );
        assert_eq!(reason, MATERIAL_FAIL);
        state.as_object_mut().unwrap().remove("sort_lock");
        state["inventory"] = json!([[9, item, 1], [121, COSTS[texture], 80]]);
        changed.state_json = state.to_string();
        assert!(
            plan(&changed, req, 1790000000, &mut reason)
                .unwrap()
                .is_none()
        );
        assert_eq!(reason, SOUL_FAIL);
        let same = outputs.iter().position(|v| *v == item).unwrap();
        assert!(
            plan(
                &r,
                Request {
                    slot: 9,
                    texture: same as u8
                },
                1790000000,
                &mut reason
            )
            .unwrap()
            .is_none()
        );
        assert!(
            plan(
                &r,
                Request {
                    slot: 9,
                    texture: 5
                },
                1790000000,
                &mut reason
            )
            .unwrap()
            .is_none()
        );
    }
}
