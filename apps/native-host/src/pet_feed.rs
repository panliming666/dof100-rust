//! Existing native creature food (24), no new items. One current main pet,
//! one actual supply, and the original shared ten-second supply cooldown.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    list: u8,
    instance: u32,
    code: u32,
}
pub(crate) fn parse(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
) -> Result<Option<Request>, StoreError> {
    if body.len() < 15 || !matches!(body[2], 0 | 7) {
        return Ok(None);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().map_err(|_| invalid())?);
    let list = body[2];
    let code = u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?);
    let actual = selected.is_some_and(|row| {
        if list == 7 {
            crate::pet_inventory::read_pets(row).is_ok_and(|pets| {
                pets.iter()
                    .any(|p| p.slot == i32::from(slot) && p.item == 24)
            })
        } else {
            row.state().is_ok_and(|state| {
                crate::tutorial_flags::inventory(&state, now)
                    .iter()
                    .any(|p| p.0 == i32::from(slot) && p.1 == 24)
            })
        }
    });
    if code != 24 && !actual {
        return Ok(None);
    }
    Ok(Some(Request {
        slot,
        list,
        instance: u32::from_le_bytes(body[3..7].try_into().map_err(|_| invalid())?),
        code,
    }))
}
fn creature(slot: i32) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}
fn valid_inventory(pets: &[crate::pet_inventory::PetItem]) -> bool {
    pets.len() <= 277
        && pets
            .iter()
            .all(|p| p.serial > 0 && p.item > 0 && matches!(p.slot,0..=271|1000|1001|1027..=1029))
        && pets.iter().map(|p| p.slot).collect::<BTreeSet<_>>().len() == pets.len()
        && pets
            .iter()
            .filter(|p| creature(p.slot))
            .map(|p| p.serial)
            .collect::<BTreeSet<_>>()
            .len()
            == pets.iter().filter(|p| creature(p.slot)).count()
}
fn known_record(raw: &Value) -> bool {
    raw.as_object().is_some_and(|v| {
        v.keys().all(|k| {
            matches!(
                k.as_str(),
                "Slot"
                    | "Item"
                    | "Serial"
                    | "Name"
                    | "Level"
                    | "Exp"
                    | "Satiety"
                    | "EnchantCard"
                    | "EnchantStage"
                    | "ExpHundredths"
            )
        })
    })
}
struct Plan {
    row: CharacterRecord,
    serial: u32,
    satiety: u8,
    remaining: Option<i64>,
}
fn plan(row: &CharacterRecord, r: Request, now_ms: i64) -> Result<Option<Plan>, StoreError> {
    if !matches!(r.code, 0 | 24) {
        return Ok(None);
    }
    let pets = crate::pet_inventory::read_pets(row)?;
    if !valid_inventory(&pets) {
        return Ok(None);
    }
    let Some(main) = pets.iter().find(|p| p.slot == 1000) else {
        return Ok(None);
    };
    if !crate::pet_moves::known_adult(main.item)? || main.level < 1 || main.satiety >= 100 {
        return Ok(None);
    }
    let mut state = row.state()?;
    let prior = state.clone();
    if let Some(value) = state.get("pet_supply_until").filter(|v| !v.is_null()) {
        let Some(times) = value.as_object() else {
            return Ok(None);
        };
        if times
            .get("24")
            .filter(|v| !v.is_null())
            .is_some_and(|v| v.as_i64().is_none_or(|n| n > now_ms))
        {
            return Ok(None);
        }
    }
    let Some(raw) = state.get_mut("pet_inventory").and_then(Value::as_array_mut) else {
        return Ok(None);
    };
    let Some(at) = raw
        .iter()
        .position(|p| p.get("Slot").and_then(Value::as_i64) == Some(1000))
    else {
        return Ok(None);
    };
    if !known_record(&raw[at]) {
        return Ok(None);
    }
    let satiety = (u16::from(main.satiety) + 30).min(100) as u8;
    raw[at]["Satiety"] = json!(satiety);
    let mut main_bag = None;
    let mut remaining = None;
    if r.list == 7 && (216..=271).contains(&r.slot) {
        let Some(source) = pets
            .iter()
            .find(|p| p.slot == i32::from(r.slot) && p.item == 24 && p.serial > 0)
        else {
            return Ok(None);
        };
        let Some(index) = raw
            .iter()
            .position(|p| p.get("Slot").and_then(Value::as_i64) == Some(i64::from(r.slot)))
        else {
            return Ok(None);
        };
        if !known_record(&raw[index]) {
            return Ok(None);
        }
        if source.serial == 1 {
            raw.remove(index);
        } else {
            raw[index]["Serial"] = json!(source.serial - 1);
        }
    } else if r.list == 0 {
        let slot = i32::from(r.slot);
        if !((3..=8).contains(&slot)
            || (65..=96 + crate::tutorial_flags::expansion(&state)).contains(&slot))
            || crate::tutorial_flags::locked(&state, slot)
        {
            return Ok(None);
        }
        let mut bag = crate::tutorial_flags::inventory(&state, now_ms / 1000);
        if bag.iter().filter(|p| p.0 == slot).count() != 1 {
            return Ok(None);
        }
        let Some(index) = bag.iter().position(|p| p.0 == slot && p.1 == 24 && p.2 > 0) else {
            return Ok(None);
        };
        let next = bag[index].2 - 1;
        if next == 0 {
            bag.remove(index);
            if !crate::tutorial_flags::clear_position(
                &mut state,
                &prior,
                slot,
                false,
                now_ms / 1000,
            ) {
                return Ok(None);
            }
        } else {
            bag[index].2 = next;
        }
        remaining = Some(next);
        main_bag = Some(bag);
    } else {
        return Ok(None);
    }
    if state.get("pet_supply_until").is_none_or(Value::is_null) {
        state["pet_supply_until"] = json!({});
    }
    state["pet_supply_until"]["24"] = json!(now_ms.checked_add(10000).ok_or_else(invalid)?);
    let next = if let Some(bag) = main_bag {
        let Some(next) =
            crate::tutorial_flags::write_received_untimed(row, state, &bag, now_ms / 1000, |_| {
                None
            })?
        else {
            return Ok(None);
        };
        next
    } else {
        let mut next = row.clone();
        next.state_json = state.to_string();
        next
    };
    let new = crate::pet_inventory::read_pets(&next)?;
    if !valid_inventory(&new)
        || new.iter().find(|p| p.slot == 1000).is_none_or(|p| {
            p.serial != main.serial
                || p.item != main.item
                || p.level != main.level
                || p.exp != main.exp
                || p.name != main.name
                || p.enchant_card != main.enchant_card
                || p.enchant_stage != main.enchant_stage
                || p.satiety != satiety
        })
        || crate::pet_inventory::pet_details_body(&new).is_err()
        || crate::pet_inventory::pet_bag_body(&new).is_err()
    {
        return Ok(None);
    }
    Ok(Some(Plan {
        row: next,
        serial: main.serial,
        satiety,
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
pub(crate) struct Context {
    pub(crate) current: bool,
    pub(crate) legal_phase: bool,
    pub(crate) now_ms: i64,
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
    body: &[u8],
    c: Context,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        packets: vec![packet(1, 44, crate::pet_rename::item_use_rejection(body))],
    };
    let Some(selected) = selected.filter(|_| c.current && c.legal_phase) else {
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
    let plan = match plan(&row, r, c.now_ms) {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let now = c.now_ms / 1000;
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, now),
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    let mut ack = vec![1];
    ack.extend(r.slot.to_le_bytes());
    ack.push(r.list);
    ack.extend(r.instance.to_le_bytes());
    ack.extend(24u32.to_le_bytes());
    let mut packets = vec![packet(1, 44, ack)];
    let row = &saved.character;
    if let Some(remaining) = plan.remaining {
        let item = if remaining == 0 {
            i64::from(u32::MAX)
        } else {
            24
        };
        let max =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(
                &row.state()?,
                i32::from(r.slot),
                item,
                remaining,
                max,
            )?,
        ));
    }
    let pets = crate::pet_inventory::read_pets(row)?;
    packets.push(packet(
        0,
        105,
        crate::pet_inventory::pet_details_body(&pets)?,
    ));
    packets.push(packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?));
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?;
    packets.push(packet(0, 13, worn));
    packets.push(packet(0, 14, weapon));
    let mut satiety = plan.serial.to_le_bytes().to_vec();
    satiety.extend(u32::from(plan.satiety).to_le_bytes());
    packets.push(packet(0, 103, satiety));
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_egg_full_or_bad_cooldown_never_spends_food() {
        for (item, satiety, until) in [
            (4294967294u32, 50, json!(null)),
            (63006, 50, json!(null)),
            (63001, 100, json!(null)),
            (63001, 50, json!({"24":"invalid"})),
        ] {
            let row=CharacterRecord{id:1,account_id:"owner".into(),slot:0,name:"Pet".into(),level:80,job:0,
                state_json:json!({"pet_inventory":[{"Slot":1000,"Item":item,"Serial":1,"Satiety":satiety},{"Slot":216,"Item":24,"Serial":1}],"pet_supply_until":until}).to_string(),
                favorite_slot:0,other:Default::default()};
            assert!(
                plan(
                    &row,
                    Request {
                        slot: 216,
                        list: 7,
                        instance: 1,
                        code: 24
                    },
                    1000
                )
                .unwrap()
                .is_none()
            );
        }
    }
}
