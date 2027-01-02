//! C1810 APC loading: real eligible roster, live display skills and the N1382
//! subset of Mode1 equipment. Runtime publication follows complete encoding.
use crate::{
    avatar_inventory,
    craft::{CraftState, NativeCraftView, growth_expired},
    elite_deployment::{EliteParty, career_key, eligible_key, visible_parties},
    inventory::apply_seal,
    premium_reconcile::ReconcileCatalog,
    premium_state::PremiumView,
    repair_catalog::max_durability,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::{
    native_encoded_name::{VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile},
    native_fixed_skill_display::first_awakening_skill,
};
use dof100_wire::NativeOriginalBaseStats;
use serde_json::Value;
use std::collections::BTreeMap;
const TEMPLATE: &[u8] = include_bytes!("../resources/native-entry/DungeonOp2_549.bin");
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Debug)]
pub struct EliteActorView {
    pub slot: usize,
    pub role: CharacterRecord,
    pub skills: BTreeMap<i32, (i32, i32)>,
}
fn grow(row: &CharacterRecord, state: &Value) -> Result<u8, StoreError> {
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or_else(invalid)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    Ok(grow)
}
fn display_skills(
    row: &CharacterRecord,
    globals: &Value,
    now: i64,
) -> Result<BTreeMap<i32, (i32, i32)>, StoreError> {
    let state = row.state()?;
    let grow = grow(row, &state)?;
    let mut skills = BTreeMap::new();
    for raw in state
        .get("skills")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(raw) = raw.as_array().filter(|v| v.len() == 3) else {
            continue;
        };
        let Some(cells) = raw
            .iter()
            .map(|v| v.as_i64().and_then(|v| i32::try_from(v).ok()))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if cells[0] > 0 && cells[1] >= 0 && cells[2] >= 0 {
            skills.insert(cells[0], (cells[1], cells[2]));
        }
    }
    if skills.is_empty() {
        for skill in ReconcileCatalog::pinned()?.initial(row.job, grow, i32::from(row.level))? {
            skills.insert(skill.id, (skill.rank, skill.slot));
        }
    }
    let level = i32::from(row.level).clamp(1, 100);
    if let Some(basic) = skills.get_mut(&174) {
        basic.0 = if basic.0 > 0 { level } else { 0 };
    }
    if let Some(awakening) = first_awakening_skill(row.job, grow)
        .unwrap_or(None)
        .map(i32::from)
        && let Some(first) = skills.get_mut(&awakening)
    {
        let contract = PremiumView::read(globals, &row.account_id)?.skill_contract(now);
        if first.0 > 0 && level >= 50 {
            first.0 = 1 + (level + if contract { 5 } else { 0 } - 50) / 5;
        }
    }
    Ok(skills)
}
pub fn elite_actors(
    snapshot: &NativeAccountSnapshot,
    owner: &CharacterRecord,
    party: &EliteParty,
    now: i64,
) -> Result<Vec<EliteActorView>, StoreError> {
    let mut roster = BTreeMap::new();
    for row in snapshot
        .characters
        .iter()
        .filter(|row| row.account_id == owner.account_id)
    {
        if eligible_key(row)?.is_some() && roster.insert(i32::from(row.id), row).is_some() {
            return Err(invalid());
        }
    }
    let mut actors = Vec::new();
    for (slot, member) in party
        .members
        .as_ref()
        .ok_or_else(invalid)?
        .iter()
        .enumerate()
    {
        let Some(member) = member else { continue };
        let Some(role) = roster.get(&member.character) else {
            continue;
        };
        if role.id == 0 || role.id == owner.id || career_key(role)? == career_key(owner)? {
            continue;
        }
        actors.push(EliteActorView {
            slot,
            role: (**role).clone(),
            skills: display_skills(role, &snapshot.globals, now)?,
        });
    }
    Ok(actors)
}
fn actor_slot(slot: i32) -> u8 {
    match slot {
        11 => 12,
        12 => 15,
        13 => 14,
        14 => 18,
        15 => 16,
        16 => 17,
        17 => 13,
        18 => 22,
        19 => 23,
        20 => 25,
        21 => 19,
        22 => 20,
        23 => 21,
        24 => 11,
        25 => 24,
        _ => slot as u8,
    }
}
fn equipment(state: &Value, now: i64) -> Result<Vec<(i32, u32)>, StoreError> {
    let mut rows = Vec::new();
    for raw in state
        .get("equipment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(raw) = raw.as_array() else { continue };
        let cells = raw.iter().filter_map(Value::as_i64).collect::<Vec<_>>();
        if cells.len() != 2 || !((0..=25).contains(&cells[0]) || cells[0] == 32) || cells[1] <= 0 {
            continue;
        }
        let slot = cells[0] as i32;
        if !growth_expired(state, 65536 + slot, cells[1], now) {
            rows.push((slot, cells[1] as u32));
        }
    }
    if rows.iter().any(|&(slot, _)| slot == 32) {
        let catalog = crate::medal_rune::MedalRuneCatalog::pinned()?;
        if rows
            .iter()
            .any(|&(slot, item)| slot == 32 && catalog.hidden(i64::from(item)))
        {
            rows.retain(|&(slot, _)| slot != 32);
        }
    }
    rows.sort_by_key(|i| i.0);
    Ok(rows)
}
fn durability(state: &Value) -> BTreeMap<i32, i32> {
    let mut result = BTreeMap::new();
    for (key, value) in state
        .get("durability")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let Ok(slot) = key.trim().parse::<i32>() else {
            continue;
        };
        if !value.is_number() {
            continue;
        }
        let Some(value) = value.as_i64().and_then(|v| i32::try_from(v).ok()) else {
            break;
        };
        if value >= 0 {
            result.insert(slot, value);
        }
    }
    result
}
// C# permits null reference-valued craft fields during deserialization. Only
// a matched gear Myth dereference fails; unused records and fusion source
// Myth/Gems do not contribute to this packet. Normalize those reference nulls
// in a temporary encoder view while preserving all typed-field validation.
fn nullable_craft(record: &mut Value) {
    let Some(record) = record.as_object_mut() else {
        return;
    };
    if record.get("Myth").is_some_and(Value::is_null) {
        record.insert("Myth".to_owned(), Value::String(String::new()));
    }
    if record.get("Gems").is_some_and(Value::is_null) {
        record.insert("Gems".to_owned(), Value::String(String::new()));
    }
    if let Some(fusion) = record.get_mut("Fusion").and_then(Value::as_object_mut) {
        if fusion.get("Options").is_some_and(Value::is_null) {
            fusion.insert("Options".to_owned(), Value::String(String::new()));
        }
        if let Some(source) = fusion.get_mut("Source") {
            nullable_craft(source);
        }
    }
}
fn craft_encoder_state(state: &Value, rows: &[(i32, u32)]) -> Result<Value, StoreError> {
    let mut view = state.clone();
    let Some(object) = view.as_object_mut() else {
        return Ok(view);
    };
    object.remove("medal_inventory");
    if let Some(records) = object
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    {
        let mut canonical = BTreeMap::<i32, (Option<Value>, bool)>::new();
        for (key, record) in records.iter() {
            let digits = key
                .strip_prefix('-')
                .or_else(|| key.strip_prefix('+'))
                .unwrap_or(key);
            if digits.is_empty() || !digits.bytes().all(|v| v.is_ascii_digit()) {
                return Err(invalid());
            }
            let key = key.parse::<i32>().map_err(|_| invalid())?;
            if record.is_null() {
                canonical.insert(key, (None, false));
                continue;
            }
            let myth_null = record.get("Myth").is_some_and(Value::is_null);
            let mut encoded = record.clone();
            nullable_craft(&mut encoded);
            // C# deserializes every occurrence before a later alias overwrites
            // it. Preserve type failures even for an ultimately unused record.
            let _: CraftState = serde_json::from_value(encoded.clone()).map_err(|_| invalid())?;
            canonical.insert(key, (Some(encoded), myth_null));
        }
        records.clear();
        for (key, (record, myth_null)) in canonical {
            let gears = rows
                .iter()
                .filter(|&&(slot, _)| {
                    !(0..=10).contains(&slot) && slot != 24 && 65536 + slot == key
                })
                .collect::<Vec<_>>();
            let Some(record) = record else {
                if !gears.is_empty() {
                    return Err(invalid());
                }
                continue;
            };
            if myth_null
                && gears.iter().any(|&&(_, item)| {
                    record.get("Item").map_or(Some(0), Value::as_i64) == Some(i64::from(item))
                })
            {
                return Err(invalid());
            }
            records.insert(key.to_string(), record);
        }
    }
    Ok(view)
}
fn equipment_rows(
    row: &CharacterRecord,
    state: &Value,
    rows: &[(i32, u32)],
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let avatars = avatar_inventory::read_worn(state);
    let craft = NativeCraftView::read(&craft_encoder_state(state, rows)?)?;
    let durability = durability(state);
    let mut body = vec![rows.len() as u8];
    for &(slot, item) in rows {
        if slot <= 10 || slot == 24 {
            let avatar = avatars.iter().find(|avatar| avatar.slot == slot);
            let (period, started, ability) = avatar.map_or((3, 0, 0), |avatar| {
                (avatar.period, avatar.started, avatar.ability)
            });
            // AvatarExpiry uses unchecked Int64 addition in the source.
            let end = started.wrapping_add(crate::avatar_inventory::duration(period));
            let mut record =
                avatar_inventory::actor_row(actor_slot(slot), item, 3, 0, ability, now)?;
            let link = crate::clone_visual::actor_link_offset();
            record[link..link + 4].copy_from_slice(&crate::clone_visual::detailed_link(
                row,
                u8::try_from(slot).map_err(|_| invalid())?,
                item,
            )?);
            if period != 3 {
                let value = if end <= now {
                    u32::MAX
                } else {
                    end.wrapping_sub(now).min(i64::from(i32::MAX)) as u32
                };
                record[5..9].copy_from_slice(&value.to_le_bytes());
                record[39..43].copy_from_slice(&(end as u32).to_le_bytes());
            }
            body.extend(record);
            continue;
        }
        let at = if slot == 15 {
            364
        } else if matches!(slot, 11 | 25) {
            134
        } else {
            249
        };
        let mut record = TEMPLATE[at..at + 115].to_vec();
        record[0] = actor_slot(slot);
        record[1..5].copy_from_slice(&item.to_le_bytes());
        let maximum = max_durability(item)?;
        let current = i64::from(
            durability
                .get(&(65536 + slot))
                .copied()
                .unwrap_or(i32::from(maximum)),
        );
        record[10..12]
            .copy_from_slice(&(current.clamp(0, i64::from(maximum)) as u16).to_le_bytes());
        if slot == 32 {
            record[61..69].fill(0);
            if let Some(bytes) = craft
                .states
                .get(&65568)
                .filter(|c| c.item == i64::from(item))
                .and_then(|c| crate::medal_rune::hex8(&c.gems))
            {
                record[61..69].copy_from_slice(&bytes);
            }
        }
        craft.apply_actor(&mut record, 65536 + slot, item)?;
        let mut attributes = [0; 143];
        let sealed = slot != 32
            && (apply_seal(&mut attributes, state, 65536 + slot)
                || apply_seal(&mut attributes, state, slot));
        if sealed {
            let count = attributes[61] as usize;
            let mut expanded = record[..38].to_vec();
            expanded.push(count as u8);
            for i in 0..count {
                expanded.extend([attributes[62 + i], attributes[65 + i], attributes[68 + i]]);
            }
            expanded.extend([0, 255]);
            expanded.extend(&record[39..]);
            craft.insert_emblems(&mut expanded, 65536 + slot);
            body.extend(expanded);
        } else {
            craft.insert_emblems(&mut record, 65536 + slot);
            body.extend(record);
        }
    }
    Ok(body)
}
/// Null is the source details-limit refusal; malformed admitted craft returns
/// the same source failure boundary to the command caller rather than a partial packet.
pub fn elite_characters_body(
    owner: u16,
    actors: &[EliteActorView],
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?;
    let mut body = vec![1];
    body.extend(owner.to_le_bytes());
    body.push(actors.len() as u8);
    for actor in actors {
        let row = &actor.role;
        let state = row.state()?;
        let grow = grow(row, &state)?;
        let name = codec.encode_text(&row.name).map_err(|_| invalid())?;
        let equipment = equipment(&state, now)?;
        let skills = actor
            .skills
            .iter()
            .filter(|(id, (level, _))| **id >= 0 && **id < 512 && *level > 0)
            .collect::<Vec<_>>();
        if name.is_empty() || name.len() > 30 || equipment.len() > 255 || skills.len() > 255 {
            return Ok(None);
        }
        body.push(actor.slot as u8);
        body.extend((name.len() as u32).to_le_bytes());
        body.extend(name);
        body.extend(row.id.to_le_bytes());
        body.extend([row.level, row.job, grow]);
        body.extend([0; 7]);
        let stats =
            NativeOriginalBaseStats::new(row.job, row.level, grow & 15).map_err(|_| invalid())?;
        body.extend(92_u32.to_le_bytes());
        body.extend(stats.body());
        body.extend([0; 14]);
        let slot_stat = state
            .get("ex_equip_slot_stat")
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(0);
        body.push(slot_stat as u8);
        body.extend(equipment_rows(row, &state, &equipment, now)?);
        body.extend([0; 8]);
        body.extend([skills.len() as u8, 0]);
        for (&id, &(rank, slot)) in skills {
            body.push(if (0..255).contains(&slot) {
                slot as u8
            } else {
                255
            });
            body.extend((id as u16).to_le_bytes());
            body.push(rank.clamp(1, 255) as u8);
        }
        body.extend([0; 41]);
    }
    Ok(Some(body))
}
pub struct EliteLoadContext<'a> {
    pub account: &'a str,
    pub current_player: bool,
    pub login_channel_type: i32,
    pub dark_ship: bool,
    pub elite_owner: i32,
}
pub struct EliteLoadPlan {
    pub elite_owner: i32,
    pub loaded: Option<EliteParty>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub fn plan_elite_load(
    snapshot: &NativeAccountSnapshot,
    owner: Option<&CharacterRecord>,
    body: &[u8],
    context: &EliteLoadContext<'_>,
    now: i64,
) -> Result<EliteLoadPlan, StoreError> {
    let mut plan = EliteLoadPlan {
        elite_owner: context.elite_owner,
        loaded: None,
        packets: Vec::new(),
    };
    let group = if body.len() == 2 {
        i32::from(u16::from_le_bytes([body[0], body[1]]))
    } else {
        0
    };
    let channel = match context.login_channel_type {
        71 if context.dark_ship => 1,
        74 => 1,
        68 | 73 | 78 => 2,
        _ => 0,
    };
    let Some(owner) = owner.filter(|owner| {
        context.current_player
            && owner.account_id == context.account
            && owner.account_id == snapshot.account.id
            && owner.id > 0
            && group != 0
            && group == channel
    }) else {
        plan.packets.push(packet(1, 1810, vec![0, 1, 0]));
        return Ok(plan);
    };
    let party = visible_parties(snapshot, now)?.remove(group as usize - 1);
    let actors = elite_actors(snapshot, owner, &party, now)?;
    let Some(details) = elite_characters_body(owner.id, &actors, now)? else {
        plan.packets.push(packet(1, 1810, vec![0, 1, 0]));
        return Ok(plan);
    };
    plan.packets.extend([
        packet(1, 1810, vec![1]),
        packet(0, 1382, details),
        packet(0, 1887, body.to_vec()),
    ]);
    plan.elite_owner = i32::from(owner.id);
    if !actors.is_empty() {
        let mut active = vec![None; 3];
        for actor in actors {
            active[actor.slot] = party
                .members
                .as_ref()
                .ok_or_else(invalid)?
                .get(actor.slot)
                .ok_or_else(invalid)?
                .clone();
        }
        plan.loaded = Some(EliteParty {
            group,
            members: Some(active),
        });
    }
    Ok(plan)
}

pub struct EliteSaveContext<'a> {
    pub load: EliteLoadContext<'a>,
    pub phase: &'a str,
    pub loaded: Option<&'a EliteParty>,
}
pub struct EliteSaveCommandPlan {
    pub globals: Value,
    pub changed: bool,
    pub saved: bool,
    pub elite_owner: i32,
    pub loaded: Option<EliteParty>,
    pub packets: Vec<EntryPacket>,
    /// Publish only to other same-account CurrentPlayer sessions whose
    /// AdventureOwner equals their selected ID and whose phase is Town.
    pub shared_notification: Option<Vec<u8>>,
}
/// Complete C1718 response ordering. The store update, if any, must commit
/// before the caller publishes either its own batch or the shared notification.
pub fn plan_elite_save_command(
    snapshot: &NativeAccountSnapshot,
    owner: Option<&CharacterRecord>,
    body: &[u8],
    context: &EliteSaveContext<'_>,
    now: i64,
) -> Result<EliteSaveCommandPlan, StoreError> {
    let mut plan = EliteSaveCommandPlan {
        globals: snapshot.globals.clone(),
        changed: false,
        saved: false,
        elite_owner: context.load.elite_owner,
        loaded: context.loaded.cloned(),
        packets: Vec::new(),
        shared_notification: None,
    };
    let Some(owner) = owner.filter(|owner| {
        context.load.current_player
            && owner.account_id == context.load.account
            && owner.account_id == snapshot.account.id
    }) else {
        return Ok(plan);
    };
    let party = crate::elite_deployment::read_elite_party(body);
    if context.phase == "Town"
        && let Some(party) = &party
    {
        let edited = crate::elite_deployment::plan_elite_edit(snapshot, owner, party, now)?;
        plan.globals = edited.globals;
        plan.saved = edited.saved;
        plan.changed = edited.changed;
        if plan.saved
            && plan
                .loaded
                .as_ref()
                .is_some_and(|loaded| loaded.group == party.group)
        {
            plan.loaded = None;
        }
    }
    let projected = NativeAccountSnapshot {
        revision: snapshot.revision,
        account: snapshot.account.clone(),
        characters: snapshot.characters.clone(),
        globals: plan.globals.clone(),
    };
    let notification = crate::elite_deployment::elite1762_body(&projected, now)?;
    plan.packets.push(packet(0, 1762, notification.clone()));
    if !plan.saved {
        return Ok(plan);
    }
    let party = party.ok_or_else(invalid)?;
    if party.group == 2 && matches!(context.load.login_channel_type, 68 | 78) {
        let loaded = plan_elite_load(&projected, Some(owner), &[2, 0], &context.load, now)?;
        plan.elite_owner = loaded.elite_owner;
        plan.loaded = loaded.loaded;
        plan.packets.extend(loaded.packets);
    }
    plan.shared_notification = Some(notification);
    Ok(plan)
}

/// Selection/town refresh uses only the source ownership guard. It intentionally
/// accepts an otherwise offline or non-Town session, then clears its old APC load.
pub fn plan_elite_refresh(
    snapshot: &NativeAccountSnapshot,
    owner: Option<&CharacterRecord>,
    account: &str,
    elite_owner: i32,
    loaded: Option<&EliteParty>,
    now: i64,
) -> Result<EliteLoadPlan, StoreError> {
    let mut plan = EliteLoadPlan {
        elite_owner,
        loaded: loaded.cloned(),
        packets: Vec::new(),
    };
    let Some(owner) = owner
        .filter(|owner| owner.account_id == account && owner.account_id == snapshot.account.id)
    else {
        return Ok(plan);
    };
    plan.elite_owner = i32::from(owner.id);
    plan.loaded = None;
    plan.packets.push(packet(
        0,
        1762,
        crate::elite_deployment::elite1762_body(snapshot, now)?,
    ));
    Ok(plan)
}
