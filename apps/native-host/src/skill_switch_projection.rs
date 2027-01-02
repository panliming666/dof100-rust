//! Saved buff-switch UI, validated against live source inventory references.
use crate::{
    avatar_inventory,
    craft::growth_expired,
    premium_reconcile::ReconcileCatalog,
    store::{CharacterRecord, StoreError},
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
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct SwitchPart {
    pub target: u8,
    pub list: u8,
    pub slot: u16,
    pub item: i64,
    pub mark: i64,
    pub period: i32,
    pub ability: i32,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct SwitchLoadout {
    pub skill: u16,
    pub parts: Vec<SwitchPart>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StoredLoadout {
    #[serde(default)]
    skill: u16,
    #[serde(default)]
    parts: Option<Vec<Option<SwitchPart>>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct AvatarRule {
    slot: i32,
    jobs: i32,
    options: Option<BTreeSet<i32>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct SkillSwitchCatalog {
    schema: u8,
    source_commit: String,
    supports: BTreeMap<u8, BTreeMap<u8, BTreeSet<u16>>>,
    equipment: BTreeMap<i64, [i32; 5]>,
    avatars: BTreeMap<i64, AvatarRule>,
    weapon_rules: Vec<[i32; 5]>,
    pet_eggs: BTreeSet<u32>,
    starter_weapons: Vec<i64>,
}
impl SkillSwitchCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<SkillSwitchCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let data: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/skill-switch-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if data.schema != 1
                || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || data.supports.len() != 16
                || data.starter_weapons.len() != 16
                || data.weapon_rules.is_empty()
            {
                return Err(invalid());
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)
    }
    pub fn metadata() -> Result<Value, StoreError> {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/skill-switch-catalog.json"
        ))
        .map_err(|_| invalid())
    }
    /// Effective source bag range of an explicitly catalogued native equipment.
    /// Pinned original worn type, level, bag range and skill prerequisite.
    pub(crate) fn known_equipment_rule(&self, item: i64) -> Option<[i32; 5]> {
        // This starter title mirrors the original 2015 title, without
        // rewriting the template ID stored in the bag or a saved loadout.
        let id = if item == 498100001 && crate::starter86::enabled() {
            400330047
        } else {
            item
        };
        self.equipment.get(&id).copied()
    }
    /// Exact pinned original weapon family rule: range, usable jobs,
    /// skill prerequisite flag and optional minimum-level override.
    pub(crate) fn known_weapon_rule(&self, item: i64) -> Option<[i32; 5]> {
        self.weapon_rules
            .iter()
            .find(|r| i64::from(r[0]) <= item && item <= i64::from(r[1]))
            .copied()
    }
    pub(crate) fn known_equipment_range(&self, item: i64) -> Option<(i32, i32)> {
        self.known_equipment_rule(item)
            .map(|rule| (rule[2], rule[3]))
    }
    fn worn(&self, item: i64) -> i32 {
        if let Some(row) = self.known_equipment_rule(item) {
            return row[0];
        }
        if self.starter_weapons.contains(&item) {
            return 11;
        }
        match item / 1_000_000 {
            101 | 102 | 104 | 106 | 108 | 109 => 11,
            100 => match item / 10000 % 100 {
                5..=9 => 13,
                10..=14 => 15,
                15..=19 => 12,
                20..=24 => 14,
                25..=29 => 16,
                30 => 21,
                31 => 22,
                32 => 23,
                34 => 18,
                35 => 19,
                39 => 20,
                _ => -1,
            },
            _ => -1,
        }
    }
    fn can_wear(
        &self,
        row: &CharacterRecord,
        state: &Value,
        item: i64,
        slot: i32,
        contract: bool,
    ) -> Result<bool, StoreError> {
        if item == 498100001 && crate::starter86::enabled() {
            return Ok(self
                .known_equipment_rule(item)
                .is_some_and(|rule| rule[0] == slot && i32::from(row.level) >= rule[1])
                && crate::starter86::wear_rule(item, Some(row.job))
                    .is_some_and(|rule| rule.internal == slot));
        }
        let mut minimum = self.equipment.get(&item).map_or(0, |r| r[1]);
        let bit = match slot {
            18 => 1,
            19 => 2,
            20 => 16,
            _ => 0,
        };
        if bit != 0 && int32(state.get("ex_equip_slot_stat"), 0) & bit == 0 {
            return Ok(false);
        }
        if slot == 11
            && let Some(rule) = self
                .weapon_rules
                .iter()
                .find(|rule| item >= i64::from(rule[0]) && item <= i64::from(rule[1]))
        {
            if rule[4] != 0 {
                minimum = rule[4];
            }
            if rule[2] != 0 && (row.job >= 16 || rule[2] & (1 << row.job) == 0) {
                return Ok(false);
            }
            if rule[3] != 0 {
                let required = match row.job {
                    0 | 9 => 33,
                    11 => 95,
                    _ => 0,
                };
                if required == 0 || learned(row, state)?.get(&required).copied().unwrap_or(0) <= 0 {
                    return Ok(false);
                }
            }
            let required = self.equipment.get(&item).map_or(0, |r| r[4]);
            if required != 0 && learned(row, state)?.get(&required).copied().unwrap_or(0) <= 0 {
                return Ok(false);
            }
        }
        if crate::campaign86::j_profile() {
            if crate::hope_gear::is_gear(item) {
                return Ok(crate::hope_gear::wearable(item, slot, row.job, row.level));
            }
            // J grants the ear slot early solely for the verified Hope set.
            if slot == 20 && row.level < 90 {
                return Ok(false);
            }
        }
        Ok(minimum <= i32::from(row.level) || minimum <= i32::from(row.level) + 10 && contract)
    }
    fn allowed_bag(&self, state: &Value, item: i64, slot: i32) -> bool {
        // Every known equipment's effective CategoryRange is exported. A new
        // derivation-only ID uses the source's default consumable category.
        let (start, mut end) = self
            .known_equipment_rule(item)
            .map_or((65, 120), |r| (r[2], r[3]));
        if matches!(start, 9 | 65 | 121 | 177 | 233) {
            end = end
                .min(start + 31 + int32(state.get("inventory_expansion_stage"), 0).clamp(0, 3) * 8);
        }
        if (3..=8).contains(&slot) {
            matches!(start, 9 | 65)
        } else {
            slot >= start && slot <= end
        }
    }
    pub(crate) fn has_avatar_options(&self, item: i64) -> bool {
        self.avatars.get(&item).is_some_and(|v| {
            v.options
                .as_ref()
                .is_some_and(|choices| !choices.is_empty())
        })
    }
    pub(crate) fn avatar_slot(&self, item: i64) -> Option<u8> {
        self.avatars
            .get(&item)
            .and_then(|rule| u8::try_from(rule.slot).ok())
            .or_else(|| crate::game::collection95::extra_avatar(item).map(|a| a.0))
    }
    // Visual donors are existing items. A visual lookup has no option
    // choice of its own. Verify the same model, actor slot and job mask.
    pub(crate) fn visual_part(&self, item: i64, part: i32, job: u8) -> bool {
        if job >= 16 || !matches!(part, 0..=7 | 10) {
            return false;
        }
        if let Some(rule) = self.avatars.get(&item) {
            return rule.slot == part && rule.jobs & (1 << job) != 0;
        }
        crate::game::collection95::extra_avatar(item)
            .is_some_and(|(slot, jobs, _)| i32::from(*slot) == part && jobs & (1 << job) != 0)
    }
    pub(crate) fn avatar_allowed(
        &self,
        row: &CharacterRecord,
        item: i64,
        target: u8,
        ability: i32,
    ) -> bool {
        if crate::campaign86::p_profile()
            && let Some((part, jobs, options)) = crate::game::collection95::extra_avatar(item)
            && !options.is_empty()
        {
            return *part == target
                && row.job < 16
                && jobs & (1 << row.job) != 0
                && u8::try_from(ability).is_ok_and(|v| options.contains(&v));
        }
        if !self.avatars.contains_key(&item) {
            return crate::game::collection95::extra_avatar(item).is_some_and(
                |(part, jobs, options)| {
                    row.job < 16
                        && jobs & (1 << row.job) != 0
                        && *part == target
                        && if options.is_empty() {
                            ability == 0
                        } else {
                            u8::try_from(ability).is_ok_and(|v| options.contains(&v))
                        }
                },
            );
        }
        self.avatars.get(&item).is_some_and(|rule| {
            // c1a8d2 AvatarOptionRules: these four shared auroras explicitly
            // declare [usable job] [all], despite their swordman resource path.
            // Keep the historical catalog and every other native rule intact.
            let jobs = if (401590160..=401590163).contains(&item)
                || (matches!(item, 113590008 | 113590009)
                    && crate::game::collection95::extra_avatar(item)
                        .is_some_and(|v| v.1 == u16::MAX))
            {
                0xffff
            } else {
                rule.jobs
            };
            rule.slot == i32::from(target)
                && row.job < 16
                && jobs & (1 << row.job) != 0
                && rule
                    .options
                    .as_ref()
                    .is_none_or(|options| options.contains(&ability))
        })
    }
}
pub(crate) fn sort_avatar_refs(
    state: &mut Value,
    row: &CharacterRecord,
    slots: &std::collections::BTreeMap<i32, i32>,
) -> Result<bool, StoreError> {
    if state["skill_switch_cn"].is_null() {
        return Ok(true);
    }
    let Some(mut loadout) = stored(row, state) else {
        return Ok(false);
    };
    for p in &mut loadout.parts {
        if p.list == 1
            && let Some(&new) = slots.get(&i32::from(p.slot))
        {
            p.slot = u16::try_from(new).map_err(|_| invalid())?;
        }
    }
    state["skill_switch_cn"] = serde_json::to_value(loadout).map_err(|_| invalid())?;
    Ok(true)
}
/// Original SkillSwitchCN.Move: move instance references with their actual
/// items before CommitCharacterState verifies/prunes missing references.
pub(crate) fn relocate_avatar_refs(
    state: &mut Value,
    before: &CharacterRecord,
    first: u16,
    to: u8,
    second: u16,
    returned: u16,
) -> Result<(), StoreError> {
    if state.get("skill_switch_cn").is_none() {
        return Ok(());
    }
    let Some(mut loadout) = stored(before, state) else {
        return Ok(());
    };
    for part in &mut loadout.parts {
        if part.list == 1 && part.slot == first {
            part.list = to;
            part.slot = second;
        } else if part.list == to && part.slot == second {
            part.list = 1;
            part.slot = returned;
        }
    }
    state["skill_switch_cn"] = serde_json::to_value(loadout).map_err(|_| invalid())?;
    Ok(())
}
/// C451 changes the saved option of one exact existing bag costume copy.
/// A malformed registered loadout is a business rejection, never a grant.
pub(crate) fn change_avatar_option_ref(
    state: &mut Value,
    before: &CharacterRecord,
    target: &crate::avatar_inventory::Avatar,
    option: i32,
) -> Result<bool, StoreError> {
    if !before.state_json.contains("\"skill_switch_cn\"") {
        return Ok(true);
    }
    let Some(mut loadout) = stored(before, &before.state()?) else {
        return Ok(false);
    };
    let mut changed = false;
    for part in &mut loadout.parts {
        if part.list == 1
            && i32::from(part.slot) == target.slot
            && part.item == target.item
            && part.period == target.period
            && part.mark == target.started
            && part.ability == target.ability
        {
            part.ability = option;
            changed = true;
        }
    }
    if changed {
        state["skill_switch_cn"] = serde_json::to_value(loadout).map_err(|_| invalid())?;
    }
    Ok(true)
}
/// Original bag-to-bag instance movement. The saved buff-switch location
/// follows the existing copy, including exchanges of identical templates.
pub(crate) fn relocate_bag_refs(
    state: &mut Value,
    before: &CharacterRecord,
    first: u16,
    second: u16,
) -> Result<(), StoreError> {
    if state.get("skill_switch_cn").is_none() {
        return Ok(());
    }
    let Some(mut loadout) = stored(before, state) else {
        return Ok(());
    };
    for part in &mut loadout.parts {
        if part.list == 0 && part.slot == first {
            part.slot = second;
        } else if part.list == 0 && part.slot == second {
            part.slot = first;
        }
    }
    state["skill_switch_cn"] = serde_json::to_value(loadout).map_err(|_| invalid())?;
    Ok(())
}
/// Original SkillSwitchCN.Move for one existing bag/worn equipment exchange.
pub(crate) fn relocate_worn_refs(
    state: &mut Value,
    before: &CharacterRecord,
    bag: u16,
    actor: u16,
) -> Result<(), StoreError> {
    if state.get("skill_switch_cn").is_none() {
        return Ok(());
    }
    let Some(mut loadout) = stored(before, state) else {
        return Ok(());
    };
    for part in &mut loadout.parts {
        if part.list == 0 && part.slot == bag {
            part.list = 3;
            part.slot = actor;
        } else if part.list == 3 && part.slot == actor {
            part.list = 0;
            part.slot = bag;
        }
    }
    state["skill_switch_cn"] = serde_json::to_value(loadout).map_err(|_| invalid())?;
    Ok(())
}
/// Relocate an original pet registration by its two actual wire positions.
/// Use only after the complete creature-copy exchange has been validated.
pub(crate) fn relocate_pet_refs(
    state: &mut Value,
    before: &CharacterRecord,
    from: u8,
    first: u16,
    to: u8,
    second: u16,
) -> Result<(), StoreError> {
    if state.get("skill_switch_cn").is_none() {
        return Ok(());
    }
    let Some(mut loadout) = stored(before, state) else {
        return Ok(());
    };
    for part in &mut loadout.parts {
        if part.list == from && part.slot == first {
            part.list = to;
            part.slot = second;
        } else if part.list == to && part.slot == second {
            part.list = from;
            part.slot = first;
        }
    }
    state["skill_switch_cn"] = serde_json::to_value(loadout).map_err(|_| invalid())?;
    Ok(())
}
fn int32(value: Option<&Value>, default: i32) -> i32 {
    value
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(default)
}
fn grow(row: &CharacterRecord, state: &Value) -> Result<u8, StoreError> {
    let mut value = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or_else(invalid)?;
    if matches!(row.job, 9 | 10) && value & 15 == 1 {
        value &= 0xf0;
    }
    Ok(value)
}
fn learned(row: &CharacterRecord, state: &Value) -> Result<BTreeMap<i32, i32>, StoreError> {
    let mut skills = BTreeMap::new();
    for raw in state
        .get("skills")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(raw) = raw.as_array().filter(|r| r.len() == 3) else {
            continue;
        };
        let Some(values) = raw
            .iter()
            .map(|v| v.as_i64().and_then(|n| i32::try_from(n).ok()))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        if values[0] > 0 && values[1] >= 0 && values[2] >= 0 {
            skills.insert(values[0], values[1]);
        }
    }
    if skills.is_empty() {
        for skill in
            ReconcileCatalog::pinned()?.initial(row.job, grow(row, state)?, i32::from(row.level))?
        {
            skills.insert(skill.id, skill.rank);
        }
    }
    Ok(skills)
}
fn stored(row: &CharacterRecord, state: &Value) -> Option<SwitchLoadout> {
    if !row.state_json.contains("\"skill_switch_cn\"") {
        return Some(SwitchLoadout::default());
    }
    let Some(value) = state.get("skill_switch_cn") else {
        return Some(SwitchLoadout::default());
    };
    let value: StoredLoadout = serde_json::from_value(value.clone()).ok()?;
    let parts = value.parts?.into_iter().collect::<Option<Vec<_>>>()?;
    if parts.len() > 25
        || parts
            .iter()
            .any(|p| p.item <= 0 || p.item >= i64::from(u32::MAX))
        || parts
            .iter()
            .map(|p| p.target)
            .collect::<BTreeSet<_>>()
            .len()
            != parts.len()
    {
        return None;
    }
    Some(SwitchLoadout {
        skill: value.skill,
        parts,
    })
}
pub(crate) fn equipment(state: &Value, now: i64) -> Vec<(i32, i64)> {
    state
        .get("equipment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|raw| {
            let raw = raw.as_array()?;
            let cells = raw.iter().filter_map(Value::as_i64).collect::<Vec<_>>();
            if cells.len() != 2
                || !((0..=25).contains(&cells[0]) || cells[0] == 32)
                || cells[1] <= 0
            {
                return None;
            }
            let slot = cells[0] as i32;
            (!growth_expired(state, 65536 + slot, cells[1], now))
                .then_some((slot, i64::from(cells[1] as u32)))
        })
        .collect()
}
fn bag(state: &Value, now: i64) -> Vec<(i32, i64, i64)> {
    crate::period_inventory::effective_inventory(state, now)
}
fn expired_avatar(period: i32, started: i64, now: i64) -> bool {
    if period == 3 {
        return false;
    }
    let end = started.wrapping_add(crate::avatar_inventory::duration(period));
    let value = if end <= now {
        u32::MAX
    } else {
        end.wrapping_sub(now).min(i64::from(i32::MAX)) as u32
    };
    value == u32::MAX
}
fn actual_part(
    catalog: &SkillSwitchCatalog,
    row: &CharacterRecord,
    state: &Value,
    saved: &SwitchPart,
    now: i64,
    contract: bool,
) -> Result<Option<SwitchPart>, StoreError> {
    let (target, list, slot) = (saved.target, saved.list, saved.slot);
    if list == 3 && u16::from(target) != slot {
        return Ok(None);
    }
    let part = if matches!(target, 12..=23 | 25) {
        let equip = match target {
            12 => 11,
            13 => 17,
            14 => 13,
            15 => 12,
            16 => 15,
            17 => 16,
            18 => 14,
            19 => 21,
            20 => 22,
            21 => 23,
            22 => 18,
            23 => 19,
            25 => 20,
            _ => return Ok(None),
        };
        let item = if list == 0 {
            let rows = bag(state, now);
            let Some(&(_, item, count)) = rows.iter().find(|r| r.0 == i32::from(slot)) else {
                return Ok(None);
            };
            if count != 1 || !catalog.allowed_bag(state, item, i32::from(slot)) {
                return Ok(None);
            }
            item
        } else if list == 3 {
            equipment(state, now)
                .iter()
                .find(|r| r.0 == equip)
                .map_or(0, |r| r.1)
        } else {
            return Ok(None);
        };
        if item <= 0
            || catalog.worn(item) != equip
            || !catalog.can_wear(row, state, item, equip, contract)?
        {
            return Ok(None);
        }
        SwitchPart {
            target,
            list,
            slot,
            item,
            ..Default::default()
        }
    } else if target <= 10 {
        let value = if list == 1 {
            if slot > 119 + avatar_inventory::extra_slots(state) {
                return Ok(None);
            }
            avatar_inventory::read_bag(state)
                .into_iter()
                .find(|a| a.slot == i32::from(slot))
                .filter(|a| a.count == 1)
        } else if list == 3 {
            avatar_inventory::read_worn(state)
                .into_iter()
                .find(|a| a.slot == i32::from(target))
                .filter(|a| {
                    equipment(state, now)
                        .iter()
                        .any(|&(s, item)| s == i32::from(target) && item == a.item)
                })
        } else {
            return Ok(None);
        };
        let Some(value) = value else {
            return Ok(None);
        };
        if !catalog.avatar_allowed(row, value.item, target, value.ability)
            || expired_avatar(value.period, value.started, now)
        {
            return Ok(None);
        }
        SwitchPart {
            target,
            list,
            slot,
            item: value.item,
            mark: value.started,
            period: value.period,
            ability: value.ability,
        }
    } else if target == 26 && (list == 3 || list == 7 && slot < 160) {
        let pets = crate::pet_inventory::read_pets(row)?;
        let Some(pet) = pets
            .iter()
            .find(|pet| pet.slot == if list == 3 { 1000 } else { i32::from(slot) })
        else {
            return Ok(None);
        };
        if pet.serial == 0 || pet.item == 0 || catalog.pet_eggs.contains(&pet.item) {
            return Ok(None);
        }
        SwitchPart {
            target,
            list,
            slot,
            item: i64::from(pet.item),
            mark: i64::from(pet.serial),
            ..Default::default()
        }
    } else {
        return Ok(None);
    };
    Ok(Some(part))
}
pub fn active_switch(
    row: &CharacterRecord,
    now: i64,
    growth_contract: bool,
) -> Result<SwitchLoadout, StoreError> {
    let state = row.state()?;
    let Some(saved) = stored(row, &state) else {
        return Ok(SwitchLoadout::default());
    };
    if saved.skill == 0 && saved.parts.is_empty() {
        return Ok(saved);
    }
    let catalog = SkillSwitchCatalog::pinned()?;
    let known = if saved.skill == 0 {
        true
    } else {
        let branch = grow(row, &state)? & 15;
        catalog
            .supports
            .get(&row.job)
            .and_then(|branches| branches.get(&branch))
            .is_some_and(|ids| ids.contains(&saved.skill))
            && learned(row, &state)?
                .get(&i32::from(saved.skill))
                .copied()
                .unwrap_or(0)
                > 0
    };
    let skill = if known { saved.skill } else { 0 };
    let mut parts = Vec::new();
    for part in saved.parts {
        if actual_part(catalog, row, &state, &part, now, growth_contract)?.as_ref() == Some(&part) {
            parts.push(part);
        }
    }
    parts.sort_by_key(|part| part.target);
    Ok(SwitchLoadout { skill, parts })
}
/// EnsureStarterEquipment uses the original job-only legacy kit, independently
/// of modern branch-specific new-character creation equipment.
pub(crate) fn legacy_starter_equipment(job: u8) -> Result<Vec<[i64; 2]>, StoreError> {
    let catalog = SkillSwitchCatalog::pinned()?;
    let weapon = *catalog
        .starter_weapons
        .get(usize::from(job))
        .ok_or_else(invalid)?;
    Ok(vec![
        [11, weapon],
        [12, 14400],
        [13, 10400],
        [14, 16400],
        [15, 12400],
        [16, 18400],
    ])
}
/// The original early N19 requirement is its explicit light-saber resource,
/// separate from the more general per-weapon equip permission rules.
pub fn wears_learned_light_sword(row: &CharacterRecord, now: i64) -> Result<bool, StoreError> {
    let state = row.state()?;
    let grow = grow(row, &state)?;
    let required = match (row.job, grow & 15) {
        (0, 1) => 33,
        (11, 4) => 95,
        _ => return Ok(false),
    };
    if learned(row, &state)?.get(&required).copied().unwrap_or(0) <= 0 {
        return Ok(false);
    }
    static LIGHTSABERS: OnceLock<Result<BTreeSet<i64>, StoreError>> = OnceLock::new();
    let items = LIGHTSABERS
        .get_or_init(|| {
            let items: BTreeSet<i64> = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/vagabond-lightsabers.json"
            ))
            .map_err(|_| invalid())?;
            if items.len() != 809 {
                return Err(invalid());
            }
            Ok(items)
        })
        .as_ref()
        .map_err(|e| *e)?;
    Ok(equipment(&state, now)
        .iter()
        .any(|&(slot, item)| matches!(slot, 11 | 25) && items.contains(&item)))
}
/// Source CanPutOn predicate used by the live switch equipment reader.
pub fn can_put_on(
    row: &CharacterRecord,
    item: i64,
    slot: i32,
    growth_contract: bool,
) -> Result<bool, StoreError> {
    SkillSwitchCatalog::pinned()?.can_wear(row, &row.state()?, item, slot, growth_contract)
}
pub fn inventory_body(loadout: &SwitchLoadout) -> Result<Vec<u8>, StoreError> {
    let mut body = loadout.skill.to_le_bytes().to_vec();
    body.push(loadout.parts.len() as u8);
    for part in &loadout.parts {
        body.extend([1, part.target, part.list]);
        body.extend(part.slot.to_le_bytes());
    }
    Ok(body)
}
fn internal_slot(actor: u16) -> i32 {
    match actor {
        0..=10 => i32::from(actor),
        11 => 24,
        12 => 11,
        13 => 17,
        14 => 13,
        15 => 12,
        16 => 15,
        17 => 16,
        18 => 14,
        19 => 21,
        20 => 22,
        21 => 23,
        22 => 18,
        23 => 19,
        24 => 25,
        25 => 20,
        _ => -1,
    }
}
/// Read-only short circuit used before constructing a transient fixed-material
/// view for a real CommitCharacterState operation.
pub(crate) fn commit_has_parts(before: &CharacterRecord, next: &Value) -> bool {
    if !before.state_json.contains("\"skill_switch_cn\"") {
        return false;
    }
    let mut row = before.clone();
    row.state_json = next.to_string();
    stored(&row, next).is_some_and(|data| !data.parts.is_empty())
}
/// CommitCharacterState's first source step. Presence is intentionally weaker
/// than UI eligibility: never overwrite a saved register with active_switch.
pub fn prune_missing_on_commit(
    before: &CharacterRecord,
    next: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let next_json = next.to_string();
    if !before.state_json.contains("\"skill_switch_cn\"")
        || !next_json.contains("\"skill_switch_cn\"")
    {
        return Ok(next.clone());
    }
    next.as_object().ok_or_else(invalid)?;
    let mut row = before.clone();
    row.state_json = next_json;
    let Some(mut data) = stored(&row, next) else {
        return Ok(next.clone());
    };
    if data.parts.is_empty() {
        return Ok(next.clone());
    }
    let inventory = bag(next, now);
    let equipment = equipment(next, now);
    let outfits = avatar_inventory::read_bag(next);
    let worn = avatar_inventory::read_worn(next);
    let pets = crate::pet_inventory::read_pets(&row)?;
    let count = data.parts.len();
    data.parts.retain(|part| match part.list {
        0 => inventory.iter().any(|&(slot, item, count)| {
            slot == i32::from(part.slot) && item == part.item && count == 1
        }),
        1 => outfits.iter().any(|a| {
            a.slot == i32::from(part.slot)
                && a.item == part.item
                && a.started == part.mark
                && a.period == part.period
                && a.ability == part.ability
                && a.count == 1
        }),
        3 if part.target <= 10 => worn.iter().any(|a| {
            a.slot == i32::from(part.slot)
                && a.item == part.item
                && a.started == part.mark
                && a.period == part.period
                && a.ability == part.ability
        }),
        3 if part.target != 26 => equipment
            .iter()
            .any(|&(slot, item)| slot == internal_slot(part.slot) && item == part.item),
        7 | 3 => pets.iter().any(|pet| {
            pet.slot
                == if part.list == 3 {
                    1000
                } else {
                    i32::from(part.slot)
                }
                && i64::from(pet.serial) == part.mark
                && i64::from(pet.item) == part.item
        }),
        _ => false,
    });
    if data.parts.len() == count {
        return Ok(next.clone());
    }
    let mut result = next.clone();
    if data.skill == 0 && data.parts.is_empty() {
        result
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("skill_switch_cn");
    } else {
        result["skill_switch_cn"] = serde_json::to_value(data).map_err(|_| invalid())?;
    }
    Ok(result)
}

/// Original C1421 uses the selected role's active instances, not item IDs
/// supplied by the client. An equal active selection returns the original raw
/// row without a CAS, even when inactive legacy parts exist.
pub enum SwitchSetPlan {
    Rejected(&'static str),
    Unchanged(SwitchLoadout),
    Changed(CharacterRecord),
}
pub const SET_TOWN_ERROR: &str = "请在城镇打开 Buff 强化窗口重新选择。";
pub const SET_SKILL_ERROR: &str = "请选择已学习的本职业强化技能。";
pub const SET_DATA_ERROR: &str = "强化登记数据不可用，已保留原设置。";
pub const SET_PART_ERROR: &str = "请先选择强化技能，再登记对应部位的可用装备、装扮或宠物。";
pub const SET_SAVE_ERROR: &str = "物品或角色状态已变化，请重新打开强化窗口。";
pub fn plan_set(
    row: &CharacterRecord,
    body: &[u8],
    now: i64,
    growth_contract: bool,
) -> Result<SwitchSetPlan, StoreError> {
    if body.len() != 6 {
        return Ok(SwitchSetPlan::Rejected(SET_TOWN_ERROR));
    }
    let skill = u16::from_le_bytes([body[0], body[1]]);
    let (target, list) = (body[2], body[3]);
    let slot = u16::from_le_bytes([body[4], body[5]]);
    let mut state = row.state()?;
    let catalog = SkillSwitchCatalog::pinned()?;
    let branch = if skill == 0 {
        0
    } else {
        grow(row, &state)? & 15
    };
    if skill != 0
        && !(catalog
            .supports
            .get(&row.job)
            .and_then(|branches| branches.get(&branch))
            .is_some_and(|ids| ids.contains(&skill))
            && learned(row, &state)?
                .get(&i32::from(skill))
                .copied()
                .unwrap_or(0)
                > 0)
    {
        return Ok(SwitchSetPlan::Rejected(SET_SKILL_ERROR));
    }
    let Some(raw) = stored(row, &state) else {
        return Ok(SwitchSetPlan::Rejected(SET_DATA_ERROR));
    };
    let old = active_switch(row, now, growth_contract)?;
    let remove = list == 49 && slot == u16::MAX;
    let mut parts = old.parts.clone();
    if target == 38 {
        if !remove {
            return Ok(SwitchSetPlan::Rejected(SET_DATA_ERROR));
        }
    } else {
        if !matches!(target,0..=10|12..=23|25|26) {
            return Ok(SwitchSetPlan::Rejected(SET_DATA_ERROR));
        }
        if remove {
            parts.retain(|p| p.target != target);
        } else {
            if skill == 0 || old.skill != skill {
                return Ok(SwitchSetPlan::Rejected(SET_PART_ERROR));
            }
            let requested = SwitchPart {
                target,
                list,
                slot,
                ..Default::default()
            };
            let Some(p) = actual_part(catalog, row, &state, &requested, now, growth_contract)?
            else {
                return Ok(SwitchSetPlan::Rejected(SET_PART_ERROR));
            };
            parts.retain(|v| v.target != target);
            parts.push(p);
        }
    }
    parts.sort_by_key(|p| p.target);
    let next = SwitchLoadout { skill, parts };
    if old == next && raw.skill == skill {
        return Ok(SwitchSetPlan::Unchanged(old));
    }
    if next.skill == 0 && next.parts.is_empty() {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("skill_switch_cn");
    } else {
        state["skill_switch_cn"] = serde_json::to_value(next).map_err(|_| invalid())?;
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(SwitchSetPlan::Changed(next))
}

/// Original SwitchPacket delta; the full selector N1361 wins whenever the
/// currently usable skill changes. N1360 removes absent targets first and
/// adds changed/new references without removing a replaced target.
pub fn change_packet(
    previous: &SwitchLoadout,
    current: &SwitchLoadout,
) -> Result<Option<(u16, Vec<u8>)>, StoreError> {
    if previous.skill != current.skill {
        return Ok(Some((1361, inventory_body(current)?)));
    }
    let mut updates = vec![];
    for old in &previous.parts {
        if !current.parts.iter().any(|p| p.target == old.target) {
            updates.extend([0, old.target, 49, 255, 255]);
        }
    }
    for p in &current.parts {
        if !previous.parts.contains(p) {
            updates.extend([1, p.target, p.list]);
            updates.extend(p.slot.to_le_bytes());
        }
    }
    if updates.is_empty() {
        return Ok(None);
    }
    let count = u8::try_from(updates.len() / 5).map_err(|_| invalid())?;
    let mut body = vec![count];
    body.extend(updates);
    Ok(Some((1360, body)))
}

#[cfg(test)]
mod c1_aurora_tests {
    use super::*;

    fn role(job: u8) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "aurora_fixture".into(),
            slot: 0,
            name: "Aurora".into(),
            level: 1,
            job,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn c1_four_auroras_allow_all_sixteen_jobs_without_changing_parts() {
        let catalog = SkillSwitchCatalog::pinned().unwrap();
        for item in 401590160..=401590163 {
            assert_eq!(catalog.avatar_slot(item), Some(9));
            for job in 0..16 {
                for ability in [-1, 0, 1, 7, 255, i32::MAX] {
                    assert!(catalog.avatar_allowed(&role(job), item, 9, ability));
                    for target in [0, 8, 10, 24] {
                        assert!(!catalog.avatar_allowed(&role(job), item, target, ability));
                    }
                }
            }
            assert!(!catalog.avatar_allowed(&role(16), item, 9, 0));
        }
    }

    #[test]
    fn c1_aurora_overlay_preserves_all_other_historical_avatar_rules() {
        let catalog = SkillSwitchCatalog::pinned().unwrap();
        for (&item, rule) in &catalog.avatars {
            if (401590160..=401590163).contains(&item)
                || (matches!(item, 113590008 | 113590009)
                    && crate::game::collection95::extra_avatar(item)
                        .is_some_and(|v| v.1 == u16::MAX))
            {
                continue;
            }
            let target = u8::try_from(rule.slot).unwrap();
            for job in 0..16 {
                for ability in [-1, 0, 7, 255] {
                    let old = rule.jobs & (1 << job) != 0
                        && rule
                            .options
                            .as_ref()
                            .is_none_or(|options| options.contains(&ability));
                    assert_eq!(
                        catalog.avatar_allowed(&role(job), item, target, ability),
                        old,
                        "unchanged item={item} job={job} ability={ability}"
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "fresh C1 aurora metadata, explicit isolated Source runner"]
    fn actual_csharp_c1_aurora_qualification() {
        let path = std::env::var("CSHARP_AURORA_SOURCE_JSON").unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
        let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        let rows = source["Qualification"].as_array().unwrap();
        assert_eq!(rows.len(), 384);
        let catalog = SkillSwitchCatalog::pinned().unwrap();
        let mut seen = BTreeSet::new();
        for value in rows {
            let item = value["Item"].as_i64().unwrap();
            let job = u8::try_from(value["Job"].as_u64().unwrap()).unwrap();
            let ability = i32::try_from(value["Ability"].as_i64().unwrap()).unwrap();
            assert!((401590160..=401590163).contains(&item) && job < 16);
            assert!(seen.insert((item, job, ability)));
            assert_eq!(
                catalog.avatar_allowed(&role(job), item, 9, ability),
                value["Allowed"].as_bool().unwrap()
            );
            assert_eq!(value["Part"], 9);
        }
        println!("NATIVE_C1_AURORA_QUALIFICATION_PASS rows=384");
    }
}
