//! Ordinary Norton two-instance 95→96–100 carving; no item conversion.
use crate::{
    craft::{CraftState, NativeCraftView},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
    town_movement::resume::{Position, TownResumeCatalog},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::Read, sync::OnceLock};
const CLOSED: &str = "请在诺顿处打开装备铭刻窗口。";
const UPGRADE_CLOSED: &str = "请在切斯特小镇的杜罗西处打开装备升级窗口。";
const PART: &str = "请用95级材料装备向同部位的96至100级装备铭刻。武器须同类型。";
const POSITION: &str = "装备已移动、锁定或不在普通装备栏，请重新选择。";
const RESTRICTED: &str = "请检查装备租期、改造、融合、净化和使用限制。";
const EMPTY: &str = "材料装备没有可铭刻的强化、增幅、锻造、附魔或徽章。";
const RECORD: &str = "装备信息有变化，请重新打开窗口。";
const UNREADABLE: &str = "无法核对原装备信息，请重新打开装备栏。";
const FIELDS: [&str; 11] = [
    "Item",
    "Type",
    "Value",
    "Upgrade",
    "Forge",
    "Emblems",
    "EnchantCard",
    "EnchantStage",
    "Reinforce11",
    "Reinforce12",
    "Inherited",
];
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
type Group = (u32, u8, u8, u8, u8);
fn groups() -> Result<&'static Vec<Group>, StoreError> {
    static DATA: OnceLock<Result<Vec<Group>, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let b64 = include_str!("../resources/native-entry/carve-ordinary.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(b64).map_err(|_| invalid())?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(80049)
            .read_to_end(&mut raw)
            .map_err(|_| invalid())?;
        if raw.len() != 80048 {
            return Err(invalid());
        }
        let mut out: Vec<Group> = Vec::new();
        for row in raw.chunks_exact(8) {
            let item = u32::from_le_bytes(row[..4].try_into().map_err(|_| invalid())?);
            if item == 0
                || !(12..=68).contains(&row[4])
                || !(95..=100).contains(&row[5])
                || !matches!(row[6],11..=16|18..=23)
                || row[7] > 3
                || out.last().is_some_and(|v| v.0 >= item)
            {
                return Err(invalid());
            }
            out.push((item, row[4], row[5], row[6], row[7]));
        }
        if out.iter().filter(|r| r.2 == 95).count() != 7498
            || out.iter().filter(|r| r.4 == 0).count() != 8966
        {
            return Err(invalid());
        }
        Ok(out)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn group(item: u32) -> Result<Option<Group>, StoreError> {
    let all = groups()?;
    Ok(all
        .binary_search_by_key(&item, |v| v.0)
        .ok()
        .map(|i| all[i]))
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<(usize, usize, usize, String), StoreError> {
    use sha2::{Digest, Sha256};
    let all = groups()?;
    let mut hash = Sha256::new();
    for &(id, kind, level, part, flags) in all {
        hash.update(id.to_le_bytes());
        hash.update([kind, level, part, flags]);
    }
    Ok((
        all.len(),
        all.iter().filter(|v| v.2 == 95).count(),
        all.iter().filter(|v| v.4 == 0).count(),
        format!("{:X}", hash.finalize()),
    ))
}
fn allowed_role(row: &CharacterRecord, p: Position) -> Result<bool, StoreError> {
    let near = match (p.town, p.area) {
        (40, 1) => (i64::from(p.x) - 1330).abs() <= 180 && (i64::from(p.y) - 163).abs() <= 100,
        (40, 3) => (i64::from(p.x) - 599).abs() <= 180 && (i64::from(p.y) - 124).abs() <= 100,
        _ => false,
    };
    Ok(near
        && row.level >= 17
        && crate::quests::NativeQuestCatalog::pinned()?
            .effective_completed(row)?
            .contains(&3156)
        && TownResumeCatalog::pinned()?.allowed(row, p)?)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(text: &str) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(vec![
        packet(0, 488, crate::town_entry::activity_body(text, false)?),
        packet(0, 488, crate::town_entry::activity_body(text, true)?),
    ])
}
#[derive(Clone, Copy)]
struct Request {
    from: i32,
    material: u32,
    to: i32,
    target: u32,
    keep_level: bool,
    keep_forge: bool,
}
fn parse(body: &[u8]) -> Result<Request, &'static str> {
    if body.first() == Some(&1) {
        return Err(UPGRADE_CLOSED);
    }
    if body.len() != 16 || body[0] != 0 || body[13] > 1 || body[14] > 1 || body[15] != 1 {
        return Err(CLOSED);
    }
    Ok(Request {
        from: i32::from(u16::from_le_bytes(
            body[1..3].try_into().map_err(|_| CLOSED)?,
        )),
        material: u32::from_le_bytes(body[3..7].try_into().map_err(|_| CLOSED)?),
        to: i32::from(u16::from_le_bytes(
            body[7..9].try_into().map_err(|_| CLOSED)?,
        )),
        target: u32::from_le_bytes(body[9..13].try_into().map_err(|_| CLOSED)?),
        keep_level: body[13] == 1,
        keep_forge: body[14] == 1,
    })
}
fn ordinary(c: &CraftState, item: u32, allowed: bool) -> bool {
    allowed
        && c.item == i64::from(item)
        && (0..=4).contains(&c.r#type)
        && (0..=31).contains(&c.upgrade)
        && c.growth_until == 0
        && c.privilege_lease == 0
        && !c.purified_soul
        && !c.no_disassembly
        && !c.no_epic_exchange
        && c.emblems.as_ref().is_none_or(|v| v.len() <= 2)
        && c.fusion.is_none()
        && (c.enchant_stage == 0 || c.enchant_card != 0)
}

fn cost(old: &CraftState, keep_level: bool, keep_forge: bool) -> (i32, u8, i64) {
    let level = if keep_level {
        old.upgrade
    } else {
        old.upgrade.min(10)
    };
    let forge = if keep_forge {
        old.forge
    } else {
        old.forge.min(5)
    };
    let stones =
        1 + match level {
            ..=10 => 0,
            11 => 10,
            12 => 13,
            13 => 18,
            _ => 20,
        } + match forge {
            ..=5 => 0,
            6 => 10,
            7 => 13,
            _ => 18,
        };
    (level, forge, stones)
}
fn update_record(
    records: &mut serde_json::Map<String, Value>,
    slot: i32,
    expected: &CraftState,
) -> Result<bool, StoreError> {
    let key = slot.to_string();
    let data = serde_json::to_value(expected).map_err(|_| invalid())?;
    let Some(values) = data.as_object() else {
        return Err(invalid());
    };
    match records.get_mut(&key) {
        Some(Value::Object(existing)) => {
            for field in FIELDS {
                existing.shift_remove(field);
                if let Some(value) = values.get(field).filter(|v| !v.is_null()) {
                    existing.insert(field.into(), value.clone());
                }
            }
        }
        Some(_) => return Ok(false),
        None => {
            records.insert(key, data);
        }
    }
    Ok(true)
}
type Planned = Result<(CharacterRecord, i64), String>;
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Planned, StoreError> {
    let (Some(from_rule), Some(to_rule)) = (group(r.material)?, group(r.target)?) else {
        return Ok(Err(PART.into()));
    };
    if r.from == r.to
        || r.material == r.target
        || from_rule.1 != to_rule.1
        || from_rule.2 != 95
        || to_rule.2 < 96
        || from_rule.3 != to_rule.3
        || from_rule.4 & 2 != 0
        || to_rule.4 != 0
    {
        return Ok(Err(PART.into()));
    }
    let mut state = row.state()?;
    let prior = state.clone();
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(Err(POSITION.into()));
    }
    let extra = crate::tutorial_flags::expansion(&state);
    for (slot, item) in [(r.from, r.material), (r.to, r.target)] {
        if !(9..=40 + extra).contains(&slot)
            || crate::tutorial_flags::locked(&state, slot)
            || !bag
                .iter()
                .any(|v| v.0 == slot && v.1 == i64::from(item) && v.2 == 1)
        {
            return Ok(Err(POSITION.into()));
        }
    }
    let view = NativeCraftView::read(&state)?;
    let donor = view
        .states
        .get(&r.from)
        .cloned()
        .unwrap_or_else(|| CraftState {
            item: i64::from(r.material),
            ..Default::default()
        });
    let target = view
        .states
        .get(&r.to)
        .cloned()
        .unwrap_or_else(|| CraftState {
            item: i64::from(r.target),
            ..Default::default()
        });
    if !ordinary(&donor, r.material, from_rule.4 == 0)
        || !ordinary(&target, r.target, to_rule.4 == 0)
        || donor.forge > 8
        || view.abilities.contains_key(&r.from)
        || state
            .get("change_ability")
            .and_then(Value::as_object)
            .is_some_and(|m| m.contains_key(&r.from.to_string()))
    {
        return Ok(Err(RESTRICTED.into()));
    }
    if donor.r#type == 0
        && donor.value == 0
        && donor.upgrade == 0
        && donor.forge == 0
        && donor.enchant_card == 0
        && donor
            .emblems
            .as_ref()
            .is_none_or(|v| !v.iter().any(|n| *n != 0))
    {
        return Ok(Err(EMPTY.into()));
    }
    let (level, forge, stones) = cost(&donor, r.keep_level, r.keep_forge);
    let fee = format!("本次需要堇青石 ×50、铭刻之石 ×{stones}。请检查数量和材料锁。");
    for (item, mut due) in [(10312876, 50), (10313617, stones)] {
        let mut sources = bag
            .iter()
            .filter(|v| {
                v.1 == item
                    && (121..=152 + extra).contains(&v.0)
                    && v.2 > 0
                    && v.2 <= i64::from(i32::MAX)
                    && !crate::tutorial_flags::locked(&state, v.0)
            })
            .copied()
            .collect::<Vec<_>>();
        sources.sort_by_key(|v| v.0);
        for (slot, _, count) in sources {
            let take = due.min(count);
            let Some(at) = bag.iter().position(|v| v.0 == slot) else {
                return Ok(Err(fee));
            };
            if take == count {
                bag.remove(at);
                if !crate::tutorial_flags::clear_position(&mut state, &prior, slot, false, now) {
                    return Ok(Err(fee));
                }
            } else {
                bag[at].2 -= take
            }
            due -= take;
            if due == 0 {
                break;
            }
        }
        if due != 0 {
            return Ok(Err(fee));
        }
    }
    let cleared = CraftState {
        r#type: 0,
        value: 0,
        upgrade: 0,
        forge: 0,
        enchant_card: 0,
        enchant_stage: 0,
        emblems: None,
        inherited: false,
        ..donor.clone()
    };
    let received = CraftState {
        item: i64::from(r.target),
        r#type: donor.r#type,
        value: donor.value,
        upgrade: level,
        forge,
        emblems: donor.emblems.clone(),
        enchant_card: donor.enchant_card,
        enchant_stage: donor.enchant_stage,
        reinforce11: 0,
        reinforce12: 0,
        inherited: true,
        ..target
    };
    if state.get("equipment_craft").is_none_or(Value::is_null) {
        state["equipment_craft"] = json!({})
    }
    let Some(records) = state
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    else {
        return Ok(Err(RECORD.into()));
    };
    if !update_record(records, r.from, &cleared)? || !update_record(records, r.to, &received)? {
        return Ok(Err(RECORD.into()));
    }
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(Err(RECORD.into()));
    };
    let checked = next.state()?;
    let updated = NativeCraftView::read(&checked)?;
    if updated.states.get(&r.from) != Some(&cleared)
        || updated.states.get(&r.to) != Some(&received)
        || checked.get("equipment") != prior.get("equipment")
        || crate::ordinary3_pickup::wallet(&checked, "gold")
            != crate::ordinary3_pickup::wallet(&prior, "gold")
    {
        return Ok(Err(RECORD.into()));
    }
    Ok(Ok((next, stones)))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) position: Position,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn reject(selected: bool, reason: &str) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 1721, vec![0, 20, 0])];
    if selected {
        packets.extend(feedback(&format!("{reason} 未扣材料。"))?);
    }
    Ok(Outcome {
        prepared: None,
        packets,
    })
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let deny = |reason: &str| reject(selected.is_some(), reason);
    let default_reason = if body.first() == Some(&1) {
        UPGRADE_CLOSED
    } else {
        CLOSED
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return deny(default_reason);
    };
    let r = match parse(body) {
        Ok(r) => r,
        Err(reason) => return deny(reason),
    };
    if !allowed_role(selected, c.position)? {
        return deny(CLOSED);
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return deny(POSITION);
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
        return deny(POSITION);
    }
    if !allowed_role(&row, c.position)? {
        return deny(CLOSED);
    }
    let (planned, stones) = match plan(&row, r, c.now) {
        Ok(Ok(v)) => v,
        Ok(Err(reason)) => return deny(&reason),
        Err(StoreError::InvalidRecord) => return deny(UNREADABLE),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &planned).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now),
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return deny(RECORD);
        }
        Err(e) => return Err(e),
    };
    let before = row.state()?;
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, c.now)?;
    let after = runtime.state()?;
    let old = crate::tutorial_flags::inventory(&before, c.now);
    let new = crate::tutorial_flags::inventory(&after, c.now);
    let old_view = NativeCraftView::read(&before)?;
    let new_view = NativeCraftView::read(&after)?;
    let mut packets = Vec::new();
    for slot in old.iter().chain(&new).map(|v| v.0).collect::<BTreeSet<_>>() {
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
    let mut ack = vec![1, 0];
    ack.extend((r.to as u16).to_le_bytes());
    ack.extend(r.target.to_le_bytes());
    packets.push(packet(1, 1721, ack));
    packets.extend(feedback(&format!(
        "铭刻完成，材料装备已保留。消耗堇青石 ×50、铭刻之石 ×{stones}。"
    ))?);
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_carving_rejects_conversion_and_invalid_location() {
        assert_eq!(group(100050792).unwrap(), Some((100050792, 13, 95, 13, 0)));
        assert_eq!(group(100050882).unwrap(), Some((100050882, 13, 100, 13, 0)));
        assert!(group(400050181).unwrap().is_some_and(|v| v.4 != 0));
        let old = CraftState {
            item: 101000783,
            upgrade: 13,
            forge: 7,
            ..Default::default()
        };
        assert_eq!(cost(&old, true, true), (13, 7, 32));
        assert_eq!(cost(&old, false, false), (10, 5, 1));
        assert_eq!(cost(&old, true, false), (13, 5, 19));
        assert_eq!(cost(&old, false, true), (10, 7, 14));
        let mut row = CharacterRecord {
            id: 1,
            account_id: String::new(),
            slot: 0,
            name: "fixture".into(),
            level: 100,
            job: 0,
            state_json: json!({"completed_quests":[3156,3159]}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let west = Position {
            town: 40,
            area: 1,
            x: 1330,
            y: 220,
            dir: 5,
        };
        assert!(allowed_role(&row, west).unwrap());
        assert!(!allowed_role(&row, Position { x: 300, ..west }).unwrap());
        row.state_json = json!({"completed_quests":[]}).to_string();
        assert!(!allowed_role(&row, west).unwrap());
        let mut upgrade = [0; 16];
        upgrade[0] = 1;
        upgrade[15] = 1;
        assert!(matches!(parse(&upgrade), Err(UPGRADE_CLOSED)));
        let restricted = CraftState {
            fusion: Some(Default::default()),
            ..old
        };
        assert!(!ordinary(&restricted, 101000783, true));
    }
}
