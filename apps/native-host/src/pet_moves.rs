//! Ordinary existing native pet copies only. Pet artifacts/food and hatching
//! deliberately remain separate operations. The recorded serial is never replaced.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    pets: BTreeMap<u32, bool>,
    jades: BTreeSet<u32>,
}
impl Catalog {
    fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let c: Self =
                serde_json::from_slice(include_bytes!("../resources/native-entry/pet-moves.json"))
                    .map_err(|_| invalid())?;
            if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || c.pets.len() != 1999
                || c.pets.values().filter(|&&egg| egg).count() != 568
                || c.jades.len() != 26
            {
                return Err(invalid());
            }
            Ok(c)
        })
        .as_ref()
        .map_err(|e| *e)
    }
}
/// Existing native adult identity for the independent food transaction.
pub(crate) fn known_adult(item: u32) -> Result<bool, StoreError> {
    Ok(Catalog::pinned()?.pets.get(&item) == Some(&false))
}
#[cfg(test)]
pub(crate) fn metadata()
-> Result<(&'static BTreeMap<u32, bool>, &'static BTreeSet<u32>), StoreError> {
    let data = Catalog::pinned()?;
    Ok((&data.pets, &data.jades))
}
#[derive(Clone)]
struct CopyRow {
    slot: i32,
    item: u32,
    serial: u32,
    raw: Value,
}
fn creature(slot: i32) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}
fn read(state: &Value) -> Result<Vec<CopyRow>, StoreError> {
    let Some(v) = state.get("pet_inventory").filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let rows = v.as_array().ok_or_else(invalid)?;
    rows.iter()
        .map(|v| {
            let slot = v
                .get("Slot")
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(invalid)?;
            let item = v
                .get("Item")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or_else(invalid)?;
            let serial = v
                .get("Serial")
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .filter(|&n| n > 0)
                .ok_or_else(invalid)?;
            Ok(CopyRow {
                slot,
                item,
                serial,
                raw: v.clone(),
            })
        })
        .collect()
}
fn valid(rows: &[CopyRow]) -> bool {
    rows.len() <= 277
        && rows
            .iter()
            .all(|v| matches!(v.slot,0..=271|1000|1001|1027..=1029))
        && rows.iter().map(|v| v.slot).collect::<BTreeSet<_>>().len() == rows.len()
        && rows
            .iter()
            .filter(|v| creature(v.slot))
            .map(|v| v.serial)
            .collect::<BTreeSet<_>>()
            .len()
            == rows.iter().filter(|v| creature(v.slot)).count()
}
fn known_copy(row: &CopyRow, cat: &Catalog) -> bool {
    // This path knows the original PetItem record only. Do not move an instance
    // whose additional fields could represent a different lock or expiry policy.
    cat.pets.contains_key(&row.item)
        && row.raw.as_object().is_some_and(|v| {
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
fn at(rows: &[CopyRow], slot: i32) -> Option<&CopyRow> {
    rows.iter().find(|v| v.slot == slot)
}
fn take(rows: &mut Vec<CopyRow>, slot: i32) -> Option<CopyRow> {
    rows.iter()
        .position(|v| v.slot == slot)
        .map(|i| rows.remove(i))
}
fn move_to(mut row: CopyRow, slot: i32) -> CopyRow {
    row.slot = slot;
    row.raw["Slot"] = serde_json::json!(slot);
    row
}
fn matches(code: u32, row: Option<&CopyRow>) -> bool {
    (if code == u32::MAX { 0 } else { code }) == row.map_or(0, |r| r.item)
}
fn wire_slot(slot: i32) -> (u8, u16) {
    match slot {
        1000 => (3, 26),
        1001 => (3, 33),
        _ => (7, slot as u16),
    }
}
fn internal(list: u8, slot: u16) -> i32 {
    if list == 3 {
        if slot == 33 { 1001 } else { 1000 }
    } else {
        slot.into()
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    from: u8,
    source: u16,
    first: u32,
    to: u8,
    target: u16,
    second: u32,
    count: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 28 {
        return None;
    }
    let (from, to) = (body[0], body[11]);
    let source = u16::from_le_bytes(body[1..3].try_into().ok()?);
    let target = u16::from_le_bytes(body[12..14].try_into().ok()?);
    let route = match (from, to) {
        (7, 7) => source < 160 && (target < 160 || target == u16::MAX),
        (7, 3) => source < 160 && matches!(target, 26 | 33 | u16::MAX),
        (3, 7) => matches!(source, 26 | 33) && (target < 160 || target == u16::MAX),
        _ => false,
    };
    if !route {
        return None;
    }
    Some(Request {
        from,
        source,
        first: u32::from_le_bytes(body[3..7].try_into().ok()?),
        to,
        target,
        second: u32::from_le_bytes(body[14..18].try_into().ok()?),
        count: u32::from_le_bytes(body[7..11].try_into().ok()?),
    })
}
struct Plan {
    row: CharacterRecord,
    destination: u16,
}
fn plan(row: &CharacterRecord, r: Request) -> Result<Option<Plan>, StoreError> {
    if r.count > 1 {
        return Ok(None);
    }
    let mut state = row.state()?;
    if (r.from == 3 && r.source == 33 || r.to == 3 && r.target == 33)
        && state
            .get("ex_equip_slot_stat")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            & 32
            == 0
    {
        return Ok(None);
    }
    let cat = Catalog::pinned()?;
    if crate::pet_inventory::read_pets(row).is_err() {
        return Ok(None);
    }
    let mut rows = read(&state)?;
    if !valid(&rows) {
        return Ok(None);
    }
    let origin = internal(r.from, r.source);
    let mut target = internal(r.to, r.target);
    if target == i32::from(u16::MAX) {
        let Some(slot) = (0..160).find(|s| at(&rows, *s).is_none()) else {
            return Ok(None);
        };
        target = slot;
    }
    if origin == target || !creature(origin) || !creature(target) {
        return Ok(None);
    }
    let incoming = at(&rows, origin);
    let outgoing = at(&rows, target);
    if incoming.is_none() && outgoing.is_none()
        || !matches(r.first, incoming)
        || r.target != u16::MAX && !matches(r.second, outgoing)
        || incoming.is_some_and(|v| !known_copy(v, cat))
        || outgoing.is_some_and(|v| !known_copy(v, cat))
    {
        return Ok(None);
    }
    if r.to == 3 && incoming.is_some_and(|v| cat.pets.get(&v.item) == Some(&true))
        || r.from == 3 && outgoing.is_some_and(|v| cat.pets.get(&v.item) == Some(&true))
    {
        return Ok(None);
    }
    let before = rows
        .iter()
        .map(|v| (v.slot, v.raw.clone()))
        .collect::<BTreeMap<_, _>>();
    let incoming = take(&mut rows, origin);
    let outgoing = take(&mut rows, target);
    if let Some(v) = outgoing {
        rows.push(move_to(v, origin))
    }
    if let Some(v) = incoming {
        rows.push(move_to(v, target))
    }
    if !valid(&rows) || rows.len() != before.len() {
        return Ok(None);
    }
    for v in &rows {
        let old_slot = if v.slot == origin {
            target
        } else if v.slot == target {
            origin
        } else {
            v.slot
        };
        let Some(mut expected) = before.get(&old_slot).cloned() else {
            return Ok(None);
        };
        expected["Slot"] = serde_json::json!(v.slot);
        if expected != v.raw {
            return Ok(None);
        }
    }
    state["pet_inventory"] = Value::Array(rows.into_iter().map(|v| v.raw).collect());
    let (from, first) = wire_slot(origin);
    let (to, second) = wire_slot(target);
    crate::skill_switch_projection::relocate_pet_refs(&mut state, row, from, first, to, second)?;
    let mut next = row.clone();
    next.state_json = state.to_string();
    let pets = crate::pet_inventory::read_pets(&next)?;
    if crate::pet_inventory::pet_details_body(&pets).is_err()
        || crate::pet_inventory::pet_bag_body(&pets).is_err()
    {
        return Ok(None);
    }
    Ok(Some(Plan {
        row: next,
        destination: if r.to == 3 { second } else { target as u16 },
    }))
}
/// Existing serial-bound quest references only; never grant or advance a task.
pub(crate) fn validate_pet_quest_serial(state: &Value) -> Result<(), StoreError> {
    let Some(value) = state.get("pet_quest_serial").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    for (key, serial) in value.as_object().ok_or_else(invalid)? {
        let quest = key.parse::<u32>().map_err(|_| invalid())?;
        if quest.to_string() != *key
            || !matches!(
                quest,
                2102 | 2104
                    | 2105
                    | 2108
                    | 2109
                    | 2110
                    | 2111
                    | 2112
                    | 20624
                    | 20625
                    | 20626
                    | 20627
                    | 20628
            )
            || serial
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .is_none_or(|id| id == 0)
        {
            return Err(invalid());
        }
    }
    Ok(())
}
/// C4 and pet C19 resend list 47. Project only existing known raw153 rows;
/// never create, normalize the saved copy or modify jade state.
pub(crate) fn existing_jades(state: &Value) -> Result<Vec<u8>, StoreError> {
    let mut body = vec![47, 0, 0];
    let Some(values) = state.get("jade_inventory").filter(|v| !v.is_null()) else {
        return Ok(body);
    };
    let catalog = Catalog::pinned()?;
    let mut rows = BTreeMap::new();
    for value in values.as_array().ok_or_else(invalid)? {
        let fields = value.as_object().ok_or_else(invalid)?;
        if fields.len() != 3
            || fields
                .keys()
                .any(|key| !matches!(key.as_str(), "Slot" | "ItemId" | "Raw"))
        {
            return Err(invalid());
        }
        let slot = value
            .get("Slot")
            .and_then(Value::as_u64)
            .and_then(|n| u16::try_from(n).ok())
            .filter(|n| *n <= 208)
            .ok_or_else(invalid)?;
        let item = value
            .get("ItemId")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| catalog.jades.contains(n))
            .ok_or_else(invalid)?;
        let mut raw = STANDARD
            .decode(
                value
                    .get("Raw")
                    .and_then(Value::as_str)
                    .ok_or_else(invalid)?,
            )
            .map_err(|_| invalid())?;
        if raw.len() != 153 || raw[2..6] != item.to_le_bytes() {
            return Err(invalid());
        }
        raw[..2].copy_from_slice(&slot.to_le_bytes());
        if rows.insert(slot, raw).is_some() {
            return Err(invalid());
        }
    }
    body[1..3].copy_from_slice(&(rows.len() as u16).to_le_bytes());
    for raw in rows.into_values() {
        body.extend(raw)
    }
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
    pub(crate) guild: (u32, u32),
    pub(crate) environment: &'a crate::quests::QuestEnvironment<'a>,
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
    pub(crate) worn: bool,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    r: Request,
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let reject = || {
        let mut body = vec![0, 2, 0, r.from, r.to];
        body.extend(r.first.to_le_bytes());
        Outcome {
            prepared: None,
            packets: vec![packet(1, 19, body)],
            worn: false,
        }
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
    let jade = match existing_jades(&plan.row.state()?) {
        Ok(body) => body,
        Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now),
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    let row = &saved.character;
    let mut ack = vec![1, r.from];
    ack.extend(r.source.to_le_bytes());
    ack.extend(r.count.to_le_bytes());
    ack.push(r.to);
    ack.extend(plan.destination.to_le_bytes());
    let mut packets = vec![packet(1, 19, ack)];
    let pets = crate::pet_inventory::read_pets(row)?;
    packets.push(packet(
        0,
        105,
        crate::pet_inventory::pet_details_body(&pets)?,
    ));
    packets.push(packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?));
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, c.now)?;
    packets.push(packet(0, 13, worn));
    packets.push(packet(0, 14, weapon));
    packets.push(packet(0, 13, jade));
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&saved.snapshot, c.now)?;
    let premium =
        crate::premium_state::PremiumView::read(&saved.snapshot.globals, &row.account_id)?;
    let facts = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(c.now),
        speech_standing: crate::social_state::standing(
            &saved.snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: c.guild.0,
        guild_group: c.guild.1,
    };
    packets.push(packet(
        0,
        2,
        crate::entry_actor::scene_actor(row, &facts, c.now)?,
    ));
    packets.push(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(row, &facts, true, c.now)?,
    ));
    let worn = r.from == 3 || r.to == 3;
    if worn {
        let runtime = crate::inventory::runtime_row(&saved.snapshot, row, c.now)?;
        let quests = crate::quests::NativeQuestCatalog::pinned()?;
        packets.push(packet(
            0,
            561,
            crate::quest_progress::NativeQuestProgressView::new(
                &runtime,
                quests,
                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                c.now,
            )?
            .active561()?,
        ));
        packets.push(packet(
            0,
            21,
            quests
                .entry_view(&runtime, c.environment)?
                .available_quest21()
                .to_vec(),
        ));
    }
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        worn,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_or_unrecognized_owned_copy_is_not_moved() {
        assert!(
            validate_pet_quest_serial(&serde_json::json!({"pet_quest_serial":{"2102":1001}}))
                .is_ok()
        );
        assert!(
            validate_pet_quest_serial(&serde_json::json!({"pet_quest_serial":{"999":1001}}))
                .is_err()
        );
        assert!(
            validate_pet_quest_serial(&serde_json::json!({"pet_quest_serial":{"2102":0}})).is_err()
        );
        for raw in [
            serde_json::json!({"Slot":0,"Item":4294967294u32,"Serial":42}),
            serde_json::json!({"Slot":0,"Item":63001,"Serial":42,"Locked":true}),
            serde_json::json!({"Slot":0,"Item":63001,"Serial":42,"Expiry":1}),
        ] {
            let item = raw["Item"].as_u64().unwrap() as u32;
            let row = CharacterRecord {
                id: 1,
                account_id: "owner".into(),
                slot: 0,
                name: "Pet".into(),
                level: 80,
                job: 0,
                state_json: serde_json::json!({"pet_inventory":[raw]}).to_string(),
                favorite_slot: 0,
                other: BTreeMap::new(),
            };
            let request = Request {
                from: 7,
                source: 0,
                first: item,
                to: 7,
                target: 1,
                second: 0,
                count: 1,
            };
            assert!(plan(&row, request).unwrap().is_none());
        }
    }
}
