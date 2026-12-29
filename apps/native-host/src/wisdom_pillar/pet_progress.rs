//! Original paid-fatigue growth. Quest and pet progress share the same save.
use super::invalid;
use crate::store::{CharacterRecord, StoreError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Form {
    kind: i32,
    egg: bool,
    start: u8,
    max: u8,
    output: u32,
    at: i32,
    quest: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Artifact {
    group: u8,
    owner_level: i32,
    pet_level: i32,
    experience_rate: i32,
    first: i32,
    second: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    thresholds: Vec<u32>,
    forms: BTreeMap<u32, Form>,
    artifacts: BTreeMap<u32, Artifact>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog = serde_json::from_slice(include_bytes!(
            "../../resources/native-entry/wisdom-pet-growth.json"
        ))
        .map_err(|_| invalid())?;
        if c.schema != 1
            || c.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
            || c.forms.len() != 1999
            || c.thresholds.len() != 55
            || c.thresholds.windows(2).any(|w| w[0] >= w[1])
        {
            return Err(invalid());
        }
        Ok(c)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn one() -> u8 {
    1
}
fn hundred() -> u8 {
    100
}
fn name() -> Option<String> {
    Some(String::new())
}
fn zero(v: &u8) -> bool {
    *v == 0
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Pet {
    #[serde(default)]
    pub slot: i32,
    #[serde(default)]
    pub item: u32,
    #[serde(default)]
    pub serial: u32,
    #[serde(default = "name")]
    pub name: Option<String>,
    #[serde(default = "one")]
    pub level: u8,
    #[serde(default)]
    pub exp: u32,
    #[serde(default = "hundred")]
    pub satiety: u8,
    #[serde(default)]
    pub enchant_card: u32,
    #[serde(default)]
    pub enchant_stage: u8,
    #[serde(default, skip_serializing_if = "zero")]
    pub exp_hundredths: u8,
}
fn read(row: &CharacterRecord) -> Result<Vec<Pet>, StoreError> {
    let state = row.state()?;
    match state.get("pet_inventory") {
        None | Some(Value::Null) => Ok(vec![]),
        Some(value) => serde_json::from_value(value.clone()).map_err(|_| invalid()),
    }
}
pub fn equipped(row: &CharacterRecord) -> Result<Option<Pet>, StoreError> {
    if !row.state_json.contains("\"pet_inventory\"") {
        return Ok(None);
    }
    let pets = read(row)?;
    let mut worn = pets.into_iter().filter(|p| p.slot == 1000);
    let result = worn.next();
    if worn.next().is_some() {
        return Err(invalid());
    }
    let c = catalog()?;
    Ok(result.filter(|p| !c.forms.get(&p.item).is_some_and(|f| f.egg)))
}
fn floor(c: &Catalog, level: usize) -> u32 {
    if level <= 1 {
        0
    } else {
        c.thresholds[(level - 2).min(c.thresholds.len() - 1)]
    }
}
fn rate(c: &Catalog, row: &CharacterRecord, pets: &[Pet]) -> Result<i32, StoreError> {
    let mut equipped = pets.iter().filter(|p| p.slot == 1000);
    let pet = equipped.next();
    if equipped.next().is_some() {
        return Err(invalid());
    }
    let Some(pet) = pet else {
        return Ok(0);
    };
    let Some(form) = c.forms.get(&pet.item) else {
        return Ok(0);
    };
    let mut seen = BTreeSet::new();
    let mut total = 0i32;
    for part in pets.iter().filter(|p| (1027..=1029).contains(&p.slot)) {
        if let Some(r) = c.artifacts.get(&part.item)
            && i32::from(row.level) >= r.owner_level
            && pet.serial > 0
            && i32::from(pet.level) >= r.pet_level
            && !form.egg
            && !matches!(form.kind, 178 | 377)
            && (r.first == 0 || r.first == form.kind || r.second != 0 && r.second == form.kind)
            && seen.insert(r.group)
        {
            total = total.checked_add(r.experience_rate).ok_or_else(invalid)?;
        }
    }
    Ok(total)
}
/// None preserves the exact unchanged source state and its original encoding.
/// A changed pet serializes every typed pet row once, in source field order.
pub fn grow(
    row: &CharacterRecord,
    state: &Value,
    serial: u32,
    fatigue: i32,
) -> Result<Option<Value>, StoreError> {
    if serial == 0 || fatigue <= 0 {
        return Ok(None);
    }
    let mut pets = read(row)?;
    let Some(index) = pets
        .iter()
        .position(|p| p.slot == 1000 && p.serial == serial)
    else {
        return Ok(None);
    };
    let pet = &pets[index];
    let c = catalog()?;
    let Some(form) = c.forms.get(&pet.item).filter(|f| !f.egg && f.max > 0) else {
        return Ok(None);
    };
    if pet.satiety == 0 || pet.level > form.max {
        return Ok(None);
    }
    let max = usize::from(form.max);
    let mut level = usize::from(pet.level.max(form.start));
    let mut exp = pet.exp.max(floor(c, level));
    let mut remainder = 0;
    if level < max {
        let amount = i64::from(fatigue) * (100 + i64::from(rate(c, row, &pets)?))
            + i64::from(if pet.exp_hundredths < 100 {
                pet.exp_hundredths
            } else {
                0
            });
        let added = (i64::from(floor(c, max))).min(i64::from(exp) + amount / 100);
        exp = exp.max(added as u32);
        if exp < floor(c, max) {
            remainder = (amount % 100) as u8;
        }
    }
    while level < max
        && exp
            >= *c
                .thresholds
                .get(level.checked_sub(1).ok_or_else(invalid)?)
                .ok_or_else(invalid)?
    {
        level += 1;
    }
    let mut after = Pet {
        level: level as u8,
        exp,
        exp_hundredths: remainder,
        ..pet.clone()
    };
    if !form.quest
        && form.at > 0
        && level as i32 >= form.at
        && form.output > 0
        && let Some(target) = c.forms.get(&form.output).filter(|f| !f.egg && f.max > 0)
    {
        after.item = form.output;
        after.level = after.level.max(target.start);
        after.exp = after.exp.max(floor(c, usize::from(after.level)));
    }
    if after == *pet {
        return Ok(None);
    }
    pets[index] = after;
    let creature = |slot: i32| (0..=159).contains(&slot) || matches!(slot, 1000 | 1001);
    if pets.len() > 277
        || pets.iter().any(|p| {
            p.serial == 0
                || p.item == 0
                || !((0..=271).contains(&p.slot) || matches!(p.slot, 1000 | 1001 | 1027..=1029))
        })
        || pets.iter().map(|p| p.slot).collect::<BTreeSet<_>>().len() != pets.len()
        || pets
            .iter()
            .filter(|p| creature(p.slot))
            .map(|p| p.serial)
            .collect::<BTreeSet<_>>()
            .len()
            != pets.iter().filter(|p| creature(p.slot)).count()
    {
        return Err(invalid());
    }
    let mut next = state.clone();
    next.as_object_mut().ok_or_else(invalid)?.insert(
        "pet_inventory".to_owned(),
        serde_json::to_value(pets).map_err(|_| invalid())?,
    );
    Ok(Some(next))
}

pub fn grow_state(
    row: &CharacterRecord,
    state: &Value,
    serial: u32,
    fatigue: i32,
) -> Result<Option<String>, StoreError> {
    grow(row, state, serial, fatigue)?
        .map(|next| crate::source_state_json::state(&next))
        .transpose()
}

/// Lazy original SendPetGrowthAsync: only the next packet is rendered after
/// the previous write succeeds, including automatic-evolution profile reads.
pub fn publish_growth(
    snapshot: &crate::store::NativeAccountSnapshot,
    row: &CharacterRecord,
    before: Option<&Pet>,
    now: i64,
    guild: (u32, u32),
    mut publish: impl FnMut(crate::town_entry::EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let after = equipped(row)?;
    let (Some(before), Some(after)) = (before, after.as_ref()) else {
        return Ok(());
    };
    if before == after || before.serial != after.serial {
        return Ok(());
    }
    let packet = |opcode, body| crate::town_entry::EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    };
    let mut exp = vec![after.level, 0];
    exp.extend(after.exp.to_le_bytes());
    publish(packet(102, exp))?;
    if before.item != after.item {
        let pets = crate::pet_inventory::read_pets(row)?;
        publish(packet(105, crate::pet_inventory::pet_details_body(&pets)?))?;
        publish(packet(13, crate::pet_inventory::pet_bag_body(&pets)?))?;
        publish(packet(
            13,
            crate::worn_inventory::ordinary_worn13(row, now)?,
        ))?;
        publish(packet(
            14,
            crate::worn_inventory::ordinary_weapon14(row, now)?,
        ))?;
        let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
        let context = crate::ordinary3_exit_session::actor(
            snapshot,
            row,
            &profile.name,
            profile.level,
            now,
            guild,
        )?;
        publish(packet(
            2,
            crate::entry_actor::dungeon_scene_actor(row, &context, now)?,
        ))?;
        publish(packet(
            2,
            crate::entry_actor::dungeon_detailed_actor(row, &context, now)?,
        ))?;
    }
    if before.level != after.level || before.item != after.item {
        let events = BTreeSet::new();
        let environment = crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        publish(packet(
            21,
            crate::quests::NativeQuestCatalog::pinned()?
                .entry_view(row, &environment)?
                .available_quest21()
                .to_vec(),
        ))?;
    }
    Ok(())
}
