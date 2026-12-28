//! Ordinary, existing-instance Norton inheritance only.
//! No device, rental, fusion, grant, or account entitlement is introduced.
use crate::{
    craft::{CraftState, NativeCraftView},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
    town_movement::resume::{Position, TownResumeCatalog},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::Read, sync::OnceLock};

const CLOSED: &str = "请在诺顿处或使用一次性继承装置打开继承窗口。";
const DEVICE: &str = "继承装置不可用，请确认活动已开启、道具还在背包中且没有锁定。";
const PART: &str =
    "请放入两件同部位的100级神器以上装备，武器要同类型。限期、改造和特殊装备暂不支持。";
const POSITION: &str = "装备位置已变化或被锁定，请重新选择。";
const EMPTY: &str = "材料装备没有可继承的打造属性。";
const RESTRICTED: &str = "请检查装备是否处于租赁、异界气息未净化或其他受限状态。";
const ORE: &str = "在诺顿处继承需要50个未锁定的堇青石。";
const RECORD: &str = "装备记录已变化，请重新打开继承窗口。";
const UNREADABLE: &str = "无法读取这两件装备的属性，请重新打开背包。";
const SUCCESS: &str = "装备继承完成，已消耗堇青石 ×50。两件装备仍在原背包位置。";
const FIELDS: [&str; 9] = [
    "Type",
    "Value",
    "Upgrade",
    "Forge",
    "EnchantCard",
    "EnchantStage",
    "Emblems",
    "Reinforce11",
    "Reinforce12",
];
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
type Group = (u32, i8, bool);
fn groups() -> Result<&'static Vec<Group>, StoreError> {
    static DATA: OnceLock<Result<Vec<Group>, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/inheritance-ordinary.b64")
            .lines()
            .collect::<String>();
        let data = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(data.as_slice())
            .take(13741)
            .read_to_end(&mut raw)
            .map_err(|_| invalid())?;
        if raw.len() != 13740 {
            return Err(invalid());
        }
        let mut out: Vec<Group> = Vec::new();
        for row in raw.chunks_exact(6) {
            let item = u32::from_le_bytes(row[..4].try_into().map_err(|_| invalid())?);
            let group = row[4] as i8;
            if item == 0
                || group == 0
                || group.unsigned_abs() > 48
                || row[5] > 1
                || out.last().is_some_and(|v| v.0 >= item)
            {
                return Err(invalid());
            }
            out.push((item, group, row[5] == 1));
        }
        if out.iter().filter(|r| r.2).count() != 1562 {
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
pub(crate) fn metadata() -> Result<(usize, usize, String), StoreError> {
    use sha2::{Digest, Sha256};
    let all = groups()?;
    let mut hash = Sha256::new();
    for &(item, family, allowed) in all {
        hash.update(item.to_le_bytes());
        hash.update([family as u8, u8::from(allowed)]);
    }
    Ok((
        all.len(),
        all.iter().filter(|v| v.2).count(),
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
    receiver: u32,
}
fn parse(body: &[u8]) -> Result<Request, &'static str> {
    if body.len() != 16 {
        return Err(CLOSED);
    }
    let payment = i32::from_le_bytes(body[12..16].try_into().map_err(|_| CLOSED)?);
    if payment > 0 {
        return Err(DEVICE);
    }
    if payment != -1 {
        return Err(CLOSED);
    }
    Ok(Request {
        from: i32::from(u16::from_le_bytes(
            body[..2].try_into().map_err(|_| CLOSED)?,
        )),
        material: u32::from_le_bytes(body[2..6].try_into().map_err(|_| CLOSED)?),
        to: i32::from(u16::from_le_bytes(
            body[6..8].try_into().map_err(|_| CLOSED)?,
        )),
        receiver: u32::from_le_bytes(body[8..12].try_into().map_err(|_| CLOSED)?),
    })
}
fn transferable(c: &CraftState) -> bool {
    c.r#type != 0
        || c.upgrade != 0
        || c.forge != 0
        || c.enchant_card != 0
        || c.emblems.as_ref().is_some_and(|v| !v.is_empty())
        || c.reinforce11 != 0
        || c.reinforce12 != 0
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
type Planned = Result<CharacterRecord, &'static str>;
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Planned, StoreError> {
    let (Some(from_group), Some(to_group)) = (group(r.material)?, group(r.receiver)?) else {
        return Ok(Err(PART));
    };
    if r.from == r.to || from_group.1.unsigned_abs() != to_group.1 as u8 || to_group.1 <= 0 {
        return Ok(Err(PART));
    }
    let mut state = row.state()?;
    let prior = state.clone();
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(Err(POSITION));
    }
    let extra = crate::tutorial_flags::expansion(&state);
    for (slot, item) in [(r.from, r.material), (r.to, r.receiver)] {
        if !(9..=40 + extra).contains(&slot)
            || crate::tutorial_flags::locked(&state, slot)
            || !bag
                .iter()
                .any(|v| v.0 == slot && v.1 == i64::from(item) && v.2 == 1)
        {
            return Ok(Err(POSITION));
        }
    }
    let view = NativeCraftView::read(&state)?;
    let Some(from) = view.states.get(&r.from).filter(|v| transferable(v)) else {
        return Ok(Err(EMPTY));
    };
    let to = view
        .states
        .get(&r.to)
        .cloned()
        .unwrap_or_else(|| CraftState {
            item: i64::from(r.receiver),
            ..Default::default()
        });
    if !ordinary(from, r.material, from_group.2) || !ordinary(&to, r.receiver, to_group.2) {
        return Ok(Err(RESTRICTED));
    }
    let mut due = 50;
    let mut sources = bag
        .iter()
        .filter(|v| {
            v.1 == 10312876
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
            return Ok(Err(ORE));
        };
        if count == take {
            bag.remove(at);
            if !crate::tutorial_flags::clear_position(&mut state, &prior, slot, false, now) {
                return Ok(Err(ORE));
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
        return Ok(Err(ORE));
    }
    let Some(records) = state
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    else {
        return Ok(Err(RECORD));
    };
    let from_key = r.from.to_string();
    let to_key = r.to.to_string();
    let Some(mut donor) = records.get(&from_key).and_then(Value::as_object).cloned() else {
        return Ok(Err(RECORD));
    };
    let mut target = match records.get(&to_key) {
        Some(v) => match v.as_object() {
            Some(v) => v.clone(),
            None => return Ok(Err(RECORD)),
        },
        None => serde_json::to_value(&to)
            .map_err(|_| invalid())?
            .as_object()
            .cloned()
            .ok_or_else(invalid)?,
    };
    for field in FIELDS {
        target.shift_remove(field);
        if let Some(value) = donor.shift_remove(field).filter(|v| !v.is_null()) {
            target.insert(field.into(), value);
        }
    }
    donor.shift_remove("Inherited");
    target.insert("Inherited".into(), json!(true));
    records.insert(from_key.clone(), Value::Object(donor.clone()));
    records.insert(to_key.clone(), Value::Object(target.clone()));
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(Err(RECORD));
    };
    let checked = next.state()?;
    let updated = NativeCraftView::read(&checked)?;
    if updated
        .states
        .get(&r.from)
        .is_none_or(|v| v.item != i64::from(r.material) || transferable(v) || v.inherited)
        || updated
            .states
            .get(&r.to)
            .is_none_or(|v| v.item != i64::from(r.receiver) || !v.inherited)
        || checked
            .get("equipment_craft")
            .and_then(|v| v.get(&from_key))
            .and_then(Value::as_object)
            != Some(&donor)
        || checked
            .get("equipment_craft")
            .and_then(|v| v.get(&to_key))
            .and_then(Value::as_object)
            != Some(&target)
        || checked.get("equipment") != prior.get("equipment")
        || crate::ordinary3_pickup::wallet(&checked, "gold")
            != crate::ordinary3_pickup::wallet(&prior, "gold")
    {
        return Ok(Err(RECORD));
    }
    Ok(Ok(next))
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
    let mut packets = vec![packet(1, 1722, vec![0, 20, 0])];
    if selected {
        packets.extend(feedback(&format!("{reason} 未扣除材料。"))?);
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
    let deny = |reason| reject(selected.is_some(), reason);
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return deny(CLOSED);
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
    let planned = match plan(&row, r, c.now) {
        Ok(Ok(v)) => v,
        Ok(Err(reason)) => return deny(reason),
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
    let mut ack = vec![1];
    ack.extend(&body[..12]);
    packets.push(packet(1, 1722, ack));
    packets.extend(feedback(SUCCESS)?);
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_equipment_and_location_never_transfer() {
        assert_eq!(group(100050882).unwrap(), Some((100050882, 2, true)));
        assert_eq!(group(100050889).unwrap(), Some((100050889, -2, true)));
        assert_eq!(group(401000096).unwrap(), None);
        let mut row=CharacterRecord{id:1,account_id:String::new(),slot:0,name:"fixture".into(),level:100,job:0,
        state_json:json!({"completed_quests":[3156,3159],"inventory":[[9,100050882,1],[10,100050889,1],[121,10312876,100]],
            "equipment_craft":{"9":{"Item":100050882,"Upgrade":7}}}).to_string(),
        favorite_slot:0,other:Default::default()};
        let west = Position {
            town: 40,
            area: 1,
            x: 1330,
            y: 220,
            dir: 5,
        };
        let camp = Position {
            town: 40,
            area: 3,
            x: 599,
            y: 180,
            dir: 5,
        };
        assert!(allowed_role(&row, west).unwrap());
        assert!(allowed_role(&row, camp).unwrap());
        assert!(!allowed_role(&row, Position { x: 300, ..west }).unwrap());
        let before = row.clone();
        assert_eq!(
            plan(
                &row,
                Request {
                    from: 9,
                    material: 100050882,
                    to: 10,
                    receiver: 100050889
                },
                1790000000
            )
            .unwrap(),
            Err(PART)
        );
        assert_eq!(row, before);
        row.state_json = json!({"completed_quests":[3156]}).to_string();
        assert!(!allowed_role(&row, camp).unwrap());
        let fused = CraftState {
            item: 100050882,
            upgrade: 7,
            fusion: Some(Default::default()),
            ..Default::default()
        };
        assert!(!ordinary(&fused, 100050882, true));
        assert!(!ordinary(
            &CraftState {
                fusion: None,
                ..fused
            },
            100050882,
            false
        ));
    }
}

#[cfg(test)]
mod source_pair_tests {
    use super::*;

    #[test]
    fn original_complete_ordered_inheritance_family_pairs() {
        // Pure known template classification. This is not current held gear,
        // an inheritance authorization, a transaction or any payment.
        fn mix(digest: &mut u64, value: u32) {
            for byte in value.to_le_bytes() {
                *digest = (*digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
            }
        }
        let known = groups().unwrap();
        assert_eq!(known.len(), 2_290);
        let mut allowed = 0;
        let mut positive = 0;
        let mut negative = 0;
        for &(item, family, ordinary) in known {
            assert_eq!(group(item).unwrap(), Some((item, family, ordinary)));
            if ordinary {
                allowed += 1;
            }
            if family < 0 {
                negative += 1;
            } else {
                positive += 1;
            }
        }
        assert_eq!(allowed, 1_562);
        assert_eq!(positive, 1_503);
        assert_eq!(negative, 787);
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut cases = 0;
        let mut same = 0;
        let mut ordinary_same = 0;
        let mut negative_donors = 0;
        let mut same_template = 0;
        for &(material, material_family, ordinary_material) in known {
            for &(receiver, receiver_family, ordinary_receiver) in known {
                // Same signed-family comparison used in the existing plan.
                // Distinct instance, original craft state, lock, ownership
                // and fee are subsequent business conditions, not this read.
                let actual =
                    material_family.unsigned_abs() == receiver_family as u8 && receiver_family > 0;
                let ordinary = actual && ordinary_material && ordinary_receiver;
                if actual {
                    same += 1;
                    if material_family < 0 {
                        negative_donors += 1;
                    }
                    if material == receiver {
                        same_template += 1;
                    }
                }
                if ordinary {
                    ordinary_same += 1;
                }
                for value in [material, receiver, u32::from(actual), u32::from(ordinary)] {
                    mix(&mut digest, value);
                }
                cases += 1;
            }
        }
        assert_eq!(cases, 5_244_100);
        assert_eq!(same, 428_692);
        assert_eq!(ordinary_same, 267_272);
        assert_eq!(negative_donors, 172_607);
        assert_eq!(same_template, 1_503);
        assert_eq!(format!("{digest:016x}"), "bf73433b19ae4e45");
        assert_eq!(group(0).unwrap(), None);
    }
}
