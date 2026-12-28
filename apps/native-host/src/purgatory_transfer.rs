//! Ordinary bag-only transfer of an existing, source-valid permanent attribute.
//! No roll, selection, maximum-value operation, equipment conversion or grant.
use crate::{
    craft::NativeCraftView,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, PartialEq, Eq, Deserialize)]
struct Rule(String, String, u8);
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    rules: BTreeMap<u32, Rule>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog = serde_json::from_str(include_str!(
            "../resources/native-entry/purgatory-transfer-ordinary.json"
        ))
        .map_err(|_| invalid())?;
        if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || c.rules.len() != 109
            || c.rules.iter().any(|(id, r)| {
                *id == 0
                    || r.1.is_empty()
                    || !matches!((r.0.as_str(), r.2), ("Weapon", 48) | ("Armor", 24))
            })
        {
            return Err(invalid());
        }
        Ok(c)
    })
    .as_ref()
    .map_err(|e| *e)
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<Value, StoreError> {
    catalog()?;
    serde_json::from_str(include_str!(
        "../resources/native-entry/purgatory-transfer-ordinary.json"
    ))
    .map_err(|_| invalid())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
#[derive(Clone, Copy)]
struct Request {
    from: i32,
    to: i32,
}
fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 6 || body[0] != 0 || body[3] != 0 {
        return None;
    }
    let from = i32::from(u16::from_le_bytes(body[1..3].try_into().ok()?));
    let to = i32::from(u16::from_le_bytes(body[4..6].try_into().ok()?));
    (from != to).then_some(Request { from, to })
}
struct Target<'a> {
    item: u32,
    rule: &'a Rule,
    current: u32,
}
fn target<'a>(
    slot: i32,
    state: &Value,
    bag: &[(i32, i64, i64)],
    view: &NativeCraftView,
    map: &serde_json::Map<String, Value>,
    catalog: &'a Catalog,
) -> Option<Target<'a>> {
    let extra = crate::tutorial_flags::expansion(state);
    if !(9..=40 + extra).contains(&slot) || crate::tutorial_flags::locked(state, slot) {
        return None;
    }
    let mut items = bag.iter().filter(|v| v.0 == slot);
    let row = items.next()?;
    if row.2 != 1 || items.next().is_some() {
        return None;
    }
    let item = u32::try_from(row.1).ok()?;
    let rule = catalog.rules.get(&item)?;
    if view.states.get(&slot).is_some_and(|v| {
        v.item != i64::from(item)
            || v.growth_until != 0
            || v.privilege_lease != 0
            || v.fusion.is_some()
            || v.purified_soul
    }) {
        return None;
    }
    let key = slot.to_string();
    if map
        .keys()
        .any(|k| k != &key && k.trim().parse::<i32>().ok() == Some(slot))
    {
        return None;
    }
    let current = match (map.get(&key), view.abilities.get(&slot)) {
        (None, None) => 0,
        (Some(raw), Some(actual)) => {
            let a = raw.as_array()?;
            if a.len() != 2
                || a[0].as_u64() != Some(u64::from(item))
                || a[1].as_u64() != Some(u64::from(actual.packed))
                || actual.item != item
                || actual.packed == 0
                || actual.packed > u32::from(rule.2)
            {
                return None;
            }
            actual.packed
        }
        _ => return None,
    };
    Some(Target {
        item,
        rule,
        current,
    })
}
struct Plan {
    row: CharacterRecord,
    from_item: u32,
    to_item: u32,
    gold: u32,
}
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    let mut state = row.state()?;
    let prior = state.clone();
    let balance = crate::ordinary3_pickup::wallet(&state, "gold");
    if balance < 100_000 {
        return Ok(None);
    }
    let bag = crate::tutorial_flags::inventory(&state, now);
    let Some(map) = state.get("change_ability").and_then(Value::as_object) else {
        return Ok(None);
    };
    let view = NativeCraftView::read(&state)?;
    let c = catalog()?;
    let (Some(from), Some(to)) = (
        target(r.from, &state, &bag, &view, map, c),
        target(r.to, &state, &bag, &view, map, c),
    ) else {
        return Ok(None);
    };
    if from.current == 0 || from.rule != to.rule {
        return Ok(None);
    }
    let from_item = from.item;
    let to_item = to.item;
    let transferred = from.current;
    let gold = (balance - 100_000) as u32;
    state["gold"] = json!(gold);
    let Some(map) = state
        .get_mut("change_ability")
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    let source_key = r.from.to_string();
    let target_key = r.to.to_string();
    if map.shift_remove(&source_key).is_none() {
        return Ok(None);
    }
    map.insert(target_key.clone(), json!([to_item, transferred]));
    let next_view = NativeCraftView::read(&state)?;
    if next_view.abilities.contains_key(&r.from)
        || next_view
            .abilities
            .get(&r.to)
            .is_none_or(|a| a.item != to_item || a.packed != transferred)
        || state.get("equipment_craft") != prior.get("equipment_craft")
        || state.get("equipment") != prior.get("equipment")
        || state.get("inventory") != prior.get("inventory")
        || crate::ordinary3_pickup::wallet(&state, "gold") != gold as i32
    {
        return Ok(None);
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(Plan {
        row: next,
        from_item,
        to_item,
        gold,
    }))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        packets: vec![packet(1, 1924, vec![1, 19, 0, 0, 0])],
    };
    let Some(r) = parse(body) else {
        return Ok(reject());
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return Ok(reject());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return Ok(reject());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(reject());
    }
    let plan = match plan(&row, r, c.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row)
        .and_then(|v| crate::selection_switch::commit_projection(&snapshot, physical, &v, c.now))?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    let before = row.state()?;
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, c.now)?;
    let after = runtime.state()?;
    let old_view = NativeCraftView::read(&before)?;
    let new_view = NativeCraftView::read(&after)?;
    let mut packets = vec![packet(1, 1924, vec![1, 0, 0, 0, 0])];
    let mut bag = crate::tutorial_flags::inventory(&after, c.now);
    bag.sort_by_key(|v| v.0);
    // The original craft-delta pass is independent of change_ability.
    for &(slot, item, count) in &bag {
        if !new_view.changed_from(&old_view, slot) {
            continue;
        }
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&after, slot, item, count, maximum)?,
        ));
    }
    packets.push(packet(
        0,
        14,
        dof100_wire::GoldWallet14::new(plan.gold)
            .map_err(|_| invalid())?
            .encode()
            .to_vec(),
    ));
    for (slot, item) in [(r.from, plan.from_item), (r.to, plan.to_item)] {
        let maximum = crate::repair_catalog::max_durability(item)?;
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&after, slot, i64::from(item), 1, maximum)?,
        ));
    }
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_value_only_and_complex_modes_stay_closed() {
        assert_eq!(catalog().unwrap().rules.len(), 109);
        assert!(catalog().unwrap().rules.get(&100323033).is_none());
        assert!(parse(&[3, 9, 0, 0, 10, 0]).is_none());
        let mut row=CharacterRecord{id:1,account_id:String::new(),slot:0,name:"fixture".into(),level:100,job:0,
            state_json:json!({"gold":200000,"inventory":[[9,101000860,1],[10,101000861,1]],"change_ability":{"9":[101000860,49]}}).to_string(),favorite_slot:0,other:Default::default()};
        let req = Request { from: 9, to: 10 };
        let before = row.clone();
        assert!(plan(&row, req, 1790000000).unwrap().is_none());
        assert_eq!(row, before);
        row.state_json=json!({"gold":200000,"inventory":[[9,101000860,1],[10,101000861,1]],"change_ability":{"9":[101000860,13]," 9":[101000860,13]}}).to_string();
        assert!(plan(&row, req, 1790000000).unwrap().is_none());
        row.state_json=json!({"gold":200000,"inventory":[[9,101000860,1],[10,101000861,1]],"change_ability":{"9":[101000860,13]}}).to_string();
        let planned = plan(&row, req, 1790000000).unwrap().unwrap();
        let state = planned.row.state().unwrap();
        assert!(state["change_ability"].get("9").is_none());
        assert_eq!(state["change_ability"]["10"], json!([101000861, 13]));
        assert_eq!(state["gold"], 100000);
    }
}
