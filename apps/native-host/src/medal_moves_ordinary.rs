//! Ordinary list-38 movement only. Preserve the original medal/pearl instances
//! and their exact quantity, socket string and enhancement during relocation.
use crate::{
    craft::{CraftState, NativeCraftView},
    entry_actor::ActorContext,
    medal_gem_ordinary::{ordinary_gem, ordinary_gems, ordinary_medal},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    pub(crate) from: u8,
    pub(crate) source: u16,
    pub(crate) first: u32,
    pub(crate) to: u8,
    pub(crate) target: u16,
    pub(crate) second: u32,
    pub(crate) count: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 28 || !matches!((body[0], body[11]), (38, 38) | (38, 3 | 17) | (3 | 17, 38)) {
        return None;
    }
    Some(Request {
        from: body[0],
        source: u16::from_le_bytes(body[1..3].try_into().ok()?),
        first: u32::from_le_bytes(body[3..7].try_into().ok()?),
        to: body[11],
        target: u16::from_le_bytes(body[12..14].try_into().ok()?),
        second: u32::from_le_bytes(body[14..18].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
    })
}
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
struct Instance {
    slot: u16,
    item: u32,
    count: i64,
    gems: String,
    upgrade: i32,
}
fn slot(entry: &Value) -> Option<u16> {
    u16::try_from(entry.get("Slot")?.as_u64()?).ok()
}
fn find(bag: &[Value], pos: u16) -> Option<usize> {
    bag.iter().position(|v| slot(v) == Some(pos))
}
fn actual(entry: &Value) -> Result<Instance, StoreError> {
    let item: Instance = serde_json::from_value(entry.clone()).map_err(|_| invalid())?;
    if serde_json::to_value(&item).map_err(|_| invalid())? != *entry {
        return Err(invalid());
    }
    Ok(item)
}
fn ordinary(i: &Instance) -> Result<bool, StoreError> {
    if i.slot < 56 {
        Ok(i.count == 1
            && (0..=20).contains(&i.upgrade)
            && ordinary_medal(i.item)?
            && ordinary_gems(&i.gems)?)
    } else if i.slot < 112 {
        Ok((1..=i64::from(i32::MAX)).contains(&i.count)
            && i.upgrade == 0
            && i.gems.is_empty()
            && ordinary_gem(i.item)?)
    } else {
        Ok(false)
    }
}
fn unlocked(state: &Value, pos: i32) -> bool {
    ![
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "adventure_item_expiry",
    ]
    .iter()
    .any(|k| {
        state.get(*k).filter(|v| !v.is_null()).is_some_and(|v| {
            v.as_object()
                .is_none_or(|m| m.keys().any(|k| k.parse::<i32>().ok() == Some(pos)))
        })
    })
}
fn code(x: u32) -> u32 {
    if x == u32::MAX { 0 } else { x }
}
fn copies(bag: &[Value], worn: Option<&Instance>) -> Result<Vec<String>, StoreError> {
    let mut rows = Vec::new();
    for v in bag {
        let mut item = v.clone();
        item.as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("Slot");
        rows.push(item.to_string());
    }
    if let Some(i) = worn {
        let mut value = serde_json::to_value(i).map_err(|_| invalid())?;
        value
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("Slot");
        rows.push(value.to_string());
    }
    rows.sort();
    Ok(rows)
}
fn valid_bag(bag: &[Value]) -> bool {
    let mut slots = BTreeSet::new();
    bag.iter().all(|v| {
        slot(v).is_some_and(|s| s < 112 && slots.insert(s))
            && v.get("Item")
                .and_then(Value::as_u64)
                .is_some_and(|n| n > 0 && n <= u64::from(u32::MAX))
            && v.get("Count")
                .and_then(Value::as_i64)
                .is_some_and(|n| (1..=i64::from(i32::MAX)).contains(&n))
    })
}
struct Plan {
    row: CharacterRecord,
    destination: u16,
    worn_changed: bool,
    medal: u32,
}
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    if r.count != 1 || code(r.first) == 0 || r.from == r.to && r.source == r.target {
        return Ok(None);
    }
    let mut state = row.state()?;
    let before = state.clone();
    let Some(mut bag) = before
        .get("medal_inventory")
        .and_then(Value::as_array)
        .cloned()
    else {
        return Ok(None);
    };
    if !valid_bag(&bag) {
        return Ok(None);
    }
    let old_bag = bag.clone();
    // Verify the raw worn row and its visible source projection agree. Do not
    // normalize other equipment or introduce a default medal when it is absent.
    let Some(mut equipment) = before.get("equipment").and_then(Value::as_array).cloned() else {
        return Ok(None);
    };
    let old_equip = equipment.clone();
    let mut last = None;
    for v in &equipment {
        let (Some(pos), Some(item)) = (
            v.get(0).and_then(Value::as_i64),
            v.get(1).and_then(Value::as_i64),
        ) else {
            return Ok(None);
        };
        if v.as_array().is_none_or(|a| a.len() != 2)
            || !(0..=25).contains(&pos) && pos != 32
            || !(1..=i64::from(u32::MAX)).contains(&item)
            || last.is_some_and(|previous| previous >= pos)
            || crate::craft::growth_expired(&before, 65536 + pos as i32, item, now)
        {
            return Ok(None);
        }
        last = Some(pos);
    }
    let rows = equipment
        .iter()
        .filter(|v| v.get(0).and_then(Value::as_i64) == Some(32))
        .collect::<Vec<_>>();
    if rows.len() > 1 {
        return Ok(None);
    }
    let old_worn = if let Some(v) = rows.first() {
        let Some(item) = v
            .get(1)
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
        else {
            return Ok(None);
        };
        if **v != json!([32, item]) || item == 0 {
            return Ok(None);
        }
        let view = NativeCraftView::read(&before)?;
        let Some(saved) = view.states.get(&65568) else {
            return Ok(None);
        };
        let expected = CraftState {
            item: i64::from(item),
            upgrade: saved.upgrade,
            gems: saved.gems.clone(),
            ..Default::default()
        };
        let raw = serde_json::to_value(&expected).map_err(|_| invalid())?;
        if *saved != expected
            || before.get("equipment_craft").and_then(|v| v.get("65568")) != Some(&raw)
            || crate::roster::equipment_for_client(&before, now)?
                .iter()
                .filter(|v| v.0 == 32)
                .copied()
                .collect::<Vec<_>>()
                != [(32, item)]
        {
            return Ok(None);
        }
        Some(Instance {
            slot: 32,
            item,
            count: 1,
            gems: saved.gems.clone(),
            upgrade: saved.upgrade,
        })
    } else {
        if before
            .get("equipment_craft")
            .and_then(|v| v.get("65568"))
            .is_some_and(|v| !v.is_null())
        {
            return Ok(None);
        }
        None
    };
    let mut worn = old_worn.clone();
    let worn_changed = r.from != 38 || r.to != 38;
    let dest = if !worn_changed {
        if r.source >= 112
            || r.target >= 112
            || (r.source < 56) != (r.target < 56)
            || !unlocked(&before, i32::from(r.source))
            || !unlocked(&before, i32::from(r.target))
        {
            return Ok(None);
        }
        let Some(a) = find(&bag, r.source) else {
            return Ok(None);
        };
        let incoming = actual(&bag[a])?;
        if incoming.item != r.first || !ordinary(&incoming)? {
            return Ok(None);
        }
        let other = find(&bag, r.target)
            .map(|at| actual(&bag[at]))
            .transpose()?;
        if let Some(other) = &other {
            if !ordinary(other)? {
                return Ok(None);
            }
        }
        if code(r.second) != other.as_ref().map_or(0, |v| v.item) {
            return Ok(None);
        }
        let mut incoming = bag.remove(a);
        if let Some(b) = find(&bag, r.target) {
            let mut displaced = bag.remove(b);
            displaced["Slot"] = json!(r.source);
            bag.push(displaced);
        }
        incoming["Slot"] = json!(r.target);
        bag.push(incoming);
        r.target
    } else {
        if row.level < 50
            || !unlocked(&before, 32)
            || !unlocked(&before, 65568)
            || ["durability", "unsealed", "change_ability"]
                .iter()
                .any(|name| {
                    before
                        .get(*name)
                        .filter(|v| !v.is_null())
                        .is_some_and(|v| v.as_object().is_none_or(|m| m.contains_key("65568")))
                })
        {
            return Ok(None);
        }
        if let Some(previous) = &old_worn {
            if !ordinary(previous)? {
                return Ok(None);
            }
        }
        if r.from == 38 {
            if r.source >= 56
                || !matches!(r.target, 32 | u16::MAX)
                || !unlocked(&before, i32::from(r.source))
            {
                return Ok(None);
            }
            let Some(at) = find(&bag, r.source) else {
                return Ok(None);
            };
            let mut incoming = actual(&bag[at])?;
            if incoming.item != r.first
                || !ordinary(&incoming)?
                || code(r.second) != old_worn.as_ref().map_or(0, |v| v.item)
            {
                return Ok(None);
            }
            bag.remove(at);
            if let Some(mut previous) = worn.take() {
                previous.slot = r.source;
                bag.push(serde_json::to_value(previous).map_err(|_| invalid())?);
            }
            incoming.slot = 32;
            worn = Some(incoming);
            32
        } else {
            if r.source != 32 || !matches!(r.from, 3 | 17) || r.to != 38 || code(r.second) != 0 {
                return Ok(None);
            }
            let Some(mut incoming) = worn.take() else {
                return Ok(None);
            };
            if incoming.item != r.first {
                return Ok(None);
            }
            let dst = if r.target == u16::MAX {
                (0..56)
                    .find(|&pos| find(&bag, pos).is_none())
                    .unwrap_or(u16::MAX)
            } else {
                r.target
            };
            if dst >= 56 || find(&bag, dst).is_some() || !unlocked(&before, i32::from(dst)) {
                return Ok(None);
            }
            incoming.slot = dst;
            bag.push(serde_json::to_value(incoming).map_err(|_| invalid())?);
            dst
        }
    };
    if !valid_bag(&bag) || copies(&old_bag, old_worn.as_ref())? != copies(&bag, worn.as_ref())? {
        return Ok(None);
    }
    state["medal_inventory"] = Value::Array(bag);
    if worn_changed {
        equipment.retain(|v| v.get(0).and_then(Value::as_i64) != Some(32));
        if let Some(item) = &worn {
            equipment.push(json!([32, item.item]));
        }
        state["equipment"] = Value::Array(equipment);
        if state.get("equipment_craft").is_none_or(Value::is_null) {
            state["equipment_craft"] = json!({});
        }
        let Some(map) = state
            .get_mut("equipment_craft")
            .and_then(Value::as_object_mut)
        else {
            return Ok(None);
        };
        if map
            .keys()
            .any(|k| k != "65568" && k.parse::<i32>().ok() == Some(65568))
        {
            return Ok(None);
        }
        if let Some(item) = &worn {
            let v = CraftState {
                item: i64::from(item.item),
                upgrade: item.upgrade,
                gems: item.gems.clone(),
                ..Default::default()
            };
            map.insert(
                "65568".into(),
                serde_json::to_value(v).map_err(|_| invalid())?,
            );
        } else {
            map.shift_remove("65568");
        }
    } else {
        if state["equipment"] != Value::Array(old_equip) {
            return Ok(None);
        }
        if state.get("equipment_craft").is_none_or(Value::is_null) {
            state["equipment_craft"] = json!({});
        }
        if !state["equipment_craft"].is_object() {
            return Ok(None);
        }
    }
    if state.get("inventory") != before.get("inventory")
        || state.get("gold") != before.get("gold")
        || state.get("change_ability") != before.get("change_ability")
    {
        return Ok(None);
    }
    let mut updated = row.clone();
    updated.state_json = state.to_string();
    Ok(Some(Plan {
        row: updated,
        destination: dest,
        worn_changed,
        medal: worn.as_ref().map_or(0, |v| v.item),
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
fn deny(r: Request) -> Outcome {
    let mut body = vec![0, 2, 0, r.from, r.to];
    body.extend(r.first.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 19, body)],
    }
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn replies(
    snapshot: &NativeAccountSnapshot,
    p: &Plan,
    r: Request,
    c: &Context<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let mut ack = vec![1, r.from];
    ack.extend(r.source.to_le_bytes());
    ack.extend(1u32.to_le_bytes());
    ack.push(r.to);
    ack.extend(p.destination.to_le_bytes());
    let mut packets = vec![
        packet(1, 19, ack),
        packet(0, 13, crate::medal_rune::medal_inventory(&p.row)?),
    ];
    if p.worn_changed {
        let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, c.now)?;
        let premium =
            crate::premium_state::PremiumView::read(&snapshot.globals, &p.row.account_id)?;
        let facts = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &profile.name,
            adventure_level: profile.level,
            has_room: true,
            black_diamond: false,
            skill_contract: premium.skill_contract(c.now),
            speech_standing: crate::social_state::standing(
                &snapshot.globals,
                &p.row.account_id,
                i32::from(p.row.id),
            )?,
            guild_id: c.guild.0,
            guild_group: c.guild.1,
        };
        packets.push(packet(
            0,
            2,
            crate::entry_actor::scene_actor(&p.row, &facts, c.now)?,
        ));
        packets.push(packet(
            0,
            2,
            crate::entry_actor::detailed_actor(&p.row, &facts, true, c.now)?,
        ));
        packets.push(packet(
            0,
            14,
            crate::worn_inventory::worn_update(&p.row.state()?, 32, 32, p.medal)?,
        ));
    }
    Ok(packets)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return Ok(deny(r));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return Ok(deny(r));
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
        return Ok(deny(r));
    }
    let plan = match plan(&runtime, r, c.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(deny(r)),
        Err(e) => return Err(e),
    };
    let packets = match replies(&snapshot, &plan, r, &c) {
        Ok(v) => v,
        Err(StoreError::InvalidRecord) => return Ok(deny(r)),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row)
        .and_then(|v| crate::selection_switch::commit_projection(&snapshot, physical, &v, c.now))?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => Ok(Outcome {
            prepared: Some(saved),
            packets,
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(deny(r))
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> CharacterRecord {
        let medal = 100380017;
        let worn = CraftState {
            item: medal,
            upgrade: 6,
            gems: "0100000000000000".into(),
            ..Default::default()
        };
        CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:100,job:0,state_json:json!({
          "equipment":[[32,medal]],"equipment_craft":{"65568":worn},"inventory":[[121,10319635,2]],"gold":12345,
          "medal_inventory":[
            {"Slot":0,"Item":medal,"Count":1,"Gems":"0B00000000000000","Upgrade":3},
            {"Slot":1,"Item":medal,"Count":1,"Gems":"","Upgrade":1},
            {"Slot":56,"Item":90000,"Count":3,"Gems":"","Upgrade":0},
            {"Slot":57,"Item":90000,"Count":5,"Gems":"","Upgrade":0}
          ]
        }).to_string(),favorite_slot:0,other:Default::default()}
    }
    fn request(from: u8, source: u16, first: u32, to: u8, target: u16, second: u32) -> Request {
        Request {
            from,
            source,
            first,
            to,
            target,
            second,
            count: 1,
        }
    }
    fn at(state: &Value, slot: u16) -> &Value {
        let bag = state["medal_inventory"].as_array().unwrap();
        &bag[find(bag, slot).unwrap()]
    }
    #[test]
    fn individual_same_template_copies_and_exact_pearl_stacks_never_merge() {
        let row = fixture();
        let t = 1790000000;
        let p = plan(&row, request(38, 0, 100380017, 38, 1, 100380017), t)
            .unwrap()
            .unwrap()
            .row;
        let s = p.state().unwrap();
        assert_eq!(at(&s, 1)["Gems"], "0B00000000000000");
        assert_eq!(at(&s, 0)["Upgrade"], 1);
        let q = plan(&p, request(38, 56, 90000, 38, 57, 90000), t)
            .unwrap()
            .unwrap()
            .row
            .state()
            .unwrap();
        assert_eq!(at(&q, 56)["Count"], 5);
        assert_eq!(at(&q, 57)["Count"], 3);
        let p = plan(&p, request(38, 1, 100380017, 3, 32, 100380017), t)
            .unwrap()
            .unwrap()
            .row;
        let s = p.state().unwrap();
        assert_eq!(s["equipment_craft"]["65568"]["Gems"], "0B00000000000000");
        assert_eq!(s["equipment_craft"]["65568"]["Upgrade"], 3);
        assert_eq!(at(&s, 1)["Gems"], "0100000000000000");
        assert_eq!(at(&s, 1)["Upgrade"], 6);
        let p = plan(&p, request(17, 32, 100380017, 38, u16::MAX, 0), t)
            .unwrap()
            .unwrap();
        assert_eq!(p.destination, 2);
        let s = p.row.state().unwrap();
        assert_eq!(at(&s, 2)["Gems"], "0B00000000000000");
        assert!(s["equipment"].as_array().unwrap().is_empty());
        assert_eq!(s["gold"], 12345);
    }
    #[test]
    fn stale_locked_cross_group_and_extra_worn_attributes_rejected_atomically() {
        let row = fixture();
        let t = 1790000000;
        for r in [
            request(38, 0, 100380018, 38, 1, 100380017),
            request(38, 0, 100380017, 38, 1, 0),
            request(38, 0, 100380017, 38, 56, 90000),
            request(38, 56, 90000, 3, 32, 100380017),
            request(3, 32, 100380017, 38, 0, 100380017),
            request(38, 0, 100380017, 38, 0, 100380017),
            Request {
                count: 2,
                ..request(38, 56, 90000, 38, 58, 0)
            },
        ] {
            assert!(plan(&row, r, t).unwrap().is_none());
        }
        for key in [
            "equipment_lock",
            "inventory_locks",
            "sort_lock",
            "adventure_item_expiry",
            "change_ability",
        ] {
            let mut modified = row.clone();
            let mut state = row.state().unwrap();
            state[key] = json!({"65568":true});
            modified.state_json = state.to_string();
            assert!(
                plan(&modified, request(3, 32, 100380017, 38, 2, 0), t)
                    .unwrap()
                    .is_none()
            );
        }
        assert_eq!(row, fixture());
    }
}
