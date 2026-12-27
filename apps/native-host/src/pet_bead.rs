//! Ordinary C272 pet bead enchant. Journey-bead dispatch has higher priority.
use crate::{
    entry_actor::ActorContext,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn one() -> u8 {
    1
}
fn hundred() -> u8 {
    100
}
fn zero(v: &u8) -> bool {
    *v == 0
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Pet {
    slot: i32,
    item: u32,
    serial: u32,
    #[serde(default)]
    name: String,
    #[serde(default = "one")]
    level: u8,
    #[serde(default)]
    exp: u32,
    #[serde(default = "hundred")]
    satiety: u8,
    #[serde(default)]
    enchant_card: u32,
    #[serde(default)]
    enchant_stage: u8,
    #[serde(default, skip_serializing_if = "zero")]
    exp_hundredths: u8,
}
fn eggs() -> Result<&'static Vec<u32>, StoreError> {
    type Catalog = Result<Vec<u32>, StoreError>;
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = Vec::new();
        for line in include_str!("../resources/native-entry/pet-egg-catalog.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let id = line.parse::<u32>().map_err(|_| invalid())?;
            if id == 0 || out.last().is_some_and(|&old| old >= id) {
                return Err(invalid());
            }
            out.push(id);
        }
        if out.len() != 568 {
            return Err(invalid());
        }
        Ok(out)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn creature(slot: i32) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}
fn valid_inventory(pets: &[Pet]) -> bool {
    pets.len() <= 277
        && pets
            .iter()
            .all(|p| p.serial > 0 && p.item > 0 && matches!(p.slot,0..=271|1000|1001|1027..=1029))
        && pets.iter().map(|p| p.slot).collect::<BTreeSet<_>>().len() == pets.len()
        && {
            let creatures: Vec<_> = pets.iter().filter(|p| creature(p.slot)).collect();
            creatures
                .iter()
                .map(|p| p.serial)
                .collect::<BTreeSet<_>>()
                .len()
                == creatures.len()
        }
}
fn locked(state: &Value, key: &str) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|field| {
            state
                .get(field)
                .filter(|v| !v.is_null())
                .is_some_and(|v| v.as_object().is_none_or(|m| m.contains_key(key)))
        })
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub now_ms: i64,
    pub guild: (u32, u32),
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Cost {
    item: i64,
    count: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rule {
    card: u32,
    minimum_level: u8,
    targets: Vec<u32>,
    materials: Vec<Cost>,
}
fn rules() -> Result<&'static BTreeMap<i64, Rule>, StoreError> {
    type Catalog = Result<BTreeMap<i64, Rule>, StoreError>;
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        let rules: BTreeMap<i64, Rule> =
            serde_json::from_str(include_str!("../resources/native-entry/pet-beads.json"))
                .map_err(|_| invalid())?;
        if rules.len() != 312
            || rules.iter().any(|(id, r)| {
                *id <= 0
                    || r.card == 0
                    || r.minimum_level == 0
                    || r.materials.iter().any(|c| c.item <= 0 || c.count <= 0)
            })
        {
            return Err(invalid());
        }
        Ok(rules)
    })
    .as_ref()
    .map_err(|e| *e)
}
/// Ordinary source catalog plus its effective bag categories.
/// This fixed projection is validated for all 312 rules and every material by the source oracle.
pub fn category(item: i64) -> Result<Option<(i32, i32)>, StoreError> {
    if rules()?.contains_key(&item) || matches!(item, 10315557 | 490017252 | 490025620 | 490710196)
    {
        Ok(Some((65, 120)))
    } else {
        Ok(None)
    }
}
fn allowed(state: &Value, item: i64, slot: i32) -> Result<bool, StoreError> {
    let Some((start, end)) = category(item)? else {
        return Ok(false);
    };
    let stage = state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(0, 3) as i32;
    Ok((3..=8).contains(&slot) && matches!(start, 9 | 65)
        || (start..=end.min(start + 31 + stage * 8)).contains(&slot))
}
#[derive(Clone, Copy)]
struct Request {
    source: i32,
    list: u8,
    target: u16,
    context: u32,
}
fn request(body: &[u8]) -> Option<Request> {
    if body.len() != 10 || body[0] != 0 {
        return None;
    }
    Some(Request {
        source: i32::from(u16::from_le_bytes([body[1], body[2]])),
        list: body[3],
        target: u16::from_le_bytes([body[4], body[5]]),
        context: u32::from_le_bytes(body[6..10].try_into().ok()?),
    })
}
/// Caller may dispatch any supported Journey or mod bead before this ordinary
/// catalog. Unrecognized source never receives an ordinary mutation.
fn plan(
    row: &CharacterRecord,
    req: Request,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if req.context != 0
        || !(req.list == 7 && req.target <= 159 || req.list == 3 && req.target == 26)
    {
        return Ok(None);
    }
    let state = row.state()?;
    let mut inv = crate::tutorial_flags::inventory(&state, now);
    if inv.iter().filter(|i| i.0 == req.source).count() != 1
        || locked(&state, &req.source.to_string())
    {
        return Ok(None);
    }
    let Some(bead) = inv.iter().find(|i| i.0 == req.source && i.2 > 0).copied() else {
        return Ok(None);
    };
    let Some(rule) = rules()?.get(&bead.1) else {
        return Ok(None);
    };
    if !allowed(&state, bead.1, bead.0)? || row.level < rule.minimum_level {
        return Ok(None);
    }
    let mut pets: Vec<Pet> = state
        .get("pet_inventory")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| invalid()))
        .transpose()?
        .unwrap_or_default();
    if !valid_inventory(&pets) {
        return Ok(None);
    }
    let slot = if req.list == 3 {
        1000
    } else {
        i32::from(req.target)
    };
    let Some(pet) = pets.iter_mut().find(|p| p.slot == slot) else {
        return Ok(None);
    };
    if eggs()?.binary_search(&pet.item).is_ok()
        || pet.enchant_card == rule.card
        || (!rule.targets.is_empty() && !rule.targets.contains(&pet.item))
    {
        return Ok(None);
    }
    pet.enchant_card = rule.card;
    pet.enchant_stage = 0;
    let mut costs = Vec::<(i64, i64)>::new();
    for (item, count) in rule
        .materials
        .iter()
        .map(|c| (c.item, c.count))
        .chain([(bead.1, 1)])
    {
        if let Some(old) = costs.iter_mut().find(|c| c.0 == item) {
            old.1 = old.1.checked_add(count).ok_or_else(invalid)?;
        } else {
            costs.push((item, count));
        }
    }
    for (item, mut left) in costs {
        let mut available = Vec::new();
        for (slot, id, count) in inv.iter().copied() {
            if id == item
                && count > 0
                && allowed(&state, id, slot)?
                && !locked(&state, &slot.to_string())
            {
                available.push((slot, count));
            }
        }
        available.sort_by_key(|(slot, _)| if *slot == req.source { 0 } else { 1 });
        for (slot, count) in available {
            let take = left.min(count);
            if take <= 0 {
                break;
            }
            let Some(index) = inv.iter().position(|i| i.0 == slot && i.1 == item) else {
                return Err(invalid());
            };
            inv[index].2 -= take;
            if inv[index].2 == 0 {
                inv.remove(index);
            }
            left -= take;
        }
        if left != 0 {
            return Ok(None);
        }
    }
    let Some(mut next) =
        crate::tutorial_flags::write_received_items(row, state, &inv, now, |_| None)?
    else {
        return Ok(None);
    };
    let mut state = next.state()?;
    state["pet_inventory"] = serde_json::to_value(pets).map_err(|_| invalid())?;
    next.state_json = state.to_string();
    Ok(Some(next))
}
/// The generic C44 stackable click opens the pet-bead selection form and
/// publishes the unchanged inventory row; the subsequent C272 alone spends it.
pub fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let compact = body.len() == 10;
    let (slot, list, instance, code) = if compact {
        (
            i32::from(u16::from_le_bytes([body[0], body[1]])),
            0,
            u32::from_le_bytes(body[2..6].try_into().map_err(|_| invalid())?),
            u32::from_le_bytes(body[6..10].try_into().map_err(|_| invalid())?),
        )
    } else if body.len() >= 15 {
        (
            i32::from(u16::from_le_bytes([body[0], body[1]])),
            body[2],
            u32::from_le_bytes(body[3..7].try_into().map_err(|_| invalid())?),
            u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?),
        )
    } else {
        return Ok(None);
    };
    let reject = || {
        let mut error = vec![0, 20, 0, list];
        error.extend(instance.to_le_bytes());
        error.extend(code.to_le_bytes());
        Some(vec![packet(1, 44, error)])
    };
    let known_code = rules()?.contains_key(&i64::from(code));
    let Some(row) = selected else {
        return Ok(if known_code { reject() } else { None });
    };
    let state = row.state()?;
    let now = context.now_ms / 1000;
    let inv = crate::tutorial_flags::inventory(&state, now);
    let actual = inv.iter().find(|i| i.0 == slot && i.2 > 0);
    let catalog = rules()?;
    let known_actual = actual.is_some_and(|i| catalog.contains_key(&i.1));
    if !known_code && !known_actual {
        return Ok(None);
    }
    let Some(actual) = actual else {
        return Ok(reject());
    };
    if !context.current_owner
        || list != 0
        || !known_actual
        || inv.iter().filter(|i| i.0 == slot).count() != 1
        || code != 0 && i64::from(code) != actual.1
        || compact && (code == 0 || locked(&state, &slot.to_string()))
    {
        return Ok(reject());
    }
    let mut ack = vec![1];
    ack.extend((slot as u16).to_le_bytes());
    ack.push(list);
    ack.extend(instance.to_le_bytes());
    ack.extend((actual.1 as u32).to_le_bytes());
    let max =
        crate::repair_catalog::max_durability(u32::try_from(actual.1).map_err(|_| invalid())?)?;
    Ok(Some(vec![
        packet(1, 44, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, actual.0, actual.1, actual.2, max)?,
        ),
    ]))
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    before: Option<CharacterRecord>,
    request: Option<Request>,
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        before: None,
        request: None,
    };
    let Some(row) = selected.filter(|_| context.current_owner && context.phase == "Town") else {
        return Ok(reject());
    };
    let Some(request) = request(body) else {
        return Ok(reject());
    };
    let now = context.now_ms / 1000;
    let Some(next) = plan(row, request, now)? else {
        return Ok(reject());
    };
    let snap = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snap.characters.iter().find(|r| r.id == row.id) else {
        return Ok(reject());
    };
    if physical.state_json != row.state_json {
        return Ok(reject());
    }
    let next = crate::selection_switch::commit_projection(&snap, physical, &next, now)?;
    let prepared = match store.save_native_world_stage(&snap, &next, &snap.globals, true) {
        Ok(value) => value,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    Ok(Outcome {
        prepared: Some(prepared),
        before: Some(row.clone()),
        request: Some(request),
    })
}
pub fn publish<E>(
    outcome: Outcome,
    context: &Context<'_>,
    mut publish: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    let Some(prepared) = outcome.prepared else {
        return publish(packet(1, 272, vec![0, 20, 0]));
    };
    let row = &prepared.character;
    let before = outcome.before.ok_or_else(invalid)?;
    let req = outcome.request.ok_or_else(invalid)?;
    let now = context.now_ms / 1000;
    let old = crate::tutorial_flags::inventory(
        &crate::inventory::runtime_row(&prepared.snapshot, &before, now)?.state()?,
        now,
    );
    let next = crate::tutorial_flags::inventory(
        &crate::inventory::runtime_row(&prepared.snapshot, row, now)?.state()?,
        now,
    );
    let slots = old
        .iter()
        .chain(&next)
        .map(|i| i.0)
        .collect::<BTreeSet<_>>();
    let state = row.state()?;
    for slot in slots {
        let previous = old.iter().find(|i| i.0 == slot);
        let current = next.iter().find(|i| i.0 == slot);
        if previous == current {
            continue;
        }
        let (item, count) = current.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
        let max =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        publish(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot, item, count, max)?,
        ))?;
    }
    let pets = crate::pet_inventory::read_pets(row)?;
    publish(packet(
        0,
        105,
        crate::pet_inventory::pet_details_body(&pets)?,
    ))?;
    publish(packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?))?;
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?;
    publish(packet(0, 13, worn))?;
    publish(packet(0, 14, weapon))?;
    let mut ack = vec![1, req.list];
    ack.extend(req.target.to_le_bytes());
    publish(packet(1, 272, ack))?;
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&prepared.snapshot, now)?;
    let premium =
        crate::premium_state::PremiumView::read(&prepared.snapshot.globals, &row.account_id)?;
    let actor = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &prepared.snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: context.guild.0,
        guild_group: context.guild.1,
    };
    publish(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(row, &actor, true, now)?,
    ))
}
