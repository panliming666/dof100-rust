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
/// Source PetInventory.Write's known record shape, shared by the ordinary
/// food relocation after its complete known-field and count checks.
pub(crate) fn canonical_pet_rows(rows: &[Value]) -> Result<Value, StoreError> {
    let pets: Vec<Pet> =
        serde_json::from_value(Value::Array(rows.to_vec())).map_err(|_| invalid())?;
    serde_json::to_value(pets).map_err(|_| invalid())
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
pub(crate) struct Request {
    pub(crate) source: i32,
    pub(crate) list: u8,
    pub(crate) target: u16,
    pub(crate) context: u32,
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
// Preserve the already delivered advanced/Journey branches. This precise
// ordinary source card has no extra material, activity or random outcome.
const LEGACY_FIXED_BEAD: i64 = 10006118;
fn ordinary_target_unlocked(state: &Value, req: Request) -> bool {
    let slot = if req.list == 3 {
        1000
    } else {
        i32::from(req.target)
    };
    let positions = if req.list == 3 {
        vec![slot, 26, 65562]
    } else {
        vec![slot]
    };
    [
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "pet_inventory_locks",
        "pet_locks",
        "adventure_item_expiry",
    ]
    .iter()
    .all(|name| {
        state.get(*name).filter(|v| !v.is_null()).is_none_or(|v| {
            v.as_object().is_some_and(|m| {
                !m.keys().any(|k| {
                    k.parse::<i32>()
                        .ok()
                        .is_some_and(|p| positions.contains(&p))
                })
            })
        })
    })
}
fn ordinary_known_rows(state: &Value) -> bool {
    state
        .get("pet_inventory")
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter().all(|v| {
                v.as_object().is_some_and(|m| {
                    m.keys().all(|k| {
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
                }) && v
                    .get("ExpHundredths")
                    .is_none_or(|v| v.as_u64().is_some_and(|n| n < 100))
            })
        })
}
fn ordinary_known_adult(pet: &Pet) -> Result<bool, StoreError> {
    let Some(form) =
        dof100_domain::native_pet_form_metadata::original_pet_form_source_metadata(pet.item)
    else {
        return Ok(false);
    };
    Ok(crate::pet_moves::known_adult(pet.item)?
        && !form.raw.egg
        && pet.serial > 0
        && pet.level > 0
        && form.raw.raw_maximum_level > 0
        && pet.level <= form.raw.raw_maximum_level)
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
    let ordinary = bead.1 == LEGACY_FIXED_BEAD;
    if ordinary
        && (rule.card != 10006119
            || !rule.materials.is_empty()
            || !rule.targets.is_empty()
            || !ordinary_known_rows(&state)
            || !ordinary_target_unlocked(&state, req)
            || crate::period_inventory::classify(bead.1) != 0
            || state
                .get("adventure_item_expiry")
                .filter(|v| !v.is_null())
                .is_some_and(|v| {
                    v.as_object()
                        .is_none_or(|m| m.contains_key(&bead.0.to_string()))
                })
            || inv.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != inv.len()
            || !(1..=i64::from(i32::MAX)).contains(&bead.2))
    {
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
    if ordinary && !ordinary_known_adult(pet)? {
        return Ok(None);
    }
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
    next.state_json = if ordinary {
        crate::pet_artifact_moves::source_state(&state)?
    } else {
        state.to_string()
    };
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
    let Some(request) = request(body) else {
        return Ok(rejected());
    };
    execute_request(store, selected, request, context)
}
fn rejected() -> Outcome {
    Outcome {
        prepared: None,
        before: None,
        request: None,
    }
}
pub(crate) fn execute_request(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    context: &Context<'_>,
) -> Result<Outcome, StoreError> {
    let Some(row) = selected.filter(|_| context.current_owner && context.phase == "Town") else {
        return Ok(rejected());
    };
    let now = context.now_ms / 1000;
    let ordinary = crate::tutorial_flags::inventory(&row.state()?, now)
        .iter()
        .any(|v| v.0 == request.source && v.1 == LEGACY_FIXED_BEAD);
    let next = match plan(row, request, now) {
        Ok(Some(value)) => value,
        Ok(None) => return Ok(rejected()),
        Err(StoreError::InvalidRecord) if ordinary => return Ok(rejected()),
        Err(error) => return Err(error),
    };
    let snap = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snap.characters.iter().find(|r| r.id == row.id) else {
        return Ok(rejected());
    };
    if physical.state_json != row.state_json {
        return Ok(rejected());
    }
    let mut next = crate::selection_switch::commit_projection(&snap, physical, &next, now)?;
    if ordinary {
        next.state_json = crate::pet_artifact_moves::source_state(&next.state()?)?;
    }
    let prepared = match store.save_native_world_stage(&snap, &next, &snap.globals, true) {
        Ok(value) => value,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(rejected()),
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

#[cfg(test)]
mod ordinary_fixed_raw_tests {
    use super::*;
    use serde_json::json;
    fn fixture() -> CharacterRecord {
        let pets = json!([
            {"Slot":1000,"Item":63000,"Serial":101,"Name":"小龙","Level":3,"Exp":33,"Satiety":77,"EnchantCard":0,"EnchantStage":0,"ExpHundredths":19},
            {"Slot":0,"Item":63002,"Serial":102,"Name":"旁宠","Level":40,"Exp":1642,"Satiety":89,"EnchantCard":0,"EnchantStage":0},
            {"Slot":216,"Item":25,"Serial":2,"Name":"","Level":1,"Exp":0,"Satiety":100,"EnchantCard":0,"EnchantStage":0}
        ]);
        CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 100,
            job: 0,
            state_json: json!({
                "pet_inventory":pets,"inventory":[[65,10006118,2]],"gold":12345
            })
            .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn request() -> Request {
        Request {
            source: 65,
            list: 3,
            target: 26,
            context: 0,
        }
    }
    #[test]
    fn fixed_card_changes_only_original_eligible_pet_and_one_real_bead() {
        let row = fixture();
        let next = plan(&row, request(), 1790000000).unwrap().unwrap();
        assert!(next.state_json.contains("\\u5C0F\\u9F99"));
        let old = row.state().unwrap();
        let checked = next.state().unwrap();
        let mut expected = old["pet_inventory"].clone();
        expected[0]["EnchantCard"] = json!(10006119);
        expected[0]["EnchantStage"] = json!(0);
        assert_eq!(checked["pet_inventory"], expected);
        assert_eq!(checked["inventory"], json!([[65, 10006118, 1]]));
        assert_eq!(checked["gold"], old["gold"]);
        assert!(plan(&next, request(), 1790000000).unwrap().is_none());
    }
    #[test]
    fn unknown_original_pet_fields_and_target_locks_never_rewrite() {
        let row = fixture();
        for (slot, key, value) in [
            (0, "Item", json!(4294967294u32)),
            (0, "Serial", json!(0)),
            (0, "Expiry", json!(1)),
            (1, "Unknown", json!("future")),
        ] {
            let mut modified = row.clone();
            let mut state = row.state().unwrap();
            state["pet_inventory"][slot][key] = value;
            modified.state_json = state.to_string();
            assert!(plan(&modified, request(), 1790000000).unwrap().is_none());
        }
        for field in [
            "inventory_locks",
            "pet_inventory_locks",
            "equipment_lock",
            "adventure_item_expiry",
        ] {
            let mut modified = row.clone();
            let mut state = row.state().unwrap();
            state[field] = json!({"1000":true});
            modified.state_json = state.to_string();
            assert!(plan(&modified, request(), 1790000000).unwrap().is_none());
        }
        assert_eq!(row, fixture());
    }
}
