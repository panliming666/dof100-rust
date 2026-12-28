//! Ordinary permanent badge insertion into already opened empty gear sockets.
//! No socket opening, replacement, rental, activity, conversion or item grant.
use crate::{
    craft::NativeCraftView,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_wire::{Emblem907Entry, Emblem907Remaining, EmblemReply, EmblemRequest};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    sockets: BTreeMap<u8, Vec<String>>,
    emblems: BTreeMap<u32, Vec<String>>,
    gear_count: u32,
    range_count: usize,
    raw_size: usize,
    gear_ranges: String,
}
type Ranges = Vec<(u32, u32, u8)>;
type Data = (Catalog, Ranges);
fn catalog() -> Result<&'static Data, StoreError> {
    static DATA: OnceLock<Result<Data, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog = serde_json::from_str(include_str!(
            "../resources/native-entry/emblem-ordinary.json"
        ))
        .map_err(|_| invalid())?;
        if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || c.sockets.len() != 10
            || c.emblems.len() != 558
            || c.gear_count != 42164
            || c.range_count != 2515
            || c.raw_size != 22635
        {
            return Err(invalid());
        }
        let code = STANDARD.decode(&c.gear_ranges).map_err(|_| invalid())?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(code.as_slice())
            .take(22636)
            .read_to_end(&mut raw)
            .map_err(|_| invalid())?;
        if raw.len() != c.raw_size {
            return Err(invalid());
        }
        let mut ranges: Ranges = Vec::new();
        let mut count = 0u32;
        for v in raw.chunks_exact(9) {
            let first = u32::from_le_bytes(v[..4].try_into().map_err(|_| invalid())?);
            let last = u32::from_le_bytes(v[4..8].try_into().map_err(|_| invalid())?);
            let part = v[8];
            if first == 0
                || last < first
                || ranges.last().is_some_and(|r| r.1 >= first)
                || !c.sockets.contains_key(&part)
            {
                return Err(invalid());
            }
            count = count.checked_add(last - first + 1).ok_or_else(invalid)?;
            ranges.push((first, last, part));
        }
        if count != c.gear_count || ranges.len() != c.range_count {
            return Err(invalid());
        }
        Ok((c, ranges))
    })
    .as_ref()
    .map_err(|e| *e)
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<Value, StoreError> {
    catalog()?;
    serde_json::from_str(include_str!(
        "../resources/native-entry/emblem-ordinary.json"
    ))
    .map_err(|_| invalid())
}
fn sockets(item: u32) -> Result<Option<&'static [String]>, StoreError> {
    let (c, r) = catalog()?;
    if !crate::purify::ordinary_target(i64::from(item))? {
        return Ok(None);
    }
    let at = r.partition_point(|v| v.1 < item);
    Ok(r.get(at)
        .filter(|v| v.0 <= item)
        .and_then(|v| c.sockets.get(&v.2))
        .map(Vec::as_slice))
}
fn allowed_color(color: &str, item: u32) -> Result<bool, StoreError> {
    Ok(catalog()?
        .0
        .emblems
        .get(&item)
        .is_some_and(|colors| colors.iter().any(|c| c == color || c == "[M socket]")))
}
fn occupied(state: &Value, name: &str, slot: i32) -> bool {
    state.get(name).filter(|v| !v.is_null()).is_some_and(|v| {
        v.as_object()
            .is_none_or(|m| m.keys().any(|k| k.parse::<i32>().ok() == Some(slot)))
    })
}
fn permanent(state: &Value, item: u32, slot: i32) -> bool {
    crate::period_inventory::classify(i64::from(item)) == 0
        && !occupied(state, "adventure_item_expiry", slot)
}
struct Plan {
    row: CharacterRecord,
    remaining: Vec<Emblem907Remaining>,
}
fn plan(
    row: &CharacterRecord,
    target: u16,
    item: u32,
    entries: &[Emblem907Entry],
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let target = i32::from(target);
    let Some(colors) = sockets(item)? else {
        return Ok(None);
    };
    if !(1..=2).contains(&entries.len())
        || entries
            .iter()
            .map(|e| e.socket)
            .collect::<BTreeSet<_>>()
            .len()
            != entries.len()
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let prior = state.clone();
    let extra = crate::tutorial_flags::expansion(&state);
    let Some(range) = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?
        .known_equipment_range(i64::from(item))
    else {
        return Ok(None);
    };
    if range.0 != 9
        || !(9..=40 + extra).contains(&target)
        || crate::tutorial_flags::locked(&state, target)
        || !permanent(&state, item, target)
    {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len()
        || !bag.contains(&(target, i64::from(item), 1))
    {
        return Ok(None);
    }
    let view = NativeCraftView::read(&state)?;
    let Some(old) = view.states.get(&target) else {
        return Ok(None);
    };
    if old.item != i64::from(item)
        || old.growth_until != 0
        || old.privilege_lease != 0
        || old.fusion.is_some()
        || old.purified_soul
    {
        return Ok(None);
    }
    let Some(mut values) = old.emblems.clone().filter(|v| v.len() == colors.len()) else {
        return Ok(None);
    };
    for (color, &value) in colors.iter().zip(&values) {
        if value != u32::MAX && !allowed_color(color, value)? {
            return Ok(None);
        }
    }
    let mut groups = Vec::<(u16, u32, i64)>::new();
    for e in entries {
        let socket = usize::from(e.socket);
        let slot = i32::from(e.source_slot);
        // Dedicated ordinary emblem tab only; historical misplaced stocks
        // are intentionally not changed by this narrow path.
        if slot == target
            || !(289..=344).contains(&slot)
            || socket >= colors.len()
            || values[socket] != u32::MAX
            || !allowed_color(&colors[socket], e.source_item)?
            || !permanent(&state, e.source_item, slot)
            || crate::tutorial_flags::locked(&state, slot)
            || [
                "unsealed",
                "durability",
                "equipment_craft",
                "change_ability",
            ]
            .iter()
            .any(|k| occupied(&state, k, slot))
        {
            return Ok(None);
        }
        values[socket] = e.source_item;
        if let Some(group) = groups.iter_mut().find(|v| v.0 == e.source_slot) {
            if group.1 != e.source_item {
                return Ok(None);
            }
            group.2 += 1;
        } else {
            groups.push((e.source_slot, e.source_item, 1));
        }
    }
    let mut remaining = Vec::new();
    for (slot, emblem, count) in groups {
        let Some(at) = bag.iter().position(|v| {
            v.0 == i32::from(slot)
                && v.1 == i64::from(emblem)
                && v.2 >= count
                && v.2 <= i64::from(i32::MAX)
        }) else {
            return Ok(None);
        };
        let left = bag[at].2 - count;
        if left == 0 {
            bag.remove(at);
        } else {
            bag[at].2 = left;
        }
        remaining.push(Emblem907Remaining {
            source_slot: slot,
            remaining: left as u32,
        });
    }
    let key = target.to_string();
    let Some(map) = state
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    if map
        .keys()
        .any(|k| k != &key && k.parse::<i32>().ok() == Some(target))
    {
        return Ok(None);
    }
    let Some(saved) = map.get_mut(&key).and_then(Value::as_object_mut) else {
        return Ok(None);
    };
    saved.insert("Emblems".into(), json!(values));
    let expected = crate::craft::CraftState {
        emblems: Some(values),
        ..old.clone()
    };
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let checked = next.state()?;
    let after = NativeCraftView::read(&checked)?;
    let mut actual = crate::tutorial_flags::inventory(&checked, now);
    actual.sort_by_key(|v| v.0);
    bag.sort_by_key(|v| v.0);
    if actual != bag
        || after.states.get(&target) != Some(&expected)
        || checked.get("equipment") != prior.get("equipment")
        || checked.get("gold") != prior.get("gold")
        || checked.get("change_ability") != prior.get("change_ability")
    {
        return Ok(None);
    }
    Ok(Some(Plan {
        row: next,
        remaining,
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
fn feedback(packets: &mut Vec<EntryPacket>, reason: &str) -> Result<(), StoreError> {
    for short in [false, true] {
        packets.push(packet(
            0,
            488,
            crate::town_entry::activity_body(reason, short)?,
        ));
    }
    Ok(())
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
    let reject = || -> Result<Outcome, StoreError> {
        let mut packets = vec![packet(
            1,
            907,
            EmblemReply::Rejected907.encode().map_err(|_| invalid())?,
        )];
        if c.current && selected.is_some() {
            feedback(
                &mut packets,
                "镶嵌失败，未扣徽章。请检查孔位、颜色、重复镶嵌、活动开关及可用数量。",
            )?;
        }
        Ok(Outcome {
            prepared: None,
            packets,
        })
    };
    let Ok(EmblemRequest::Embed907 {
        target_slot,
        target_item,
        entries,
    }) = EmblemRequest::decode(907, body)
    else {
        return reject();
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return reject();
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return reject();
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
        return reject();
    }
    let plan = match plan(&row, target_slot, target_item, &entries, c.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return reject(),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row)
        .and_then(|v| crate::selection_switch::commit_projection(&snapshot, physical, &v, c.now))?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return reject();
        }
        Err(e) => return Err(e),
    };
    let before = row.state()?;
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, c.now)?;
    let after = runtime.state()?;
    let old_view = NativeCraftView::read(&before)?;
    let new_view = NativeCraftView::read(&after)?;
    let mut packets = vec![packet(
        1,
        907,
        EmblemReply::Embedded907 {
            remaining: plan.remaining,
        }
        .encode()
        .map_err(|_| invalid())?,
    )];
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
    feedback(
        &mut packets,
        &format!("已镶嵌 {} 枚徽章，请查看背包装备。", entries.len()),
    )?;
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::craft::CraftState;
    fn fixture() -> CharacterRecord {
        let gear = 100050017;
        let craft = CraftState {
            item: gear,
            upgrade: 7,
            quality: 44,
            emblems: Some(vec![u32::MAX; 2]),
            ..Default::default()
        };
        CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 100,
            job: 0,
            state_json: json!({
                "gold":500,"inventory":[[9,gear,1],[289,2052,3],[290,2050,2],[291,2052,1]],
                "equipment_craft":{"9":craft},"durability":{"9":5},
                "change_ability":{"9":[gear,13]}
            })
            .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn entry(slot: u16, item: u32, socket: u8) -> Emblem907Entry {
        Emblem907Entry {
            source_slot: slot,
            source_item: item,
            socket,
        }
    }
    #[test]
    fn ordinary_existing_empty_sockets_conserve_inventory_and_attributes() {
        let row = fixture();
        let now = 1790000000;
        let gear = 100050017;
        assert_eq!(
            sockets(gear).unwrap().unwrap(),
            ["[C socket]", "[C socket]"]
        );
        let result = plan(
            &row,
            9,
            gear,
            &[entry(289, 2052, 0), entry(289, 2052, 1)],
            now,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            result.remaining,
            vec![Emblem907Remaining {
                source_slot: 289,
                remaining: 1
            }]
        );
        let state = result.row.state().unwrap();
        assert_eq!(
            state["inventory"],
            json!([[9, gear, 1], [289, 2052, 1], [290, 2050, 2], [291, 2052, 1]])
        );
        let before = row.state().unwrap();
        let old = NativeCraftView::read(&before).unwrap();
        let new = NativeCraftView::read(&state).unwrap();
        let expected = CraftState {
            emblems: Some(vec![2052, 2052]),
            ..old.states[&9].clone()
        };
        assert_eq!(new.states[&9], expected);
        assert_eq!(state["durability"], before["durability"]);
        assert_eq!(state["change_ability"], before["change_ability"]);
        assert_eq!(state["gold"], before["gold"]);
        assert!(
            plan(&result.row, 9, gear, &[entry(291, 2052, 0)], now)
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn invalid_or_partial_operation_never_spends_or_opens() {
        let row = fixture();
        let gear = 100050017;
        let now = 1790000000;
        for entries in [
            vec![entry(290, 2050, 0)],
            vec![entry(291, 2052, 0), entry(291, 2052, 1)],
            vec![entry(289, 2052, 0), entry(289, 2052, 0)],
            vec![entry(289, 2052, 2)],
            vec![entry(289, 2052, 0), entry(290, 2050, 1)],
            vec![entry(289, 2053, 0)],
            vec![],
        ] {
            assert!(plan(&row, 9, gear, &entries, now).unwrap().is_none());
        }
        let mut state = row.state().unwrap();
        for key in [
            "inventory_locks",
            "sort_lock",
            "equipment_lock",
            "adventure_item_expiry",
        ] {
            let mut modified = row.clone();
            state[key] = json!({"289":true});
            modified.state_json = state.to_string();
            assert!(
                plan(&modified, 9, gear, &[entry(289, 2052, 0)], now)
                    .unwrap()
                    .is_none()
            );
            state.as_object_mut().unwrap().shift_remove(key);
        }
        state["equipment_craft"]["9"]["Emblems"] = Value::Null;
        let mut modified = row.clone();
        modified.state_json = state.to_string();
        assert!(
            plan(&modified, 9, gear, &[entry(289, 2052, 0)], now)
                .unwrap()
                .is_none()
        );
        assert_eq!(row, fixture());
    }
}
