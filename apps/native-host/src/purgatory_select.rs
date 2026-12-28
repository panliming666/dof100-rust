//! Ordinary bag-only same-tier change of an existing direct permanent attribute.
//! No random roll, maximum-value voucher, item conversion, or extra grant.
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
    target: i32,
    material: i32,
    option: u8,
}
fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 6 || body[0] != 0 {
        return None;
    }
    Some(Request {
        target: i32::from(u16::from_le_bytes(body[1..3].try_into().ok()?)),
        material: i32::from(u16::from_le_bytes(body[3..5].try_into().ok()?)),
        option: body[5],
    })
}
fn same_tier(old: u32, option: u8, maximum: u8) -> bool {
    old > 0
        && old <= u32::from(maximum)
        && option > 0
        && option <= maximum
        && old != u32::from(option)
        && old % 4 == u32::from(option) % 4
}
struct Plan {
    row: CharacterRecord,
    item: u32,
    gold: u32,
}
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    let mut state = row.state()?;
    let prior = state.clone();
    let balance = crate::ordinary3_pickup::wallet(&state, "gold");
    if balance < 100_000 {
        return Ok(None);
    }
    let extra = crate::tutorial_flags::expansion(&state);
    if !(9..=40 + extra).contains(&r.target)
        || !(121..=152 + extra).contains(&r.material)
        || crate::tutorial_flags::locked(&state, r.target)
        || crate::tutorial_flags::locked(&state, r.material)
    {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag
        .iter()
        .map(|v| v.0)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        != bag.len()
    {
        return Ok(None);
    }
    let Some(target) = bag.iter().find(|v| v.0 == r.target && v.2 == 1) else {
        return Ok(None);
    };
    let Ok(item) = u32::try_from(target.1) else {
        return Ok(None);
    };
    let Some(rule) = catalog()?.rules.get(&item) else {
        return Ok(None);
    };
    let view = NativeCraftView::read(&state)?;
    if view.states.get(&r.target).is_some_and(|c| {
        c.item != i64::from(item)
            || c.growth_until != 0
            || c.privilege_lease != 0
            || c.fusion.is_some()
            || c.purified_soul
    }) {
        return Ok(None);
    }
    let key = r.target.to_string();
    let Some(map) = state.get("change_ability").and_then(Value::as_object) else {
        return Ok(None);
    };
    if map
        .keys()
        .any(|k| k != &key && k.trim().parse::<i32>().ok() == Some(r.target))
    {
        return Ok(None);
    }
    let (Some(raw), Some(actual)) = (
        map.get(&key).and_then(Value::as_array),
        view.abilities.get(&r.target),
    ) else {
        return Ok(None);
    };
    if raw.len() != 2
        || actual.item != item
        || raw[0].as_u64() != Some(u64::from(item))
        || raw[1].as_u64() != Some(u64::from(actual.packed))
        || !same_tier(actual.packed, r.option, rule.2)
    {
        return Ok(None);
    }
    let Some(at) = bag.iter().position(|v| {
        v.0 == r.material && v.1 == 10319635 && (2..=i64::from(i32::MAX)).contains(&v.2)
    }) else {
        return Ok(None);
    };
    if bag[at].2 == 2 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &prior, r.material, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 -= 2
    }
    let Some(mut next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let mut after = next.state()?;
    let gold = (balance - 100_000) as u32;
    after["gold"] = json!(gold);
    let Some(map) = after
        .get_mut("change_ability")
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    if !map.contains_key(&key) {
        return Ok(None);
    }
    map.insert(key, json!([item, r.option]));
    let new_view = NativeCraftView::read(&after)?;
    let mut actual_bag = crate::tutorial_flags::inventory(&after, now);
    let mut expected_bag = bag;
    actual_bag.sort_by_key(|v| v.0);
    expected_bag.sort_by_key(|v| v.0);
    if new_view
        .abilities
        .get(&r.target)
        .is_none_or(|v| v.item != item || v.packed != u32::from(r.option))
        || actual_bag != expected_bag
        || after.get("equipment") != prior.get("equipment")
        || new_view.states.get(&r.target) != view.states.get(&r.target)
        || crate::ordinary3_pickup::wallet(&after, "gold") != gold as i32
    {
        return Ok(None);
    }
    next.state_json = after.to_string();
    Ok(Some(Plan {
        row: next,
        item,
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
        packets: vec![packet(1, 1923, vec![1, 19, 0, 0, 0])],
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
    let mut packets = vec![packet(1, 1923, vec![1, 0, 0, 0, 0])];
    let old = crate::tutorial_flags::inventory(&before, c.now);
    let new = crate::tutorial_flags::inventory(&after, c.now);
    for slot in old
        .iter()
        .chain(&new)
        .map(|v| v.0)
        .collect::<std::collections::BTreeSet<_>>()
    {
        let a = old.iter().find(|v| v.0 == slot);
        let b = new.iter().find(|v| v.0 == slot);
        if a == b && !new_view.changed_from(&old_view, slot) {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |v| (v.1, v.2));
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
    let maximum = crate::repair_catalog::max_durability(plan.item)?;
    packets.push(packet(
        0,
        14,
        crate::ordinary3_pickup::item_update(&after, r.target, i64::from(plan.item), 1, maximum)?,
    ));
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tier_upgrade_voucher_and_split_material_stay_closed() {
        assert_eq!(catalog().unwrap().rules.len(), 109);
        for residue in 1..=4 {
            assert!(same_tier(residue, u8::try_from(residue + 4).unwrap(), 48));
        }
        assert!(!same_tier(13, 14, 48));
        assert!(!same_tier(13, 255, 48));
        assert!(!same_tier(24, 28, 24));
        assert!(!same_tier(13, 13, 48));
        assert!(parse(&[3, 9, 0, 121, 0, 17]).is_none());
        let row=CharacterRecord{id:1,account_id:String::new(),slot:0,name:"fixture".into(),level:100,job:0,
            state_json:json!({"gold":200000,"inventory":[[9,101000860,1],[121,10319635,1],[122,10319635,1]],"change_ability":{"9":[101000860,13]}}).to_string(),
            favorite_slot:0,other:Default::default()};
        let before = row.clone();
        let req = Request {
            target: 9,
            material: 121,
            option: 17,
        };
        assert!(plan(&row, req, 1790000000).unwrap().is_none());
        assert_eq!(row, before);
    }
}
