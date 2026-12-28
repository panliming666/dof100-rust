//! Original C44 redemption of a previously owned ordinary legacy avatar
//! expansion coupon. No cash purchase, high-stage coupon or source grant.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
const FIRST: i64 = 2_683_901;
const LAST: i64 = 2_683_915;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn target(item: i64) -> Option<i64> {
    (FIRST..=LAST).contains(&item).then_some(item - 2_683_900)
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
    code: u32,
    item: i64,
}
pub(crate) fn parse(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
) -> Result<Option<Request>, StoreError> {
    let compact = body.len() == 10;
    let at = if compact {
        2
    } else if body.len() == 15 && body[2] == 0 {
        3
    } else {
        return Ok(None);
    };
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let instance = u32::from_le_bytes(body[at..at + 4].try_into().map_err(|_| invalid())?);
    let code = u32::from_le_bytes(body[at + 4..at + 8].try_into().map_err(|_| invalid())?);
    let item = if target(i64::from(code)).is_some() {
        i64::from(code)
    } else if code == 0 && !compact {
        let Some(row) = selected else {
            return Ok(None);
        };
        let state = row.state()?;
        let Some(item) = crate::tutorial_flags::inventory(&state, now)
            .into_iter()
            .find(|v| v.0 == i32::from(slot) && target(v.1).is_some())
            .map(|v| v.1)
        else {
            return Ok(None);
        };
        item
    } else {
        return Ok(None);
    };
    Ok(Some(Request {
        slot,
        instance,
        code,
        item,
    }))
}
fn protected(state: &Value, slot: i32) -> bool {
    [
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
                .is_none_or(|m| m.keys().any(|k| k.parse::<i32>().ok() == Some(slot)))
        })
    })
}
fn authorized_stage(state: &Value) -> Result<Option<i64>, StoreError> {
    let stage = match state.get("avatar_expansion_stage") {
        None => 0,
        Some(v) => match v.as_i64().filter(|v| (0..15).contains(v)) {
            Some(v) => v,
            None => return Ok(None),
        },
    };
    // Never promote a malformed/imported slot into a new entitlement.
    // The separately known historical effective-capacity reader stays
    // read-only; this debit accepts an explicit authorized prior stage,
    // or a base bag with no stored stage and no out-of-base row.
    if i64::from(crate::avatar_inventory::extra_slots(state)) != stage * 8 {
        return Ok(None);
    }
    if let Some(raw) = state.get("avatar_inventory") {
        let Some(raw) = raw.as_array() else {
            return Ok(None);
        };
        let bag = crate::avatar_inventory::read_bag(state);
        if raw.len() != bag.len()
            || raw.iter().any(|v| {
                v.as_array()
                    .is_none_or(|r| r.len() != 6 || r.iter().any(|n| n.as_i64().is_none()))
            })
            || bag.iter().map(|v| v.slot).collect::<BTreeSet<_>>().len() != bag.len()
            || bag.iter().any(|v| {
                !(0..=119 + stage * 8).contains(&i64::from(v.slot))
                    || v.count <= 0
                    || v.count > i64::from(i32::MAX)
                    || v.ability < 0
                    || v.ability >= 255
            })
        {
            return Ok(None);
        }
        let catalog = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
        if bag.iter().any(|v| catalog.avatar_slot(v.item).is_none()) {
            return Ok(None);
        }
    }
    Ok(Some(stage))
}
struct Plan {
    row: CharacterRecord,
    left: i64,
}
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    let Some(stage_target) = target(r.item) else {
        return Ok(None);
    };
    let mut state = row.state()?;
    let before = state.clone();
    let Some(stage) = authorized_stage(&state)? else {
        return Ok(None);
    };
    if row.level < 1 || stage_target != stage + 1 || r.code != 0 && i64::from(r.code) != r.item {
        return Ok(None);
    }
    let slot = i32::from(r.slot);
    if !((3..=8).contains(&slot)
        || (65..=96 + crate::tutorial_flags::expansion(&state)).contains(&slot))
        || protected(&state, slot)
        || crate::period_inventory::classify(r.item) != 0
        || crate::period_inventory::voucher_days(r.item) != 0
    {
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
    let Some(mut raw_rows) = raw
        .iter()
        .map(|v| {
            Some((
                i32::try_from(v[0].as_i64()?).ok()?,
                v[1].as_i64()?,
                v[2].as_i64()?,
            ))
        })
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(None);
    };
    raw_rows.sort_unstable();
    let mut effective = bag.clone();
    effective.sort_unstable();
    if raw_rows != effective {
        return Ok(None);
    }
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == slot && v.1 == r.item && (1..=i64::from(i32::MAX)).contains(&v.2))
    else {
        return Ok(None);
    };
    let left = bag[at].2 - 1;
    if left == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 = left;
    }
    state["avatar_expansion_stage"] = json!(stage_target);
    let Some(mut next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let checked = next.state()?;
    let mut a = crate::tutorial_flags::inventory(&checked, now);
    a.sort_unstable();
    bag.sort_unstable();
    if a != bag
        || crate::avatar_inventory::extra_slots(&checked) != 8 * stage_target as u16
        || checked
            .get("avatar_expansion_stage")
            .and_then(Value::as_i64)
            != Some(stage_target)
    {
        return Ok(None);
    }
    let (Some(old), Some(new)) = (before.as_object(), checked.as_object()) else {
        return Ok(None);
    };
    for key in old
        .keys()
        .chain(new.keys())
        .filter(|k| !matches!(k.as_str(), "inventory" | "avatar_expansion_stage"))
    {
        if old.get(key) != new.get(key) {
            return Ok(None);
        }
    }
    if crate::skill_switch_projection::prune_missing_on_commit(row, &checked, now)?
        .get("skill_switch_cn")
        != checked.get("skill_switch_cn")
    {
        return Ok(None);
    }
    next.state_json = crate::pet_artifact_moves::source_state(&checked)?;
    Ok(Some(Plan { row: next, left }))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn reject(r: Request) -> Outcome {
    let mut body = vec![0, 20, 0, 0];
    body.extend(r.instance.to_le_bytes());
    body.extend(r.code.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 44, body)],
    }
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
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| c.current && c.ordinary_town) else {
        return Ok(reject(r));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return Ok(reject(r));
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
        return Ok(reject(r));
    }
    let p = match plan(&runtime, r, c.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject(r)),
        Err(e) => return Err(e),
    };
    let mut next = crate::selection_switch::source_selected_physical(&snapshot, &p.row)
        .and_then(|v| crate::selection_switch::commit_projection(&snapshot, physical, &v, c.now))?;
    next.state_json = crate::pet_artifact_moves::source_state(&next.state()?)?;
    let mut ack = vec![1];
    ack.extend(r.slot.to_le_bytes());
    ack.push(0);
    ack.extend(r.instance.to_le_bytes());
    ack.extend(u32::try_from(r.item).map_err(|_| invalid())?.to_le_bytes());
    let state = p.row.state()?;
    let item = if p.left == 0 {
        i64::from(u32::MAX)
    } else {
        r.item
    };
    let packets = vec![
        packet(1, 44, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, i32::from(r.slot), item, p.left, 0)?,
        ),
        packet(0, 13, crate::avatar_inventory::bag_body(&p.row, c.now)?),
    ];
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => Ok(Outcome {
            prepared: Some(saved),
            packets,
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(reject(r))
        }
        Err(e) => Err(e),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn role(stage: i64, item: i64, qty: i64) -> CharacterRecord {
        CharacterRecord{id:1,account_id:"fixture".into(),slot:0,name:"fixture".into(),level:17,job:0,state_json:json!({"avatar_expansion_stage":stage,"inventory":[[65,item,qty]],"avatar_inventory":[[0,39000,3,101,1,1]],"gold":123,"cera":456,"equipment":[]}).to_string(),favorite_slot:0,other:Default::default()}
    }
    fn req(item: i64) -> Request {
        Request {
            slot: 65,
            instance: 123,
            code: item as u32,
            item,
        }
    }
    #[test]
    fn all_fifteen_real_old_stages_only_pay_owned_coupon() {
        for stage in 0..15 {
            let item = FIRST + stage;
            let r = role(stage, item, 2);
            let p = plan(&r, req(item), 1790000000).unwrap().unwrap();
            let state = p.row.state().unwrap();
            assert_eq!(p.left, 1);
            assert_eq!(
                crate::avatar_inventory::extra_slots(&state),
                (stage as u16 + 1) * 8
            );
            assert_eq!(
                state["avatar_inventory"],
                r.state().unwrap()["avatar_inventory"]
            );
            assert_eq!(state["inventory"], json!([[65, item, 1]]));
            assert!(plan(&p.row, req(item), 1790000000).unwrap().is_none());
        }
    }
    #[test]
    fn wrong_stage_lock_missing_and_unknown_coupon_stay_closed() {
        let r = role(0, FIRST, 1);
        assert!(plan(&r, req(FIRST + 1), 1790000000).unwrap().is_none());
        assert!(plan(&r, req(LAST + 1), 1790000000).unwrap().is_none());
        let mut invalid = r.clone();
        let mut state = r.state().unwrap();
        state["sort_lock"] = json!({"65":true});
        invalid.state_json = state.to_string();
        assert!(plan(&invalid, req(FIRST), 1790000000).unwrap().is_none());
        state.as_object_mut().unwrap().remove("sort_lock");
        state["inventory"] = json!([]);
        invalid.state_json = state.to_string();
        assert!(plan(&invalid, req(FIRST), 1790000000).unwrap().is_none());
        assert_eq!(r.state().unwrap()["gold"], 123);
    }
}
