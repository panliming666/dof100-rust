//! Original, deterministic hatch of an existing selected-role egg.
//! Unresolved eggs, unknown products, other containers and malformed state
//! are not accepted by this transaction.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rule {
    output: u32,
    start: u8,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    thresholds: Vec<u32>,
    eggs: BTreeMap<u32, Option<Rule>>,
}
impl Catalog {
    fn pinned() -> Result<&'static Self, StoreError> {
        static C: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        C.get_or_init(|| {
            let c: Self =
                serde_json::from_slice(include_bytes!("../resources/native-entry/pet-hatch.json"))
                    .map_err(|_| invalid())?;
            if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || c.thresholds.len() != 55
                || c.thresholds.windows(2).any(|v| v[0] >= v[1])
                || c.eggs.len() != 568
                || c.eggs.values().filter(|v| v.is_some()).count() != 553
                || c.eggs
                    .values()
                    .flatten()
                    .any(|r| r.output == 0 || r.start == 0 || c.eggs.contains_key(&r.output))
            {
                return Err(invalid());
            }
            Ok(c)
        })
        .as_ref()
        .map_err(|e| *e)
    }
    fn floor(&self, level: u8) -> u32 {
        if level <= 1 {
            0
        } else {
            self.thresholds[(usize::from(level) - 2).min(self.thresholds.len() - 1)]
        }
    }
}

/// The new dedicated C102 entry uses the same original resolved egg map.
/// Unresolved templates remain absent; this helper grants no new hatch rule.
pub(crate) fn resolved_form(item: u32, level: u8) -> Result<Option<(u32, u8, u32)>, StoreError> {
    let catalog = Catalog::pinned()?;
    let Some(rule) = catalog.eggs.get(&item).and_then(Option::as_ref) else {
        return Ok(None);
    };
    let level = level.max(rule.start);
    Ok(Some((rule.output, level, catalog.floor(level))))
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!("../resources/native-entry/pet-hatch.json"))
        .map_err(|_| invalid())
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
    code: u32,
}
pub(crate) fn parse(body: &[u8]) -> Result<Option<Request>, StoreError> {
    if body.len() < 15 || body[2] != 7 {
        return Ok(None);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().map_err(|_| invalid())?);
    let code = u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?);
    if slot >= 160 && !Catalog::pinned()?.eggs.contains_key(&code) {
        return Ok(None);
    }
    Ok(Some(Request {
        slot,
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
fn plan(row: &CharacterRecord, r: Request) -> Result<Option<CharacterRecord>, StoreError> {
    if r.slot >= 160 || r.code == 0 {
        return Ok(None);
    }
    let c = Catalog::pinned()?;
    let Some(rule) = c.eggs.get(&r.code).and_then(Option::as_ref) else {
        return Ok(None);
    };
    let pets = crate::pet_inventory::read_pets(row)?;
    if !valid_inventory(&pets) {
        return Ok(None);
    }
    let Some(pet) = pets
        .iter()
        .find(|p| p.slot == i32::from(r.slot) && p.item == r.code)
    else {
        return Ok(None);
    };
    let mut state = row.state()?;
    let Some(raw) = state
        .get_mut("pet_inventory")
        .and_then(Value::as_array_mut)
        .and_then(|rows| {
            rows.iter_mut()
                .find(|v| v.get("Slot").and_then(Value::as_i64) == Some(i64::from(r.slot)))
        })
    else {
        return Ok(None);
    };
    let Some(fields) = raw.as_object() else {
        return Ok(None);
    };
    if fields.keys().any(|k| {
        !matches!(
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
    }) {
        return Ok(None);
    }
    let level = pet.level.max(rule.start);
    let exp = pet.exp.max(c.floor(level));
    raw["Item"] = json!(rule.output);
    raw["Level"] = json!(level);
    raw["Exp"] = json!(exp);
    let mut next = row.clone();
    next.state_json = state.to_string();
    let new = crate::pet_inventory::read_pets(&next)?;
    if !valid_inventory(&new)
        || new.len() != pets.len()
        || new
            .iter()
            .find(|p| p.slot == i32::from(r.slot))
            .is_none_or(|p| {
                p.item != rule.output
                    || p.serial != pet.serial
                    || p.level != level
                    || p.exp != exp
                    || p.name != pet.name
                    || p.satiety != pet.satiety
                    || p.enchant_card != pet.enchant_card
                    || p.enchant_stage != pet.enchant_stage
            })
        || crate::pet_inventory::pet_details_body(&new).is_err()
        || bag_delta(&new, r.slot).is_err()
    {
        return Ok(None);
    }
    Ok(Some(next))
}
fn bag_delta(pets: &[crate::pet_inventory::PetItem], slot: u16) -> Result<Vec<u8>, StoreError> {
    let bag = crate::pet_inventory::pet_bag_body(pets)?;
    let mut rows = bag
        .get(3..)
        .ok_or_else(invalid)?
        .chunks_exact(153)
        .filter(|v| v[..2] == slot.to_le_bytes());
    let row = rows.next().ok_or_else(invalid)?;
    if rows.next().is_some() {
        return Err(invalid());
    }
    let mut body = vec![7, 1, 0];
    body.extend(row);
    Ok(body)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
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
    r: Request,
    body: &[u8],
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        packets: vec![packet(1, 44, crate::pet_rename::item_use_rejection(body))],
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
    let Some(plan) = plan(&row, r)? else {
        return Ok(reject());
    };
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &plan).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now)
        })?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    // Native C44 instance is an echo field; the authoritative selected slot,
    // original template and snapshot revision determine the actual owned egg.
    let mut ack = vec![1];
    ack.extend(r.slot.to_le_bytes());
    ack.push(7);
    ack.extend(r.instance.to_le_bytes());
    ack.extend(r.code.to_le_bytes());
    let pets = crate::pet_inventory::read_pets(&saved.character)?;
    let mut packets = vec![
        packet(1, 44, ack),
        packet(0, 105, crate::pet_inventory::pet_details_body(&pets)?),
        packet(0, 14, bag_delta(&pets, r.slot)?),
    ];
    crate::mailbox_commands::activity(&mut packets, "宠物蛋已孵化，请在宠物栏原位置查看。", true)?;
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unresolved_and_unrecognized_eggs_do_not_transform() {
        for raw in [
            json!({"Slot":0,"Item":63157,"Serial":42}),
            json!({"Slot":0,"Item":4294967294u32,"Serial":42}),
            json!({"Slot":0,"Item":63006,"Serial":42,"Locked":true}),
        ] {
            let code = raw["Item"].as_u64().unwrap() as u32;
            let row = CharacterRecord {
                id: 1,
                account_id: "owner".into(),
                slot: 0,
                name: "Pet".into(),
                level: 80,
                job: 0,
                state_json: json!({"pet_inventory":[raw]}).to_string(),
                favorite_slot: 0,
                other: BTreeMap::new(),
            };
            assert!(
                plan(
                    &row,
                    Request {
                        slot: 0,
                        instance: 42,
                        code
                    }
                )
                .unwrap()
                .is_none()
            );
        }
    }
}
