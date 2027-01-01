//! Complete selection-time skill plan from the pinned original source tables.
//! This returns a character plan; the entry transaction performs the SQL write.
use crate::{
    premium_state::PremiumView,
    store::{CharacterRecord, StoreError},
};
use dof100_domain::{
    native_awakening_source_metadata::{raw_awakening_profile, raw_awakening_skill_cell},
    native_initial_skill_source_metadata::raw_initial_skill_source_group,
    native_skill_source_metadata::original_skill_source_metadata,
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedSkill {
    pub id: i32,
    pub rank: i32,
    pub slot: i32,
}
#[derive(Clone, Debug)]
pub struct SkillDef {
    pub costs: Vec<i32>,
    pub required_level: i32,
    pub interval: i32,
    pub grow_max0: i32,
    pub prereq: Vec<i32>,
    pub uses_tp: bool,
    pub active: bool,
}
impl SkillDef {
    pub fn cost(&self, rank: i32) -> i32 {
        self.costs[((rank - 1) as usize).min(self.costs.len() - 1)]
    }
    pub fn cap(&self, level: i32) -> i32 {
        if level < self.required_level {
            0
        } else {
            let mut cap = self.grow_max0.min(255);
            if self.interval != 0 {
                cap = cap.min(1 + (level - self.required_level) / self.interval);
            }
            cap
        }
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ExpertCatalog {
    exp: Vec<i32>,
    limits: Vec<i32>,
    auto_enchant: Vec<[i32; 2]>,
    recipes: BTreeMap<i32, i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ReconcileCatalog {
    schema: u8,
    source_commit: String,
    skill_blob: String,
    initial_blob: String,
    profile_blob: String,
    cap_blob: String,
    pub skill_ids: BTreeMap<u8, Vec<u16>>,
    has_branches: Vec<Vec<bool>>,
    profile_order: Vec<[u8; 3]>,
    base_initial: Vec<[i32; 3]>,
    required_stages: BTreeMap<u8, BTreeMap<u8, BTreeMap<u16, i32>>>,
    reductions: BTreeMap<u8, BTreeMap<u16, [i32; 2]>>,
    first_awakening: Vec<Vec<i32>>,
    basic_attack: i32,
    discount_quests: BTreeSet<u32>,
    expert: ExpertCatalog,
    #[serde(skip)]
    tp: BTreeMap<u8, BTreeMap<u16, Vec<i32>>>,
}
impl ReconcileCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<ReconcileCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let mut data: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/premium-reconcile-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if data.schema != 1
                || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || data.skill_blob != "88fc139f4d90a08f2ab40cfacc92f8d06305a315"
                || data.initial_blob != "ed772037e0d71df76f68483c576096b0c4b3df98"
                || data.profile_blob != "2a27044d3a4052caf2a779ac3ae98c149afa40a5"
                || data.cap_blob != "7e7fcd95eabf65edea6a08b174f19c22f5e686a9"
                || data.skill_ids.len() != 16
                || data.has_branches.len() != 16
                || data.profile_order.len() != 195
                || data.first_awakening.len() != 16
                || data.basic_attack != 174
            {
                return Err(invalid());
            }
            let tp: Value =
                serde_json::from_slice(include_bytes!("../resources/native-entry/tp-costs.json"))
                    .map_err(|_| invalid())?;
            if tp["Commit"] != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f" {
                return Err(invalid());
            }
            data.tp = serde_json::from_value(tp["Rows"].clone()).map_err(|_| invalid())?;
            Ok(data)
        })
        .as_ref()
        .map_err(|e| *e)
    }
    pub fn metadata() -> Result<Value, StoreError> {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/premium-reconcile-catalog.json"
        ))
        .map_err(|_| invalid())
    }
    pub fn has_branch(&self, job: u8, branch: u8) -> bool {
        self.has_branches
            .get(usize::from(job))
            .and_then(|v| v.get(usize::from(branch)))
            .copied()
            .unwrap_or(false)
    }
    pub fn awakening(&self, job: u8, grow: u8) -> i32 {
        if !(1..=3).contains(&(grow >> 4)) {
            return 0;
        }
        self.first_awakening
            .get(usize::from(job))
            .and_then(|v| v.get(usize::from(grow & 15)))
            .copied()
            .unwrap_or(0)
    }
    pub fn definition(&self, job: u8, id: i32, grow: u8) -> Option<SkillDef> {
        let id = u16::try_from(id).ok()?;
        let raw = original_skill_source_metadata(job, id).ok()?;
        let branch = grow & 15;
        if branch > 5 {
            return None;
        }
        let mut cap = if raw.growth.is_empty() {
            raw.maximum.first().copied().unwrap_or(0)
        } else {
            raw.growth.get(usize::from(branch)).copied().unwrap_or(0)
        } as i32;
        let required = i32::from(raw.required.first().copied().unwrap_or(1));
        let stage = grow >> 4;
        let maximum = raw_awakening_skill_cell(job, id, branch, stage);
        if let Some(value) = maximum {
            cap = i32::from(value);
        } else if stage == 0
            && raw.growth.is_empty()
            && raw_awakening_skill_cell(job, id, branch, 1).is_some()
        {
            cap = 0;
        }
        let required_stage = self
            .required_stages
            .get(&job)
            .and_then(|v| v.get(&branch))
            .and_then(|v| v.get(&id))
            .copied()
            .unwrap_or(0);
        if i32::from(stage) < required_stage {
            cap = 0;
        }
        if maximum.is_none()
            && required >= 50
            && i32::from(stage)
                < if required >= 95 {
                    3
                } else if required >= 75 {
                    2
                } else {
                    1
                }
            && raw.growth.contains(&0)
        {
            cap = 0;
        }
        let tp = self
            .tp
            .get(&job)
            .and_then(|v| v.get(&id))
            .filter(|v| !v.is_empty());
        let costs = tp.cloned().unwrap_or_else(|| {
            if raw.cost.is_empty() {
                vec![0]
            } else {
                raw.cost.iter().map(|v| i32::from(*v)).collect()
            }
        });
        Some(SkillDef {
            costs,
            required_level: required,
            interval: i32::from(raw.interval.first().copied().unwrap_or(0)),
            grow_max0: cap,
            prereq: raw.prerequisites.iter().map(|v| i32::from(*v)).collect(),
            uses_tp: tp.is_some(),
            active: raw.active,
        })
    }
    fn grant(
        &self,
        skills: &mut Vec<LearnedSkill>,
        job: u8,
        grow: u8,
        level: i32,
    ) -> Result<(), StoreError> {
        let branch = grow & 15;
        let common = raw_initial_skill_source_group(job, 0)
            .map(|g| g.triples)
            .unwrap_or(&[]);
        let extra = if branch == 0 {
            &[][..]
        } else {
            raw_initial_skill_source_group(job, branch)
                .map(|g| g.triples)
                .unwrap_or(&[])
        };
        let mut grants = Vec::new();
        for row in common {
            if row[1] > 0
                && !extra
                    .iter()
                    .any(|v| v[0] == row[0] && v[1] == 0 && i32::from(v[2]) <= level)
            {
                grants.push(*row);
            }
        }
        grants.extend(extra.iter().filter(|row| row[1] > 0).copied());
        for &[profile_job, profile_branch, stage] in &self.profile_order {
            if profile_job == job && profile_branch == branch && stage <= grow >> 4 {
                let profile = raw_awakening_profile(job, branch, stage).map_err(|_| invalid())?;
                grants.extend(profile.skills.iter().copied());
            }
        }
        let mut used = skills.iter().map(|s| s.slot).collect::<BTreeSet<_>>();
        for row in grants {
            let id = i32::from(row[0]);
            let rank = i32::from(row[1]);
            let existing = skills.iter().position(|s| s.id == id);
            if i32::from(row[2]) > level || existing.is_some_and(|at| skills[at].rank >= rank) {
                continue;
            }
            let Some(def) = self.definition(job, id, grow) else {
                continue;
            };
            let slot = if let Some(at) = existing {
                skills[at].slot
            } else {
                let active = if def.active {
                    (0..14).find(|n| !used.contains(n))
                } else {
                    None
                };
                active
                    .or_else(|| (102..=254).find(|n| !used.contains(n)))
                    .ok_or_else(invalid)?
            };
            used.insert(slot);
            if let Some(at) = existing {
                skills[at] = LearnedSkill { id, rank, slot };
            } else {
                skills.push(LearnedSkill { id, rank, slot });
            }
        }
        Ok(())
    }
    pub fn initial(&self, job: u8, grow: u8, level: i32) -> Result<Vec<LearnedSkill>, StoreError> {
        let mut skills = if job == 0 {
            self.base_initial
                .iter()
                .map(|r| LearnedSkill {
                    id: r[0],
                    rank: r[1],
                    slot: r[2],
                })
                .collect()
        } else {
            Vec::new()
        };
        self.grant(&mut skills, job, grow, level)?;
        Ok(skills)
    }
    fn discounted_cost(&self, enabled: bool, job: u8, id: i32, def: &SkillDef, rank: i32) -> i32 {
        let price = def.cost(rank);
        if !enabled || def.uses_tp {
            return price;
        }
        let reduction = u16::try_from(id)
            .ok()
            .and_then(|id| self.reductions.get(&job).and_then(|v| v.get(&id)))
            .map_or(0, |r| r[usize::from(rank != 1)]);
        (price - reduction).max(0)
    }
    fn enabled(&self, state: &Value) -> bool {
        state
            .get("completed_quests")
            .and_then(Value::as_array)
            .is_some_and(|ids| {
                ids.iter()
                    .filter_map(Value::as_u64)
                    .filter_map(|id| u32::try_from(id).ok())
                    .any(|id| self.discount_quests.contains(&id))
            })
    }
}

fn rank(skills: &[LearnedSkill], id: i32) -> i32 {
    skills.iter().find(|s| s.id == id).map_or(0, |s| s.rank)
}
fn stored(state: &Value) -> Vec<LearnedSkill> {
    let mut found: Vec<LearnedSkill> = Vec::new();
    let Some(rows) = state.get("skills").and_then(Value::as_array) else {
        return found;
    };
    for row in rows {
        let Some(row) = row.as_array().filter(|r| r.len() == 3) else {
            continue;
        };
        let Some([id, rank, slot]) = row
            .iter()
            .map(|v| v.as_i64().and_then(|v| i32::try_from(v).ok()))
            .collect::<Option<Vec<_>>>()
            .and_then(|v| <[i32; 3]>::try_from(v).ok())
        else {
            continue;
        };
        if id <= 0 || rank < 0 || slot < 0 {
            continue;
        }
        let value = LearnedSkill { id, rank, slot };
        if let Some(at) = found.iter().position(|s| s.id == id) {
            found[at] = value;
        } else {
            found.push(value);
        }
    }
    found
}
fn spent(state: &Value) -> i64 {
    state
        .get("sp_spent")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0)
}
fn expert_skill(id: i32) -> bool {
    (191..=194).contains(&id)
}
fn fixed_rank(id: i32, learned: i32, awakening: i32, level: i32, contract: bool) -> i32 {
    if learned <= 0 {
        return 0;
    }
    let level = level.clamp(1, 100);
    if id == 174 {
        return level;
    }
    if awakening == 0 || id != awakening || level < 50 {
        return learned;
    }
    1 + (level + if contract { 5 } else { 0 } - 50) / 5
}

impl ReconcileCatalog {
    fn reprice(
        &self,
        row: &CharacterRecord,
        state: &Value,
        previous: &[LearnedSkill],
        grow: u8,
    ) -> Result<i64, StoreError> {
        let saved = spent(state);
        if saved == 0 {
            return Ok(0);
        }
        let floors = self.initial(row.job, grow, i32::from(row.level))?;
        let known = if previous.is_empty() {
            floors.as_slice()
        } else {
            previous
        };
        let mut full = 0i64;
        let mut reduced = 0i64;
        for skill in known {
            if expert_skill(skill.id) {
                continue;
            }
            let Some(def) = self.definition(row.job, skill.id, grow) else {
                return Ok(saved);
            };
            if skill.rank > 255 {
                return Ok(saved);
            }
            if def.uses_tp {
                continue;
            }
            for rank in rank(&floors, skill.id) + 1..=skill.rank {
                full = full.wrapping_add(i64::from(def.cost(rank)));
                reduced = reduced.wrapping_add(i64::from(
                    self.discounted_cost(true, row.job, skill.id, &def, rank),
                ));
            }
        }
        Ok(if full == saved { reduced } else { saved })
    }
    fn branch_limits(
        &self,
        row: &CharacterRecord,
        grow: u8,
        skills: &mut Vec<LearnedSkill>,
        views: (&[LearnedSkill], &[LearnedSkill]),
        spent: i64,
        policy: (bool, bool),
    ) -> i64 {
        let (discount, legacy) = policy;
        let (shared, floors) = views;
        let awakening = self.awakening(row.job, grow);
        let protected = |id| id == self.basic_attack || id == awakening || expert_skill(id);
        let level = i32::from(row.level);
        let branch = grow & 15;
        let mut targets = BTreeMap::<i32, i32>::new();
        for skill in skills.iter() {
            if protected(skill.id) {
                continue;
            }
            let Some(current) = self.definition(row.job, skill.id, grow) else {
                continue;
            };
            let cap = current.grow_max0.max(rank(floors, skill.id));
            if skill.rank <= cap && skill.rank > 0 {
                continue;
            }
            let Some(before) = self.definition(row.job, skill.id, 0) else {
                continue;
            };
            if before.grow_max0 <= cap
                || skill.rank > rank(shared, skill.id).max(before.cap(level + 5))
            {
                continue;
            }
            if branch != grow
                && self
                    .definition(row.job, skill.id, branch)
                    .map(|d| d.grow_max0)
                    != Some(current.grow_max0)
            {
                continue;
            }
            if skill.rank > cap || skill.rank == 0 && cap == 0 {
                targets.insert(skill.id, cap);
            }
        }
        if targets.is_empty() {
            return spent;
        }
        loop {
            let mut changed = false;
            for skill in skills.iter() {
                let floor = rank(floors, skill.id);
                if protected(skill.id)
                    || targets.get(&skill.id).copied().unwrap_or(skill.rank) <= floor
                {
                    continue;
                }
                let Some(def) = self.definition(row.job, skill.id, grow) else {
                    continue;
                };
                if skill.rank > 255 {
                    continue;
                }
                for pair in def.prereq.chunks_exact(2) {
                    if targets
                        .get(&pair[0])
                        .is_some_and(|remaining| *remaining < pair[1])
                        && rank(skills, pair[0]) >= pair[1]
                    {
                        targets.insert(skill.id, floor);
                        changed = true;
                        break;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        let mut refund = 0i64;
        for (&id, &target) in &targets {
            let Some(def) = self.definition(row.job, id, 0) else {
                continue;
            };
            if def.uses_tp {
                continue;
            }
            for rank in rank(shared, id).max(target) + 1..=rank(skills, id) {
                refund = refund.wrapping_add(i64::from(
                    self.discounted_cost(discount, row.job, id, &def, rank),
                ));
            }
        }
        if refund > spent {
            return spent;
        }
        if legacy && refund > 0 {
            let mut accounted = 0i64;
            for skill in skills.iter() {
                if expert_skill(skill.id) {
                    continue;
                }
                let Some(def) = self.definition(row.job, skill.id, grow) else {
                    return spent;
                };
                if skill.rank > 255 {
                    return spent;
                }
                if def.uses_tp {
                    continue;
                }
                for rank in rank(shared, skill.id).max(rank(floors, skill.id)) + 1..=skill.rank {
                    accounted = accounted.wrapping_add(i64::from(
                        self.discounted_cost(discount, row.job, skill.id, &def, rank),
                    ));
                }
            }
            if accounted != spent {
                return spent;
            }
        }
        for (id, target) in targets {
            if target == 0 {
                skills.retain(|s| s.id != id);
            } else if let Some(skill) = skills.iter_mut().find(|s| s.id == id) {
                skill.rank = target;
            }
        }
        spent.wrapping_sub(refund)
    }
    fn trim(
        &self,
        job: u8,
        id: i32,
        def: &SkillDef,
        target: i32,
        discount: bool,
        state: (&mut Vec<LearnedSkill>, &mut i64, &mut BTreeSet<i32>),
    ) {
        let (skills, spent, trimmed) = state;
        let Some(skill) = skills.iter().find(|s| s.id == id).cloned() else {
            return;
        };
        if target >= skill.rank {
            return;
        }
        if !def.uses_tp {
            for rank in target + 1..=skill.rank {
                *spent = spent.wrapping_sub(i64::from(
                    self.discounted_cost(discount, job, id, def, rank),
                ));
            }
        }
        if target == 0 {
            skills.retain(|s| s.id != id);
        } else if let Some(skill) = skills.iter_mut().find(|s| s.id == id) {
            skill.rank = target;
        }
        trimmed.insert(id);
    }
    pub(crate) fn refresh_expert(&self, state: &mut Value, level: i32) -> Result<bool, StoreError> {
        let Some(expert) = state.get_mut("expert_job").and_then(Value::as_object_mut) else {
            return Ok(false);
        };
        let number = |key: &str| {
            expert
                .get(key)
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
        };
        let (Some(id), Some(old), Some(exp)) = (number("id"), number("level"), number("exp"))
        else {
            return Ok(false);
        };
        if !(1..=4).contains(&id)
            || level < self.expert.limits[0]
            || !(1..=11).contains(&old)
            || exp < 0
            || exp > *self.expert.exp.last().ok_or_else(invalid)?
        {
            return Ok(false);
        }
        let limit = (self
            .expert
            .limits
            .iter()
            .filter(|min| level >= **min)
            .count() as i32)
            .max(1);
        let current = limit.min(
            1 + self
                .expert
                .exp
                .iter()
                .filter(|threshold| exp >= **threshold)
                .count() as i32,
        );
        if current < old {
            return Ok(false);
        }
        let mut changed = old != current;
        if changed {
            expert.insert("level".to_owned(), json!(current));
        }
        if id == 1 {
            let machine = expert
                .get("machine_level")
                .filter(|v| !v.is_null())
                .map_or(Ok(0), |v| {
                    v.as_i64()
                        .and_then(|v| i32::try_from(v).ok())
                        .ok_or_else(invalid)
                })?;
            if machine < current {
                expert.insert("machine_level".to_owned(), json!(current));
                changed = true;
            }
        }
        if let Some(recipes) = expert.get_mut("recipes").and_then(Value::as_array_mut) {
            let mut grant = |recipe: i32| {
                if recipe <= 0
                    || recipes.len() >= 255
                    || recipes.iter().any(|v| {
                        v.as_i64()
                            .and_then(|v| i32::try_from(v).ok())
                            .is_none_or(|value| value == recipe)
                    })
                {
                    return;
                }
                recipes.push(json!(recipe));
                changed = true;
            };
            if id == 1 {
                for &[rank, recipe] in &self.expert.auto_enchant {
                    if current >= rank {
                        grant(recipe);
                    }
                }
            } else if matches!(id, 2 | 4) {
                grant(self.expert.recipes.get(&id).copied().unwrap_or(0));
            }
        }
        Ok(changed)
    }
}

fn write_skills(state: &mut Value, skills: &[LearnedSkill], spent: i64) {
    let mut rows = skills
        .iter()
        .map(|s| [s.id, s.rank, s.slot])
        .collect::<Vec<_>>();
    rows.sort_by_key(|r| r[0]);
    state["skills"] = json!(rows);
    state["sp_spent"] = json!(spent.max(0));
}

/// Explicit ordinary first-branch choice. Unlike legacy login reconciliation,
/// this is the authoritative transition that earns free rank overlap and
/// branch-cap refunds. It never selects an event character or creates mail.
pub(crate) fn ordinary_select_branch(
    row: &CharacterRecord,
    branch: u8,
) -> Result<Option<CharacterRecord>, StoreError> {
    let mut state = row.state()?;
    let old = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or_else(invalid)?;
    let data = ReconcileCatalog::pinned()?;
    if old != 0 || branch == 0 || !data.has_branch(row.job, branch) || matches!(row.job, 9 | 10) {
        return Ok(None);
    }
    let mut skills = stored(&state);
    let mut balance = state
        .get("sp_spent")
        .map_or(Ok(0), |v| v.as_i64().ok_or_else(invalid))?;
    let level = i32::from(row.level);
    if skills.is_empty() {
        skills = data.initial(row.job, branch, level)?;
    } else {
        let previous = data.initial(row.job, 0, level)?;
        let floors = data.initial(row.job, branch, level)?;
        let discount = data.enabled(&state);
        balance = data.branch_limits(
            row,
            branch,
            &mut skills,
            (&previous, &floors),
            balance,
            (discount, false),
        );
        for floor in &floors {
            let Some(known) = skills.iter().find(|s| s.id == floor.id) else {
                continue;
            };
            let start = rank(&previous, floor.id);
            let end = known.rank.min(floor.rank);
            if start >= end {
                continue;
            }
            let Some(def) = data.definition(row.job, floor.id, 0).filter(|d| !d.uses_tp) else {
                continue;
            };
            for learned in start + 1..=end {
                balance = balance.wrapping_sub(i64::from(
                    data.discounted_cost(discount, row.job, floor.id, &def, learned),
                ));
            }
        }
        data.grant(&mut skills, row.job, branch, level)?;
    }
    state["grow_type"] = json!(branch);
    write_skills(&mut state, &skills, balance);
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(next))
}

/// Original GrantGrowthSkills for an explicit first/second awakening. Unlike
/// selection reconciliation this refunds only new free floor overlap, using
/// the old career's definitions, and never trims expired contracted ranks.
pub(crate) fn grant_awakening_stage(
    row: &CharacterRecord,
    next_grow: u8,
) -> Result<CharacterRecord, StoreError> {
    let before = crate::completion_projection::grow(row)?;
    if !(1..=2).contains(&(next_grow >> 4))
        || next_grow & 15 != before & 15
        || next_grow >> 4 != (before >> 4) + 1
    {
        return Err(invalid());
    }
    let mut state = row.state()?;
    let data = ReconcileCatalog::pinned()?;
    if data.has_branch(row.job, next_grow & 15) {
        let level = i32::from(row.level);
        let mut skills = stored(&state);
        let mut spent = state
            .get("sp_spent")
            .filter(|v| !v.is_null())
            .map_or(Ok(0), |v| v.as_i64().ok_or_else(invalid))?;
        if skills.is_empty() {
            skills = data.initial(row.job, next_grow, level)?;
        } else {
            let previous = data.initial(row.job, before, level)?;
            let floors = data.initial(row.job, next_grow, level)?;
            let mut discount = false;
            if let Some(quests) = state.get("completed_quests").and_then(Value::as_array) {
                for value in quests {
                    if value.is_null() {
                        continue;
                    }
                    let id = value
                        .as_u64()
                        .and_then(|id| u32::try_from(id).ok())
                        .ok_or_else(invalid)?;
                    if data.discount_quests.contains(&id) {
                        discount = true;
                        break;
                    }
                }
            }
            for floor in &floors {
                let Some(known) = skills.iter().find(|skill| skill.id == floor.id) else {
                    continue;
                };
                let start = rank(&previous, floor.id);
                let end = known.rank.min(floor.rank);
                if start >= end {
                    continue;
                }
                let Some(def) = data
                    .definition(row.job, floor.id, before)
                    .filter(|def| !def.uses_tp)
                else {
                    continue;
                };
                for learned in start + 1..=end {
                    spent = spent.wrapping_sub(i64::from(
                        data.discounted_cost(discount, row.job, floor.id, &def, learned),
                    ));
                }
            }
            data.grant(&mut skills, row.job, next_grow, level)?;
        }
        write_skills(&mut state, &skills, spent);
    }
    state["grow_type"] = json!(next_grow);
    let mut result = row.clone();
    result.state_json = state.to_string();
    Ok(result)
}

fn stage86_ceiling() -> Result<u64, StoreError> {
    dof100_domain::native_level_progression::experience_for_level(86).map_err(|_| invalid())
}

pub(crate) fn stage86_remaining(row: &CharacterRecord) -> Result<u64, StoreError> {
    if row.level >= 86 {
        return Ok(0);
    }
    Ok(stage86_ceiling()?.saturating_sub(row.effective_experience()?))
}

/// Apply after all multipliers, before publishing rewards or debiting a consumable.
pub(crate) fn stage86_xp(row: &CharacterRecord, amount: u64) -> Result<u64, StoreError> {
    if crate::campaign86::configured()?.is_none() {
        return Ok(amount);
    }
    Ok(amount.min(stage86_remaining(row)?))
}

/// Original WithExpAndLevel, after the caller has calculated the trusted EXP
/// total and resulting level. This does not perform selection-time repricing.
pub fn grant_growth_experience(
    row: &CharacterRecord,
    total_exp: u64,
    level: u8,
) -> Result<CharacterRecord, StoreError> {
    if !(1..=100).contains(&level) {
        return Err(invalid());
    }
    // Absolute grants must stop before skill floors and profession unlocks.
    // Existing characters above the ceiling keep their level and experience.
    let (total_exp, level) = if crate::campaign86::configured()?.is_some() {
        if row.level >= 86 {
            return Ok(row.clone());
        }
        (
            total_exp
                .min(stage86_ceiling()?)
                .max(row.effective_experience()?),
            level.min(86),
        )
    } else {
        (total_exp, level)
    };
    let mut state = row.state()?;
    let old_level = state.get("level").map_or(Ok(1), |v| {
        v.as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)
    })?;
    if i32::from(level) > old_level {
        let job = state.get("job").map_or(Ok(0), |v| {
            v.as_u64()
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(invalid)
        })?;
        let mut grow = state.get("grow_type").map_or(Ok(0), |v| {
            v.as_u64()
                .and_then(|v| u8::try_from(v).ok())
                .ok_or_else(invalid)
        })?;
        if matches!(job, 9 | 10) && grow & 15 == 1 {
            grow &= 0xf0;
        }
        let catalog = ReconcileCatalog::pinned()?;
        if catalog.has_branch(job, grow & 15) {
            let mut skills = stored(&state);
            let mut balance = state
                .get("sp_spent")
                .map_or(Ok(0), |v| v.as_i64().ok_or_else(invalid))?;
            if skills.is_empty() {
                skills = catalog.initial(job, grow, i32::from(level))?;
            } else {
                let previous = catalog.initial(job, grow, old_level)?;
                let floors = catalog.initial(job, grow, i32::from(level))?;
                let discount = catalog.enabled(&state);
                for floor in &floors {
                    let Some(known) = skills.iter().find(|skill| skill.id == floor.id) else {
                        continue;
                    };
                    let start = rank(&previous, floor.id);
                    let end = known.rank.min(floor.rank);
                    if start >= end {
                        continue;
                    }
                    let Some(def) = catalog
                        .definition(job, floor.id, grow)
                        .filter(|d| !d.uses_tp)
                    else {
                        continue;
                    };
                    for learned in start + 1..=end {
                        balance = balance.wrapping_sub(i64::from(
                            catalog.discounted_cost(discount, job, floor.id, &def, learned),
                        ));
                    }
                }
                catalog.grant(&mut skills, job, grow, i32::from(level))?;
            }
            write_skills(&mut state, &skills, balance);
        }
        catalog.refresh_expert(&mut state, i32::from(level))?;
    }
    state["exp"] = json!(total_exp);
    state["level"] = json!(level);
    let mut result = row.clone();
    result.level = level;
    if state != row.state()? {
        result.state_json = state.to_string();
    }
    Ok(result)
}

fn completion_slot_bits() -> Result<&'static BTreeMap<u32, i32>, StoreError> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Catalog {
        schema: u8,
        commit: String,
        rows: Vec<Slot>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Slot {
        id: u32,
        equip_slot_bit: i32,
    }
    static BITS: OnceLock<Result<BTreeMap<u32, i32>, StoreError>> = OnceLock::new();
    BITS.get_or_init(|| {
        let catalog: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if catalog.schema != 1 || catalog.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f" {
            return Err(invalid());
        }
        let bits = catalog
            .rows
            .into_iter()
            .filter(|row| matches!(row.id, 649 | 650 | 2636))
            .map(|row| (row.id, row.equip_slot_bit))
            .collect::<BTreeMap<_, _>>();
        if bits.len() != 3 {
            return Err(invalid());
        }
        Ok(bits)
    })
    .as_ref()
    .map_err(|error| *error)
}

/// Only the original persisted terminal quest IDs contribute slot bits.
/// This projection neither adds quest IDs nor checks or creates eligibility.
fn completion_slot_projection(before: i32, completed: &[u32]) -> Result<i32, StoreError> {
    let mut slots = before;
    for (&terminal, &bit) in completion_slot_bits()? {
        if completed.contains(&terminal) {
            slots |= bit;
        }
    }
    Ok(slots)
}

/// Source ReconcileCompletionTickets: retain actual completion receipts and
/// grant current-career floors without repeating selection-time skill refunds.
pub fn reconcile_completion(row: &CharacterRecord) -> Result<CharacterRecord, StoreError> {
    let mut state = row.state()?;
    state.as_object().ok_or_else(invalid)?;
    let complete = crate::quests::ids(&state, "completed_quests")?;
    let mut excluded = complete.iter().copied().collect::<BTreeSet<_>>();
    let accepted = crate::quests::accepted_ids(&state)?
        .into_iter()
        .filter(|id| excluded.insert(*id))
        .collect::<Vec<_>>();
    let before_slots = state
        .get("ex_equip_slot_stat")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0);
    let slots = completion_slot_projection(before_slots, &complete)?;
    let mut grow = state.get("grow_type").map_or(Ok(0), |value| {
        value
            .as_u64()
            .and_then(|value| u8::try_from(value).ok())
            .ok_or_else(invalid)
    })?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    let catalog = ReconcileCatalog::pinned()?;
    let mut skills = stored(&state);
    if skills.is_empty() {
        skills = catalog.initial(row.job, grow, i32::from(row.level))?;
    }
    catalog.grant(&mut skills, row.job, grow, i32::from(row.level))?;
    let balance = spent(&state);
    state["accepted_quests"] = json!(accepted);
    state["completed_quests"] = json!(complete);
    write_skills(&mut state, &skills, balance);
    if slots != before_slots {
        state["ex_equip_slot_stat"] = json!(slots);
    }
    let mut planned = row.clone();
    planned.state_json = state.to_string();
    Ok(planned)
}

pub fn reconcile_growth(
    row: &CharacterRecord,
    premium: &PremiumView,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let state = row.state()?;
    state.as_object().ok_or_else(invalid)?;
    let mut grow = state.get("grow_type").map_or(Ok(0), |v| {
        v.as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or_else(invalid)
    })?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    let data = ReconcileCatalog::pinned()?;
    if !data.has_branch(row.job, grow & 15) {
        return Ok(row.clone());
    }
    let previous = stored(&state);
    let level = i32::from(row.level);
    let floors = data.initial(row.job, grow, level)?;
    let mut skills = if previous.is_empty() {
        floors.clone()
    } else {
        previous.clone()
    };
    data.grant(&mut skills, row.job, grow, level)?;
    let discount = data.enabled(&state);
    let mut balance = if discount {
        data.reprice(row, &state, &previous, grow)?
    } else {
        spent(&state)
    };
    if grow & 15 != 0 {
        balance = data.branch_limits(
            row,
            grow,
            &mut skills,
            (&data.initial(row.job, 0, level)?, &floors),
            balance,
            (discount, true),
        );
    }
    if premium.skill_contract_expired(now) {
        let contracted = skills.clone();
        let awakening = data.awakening(row.job, grow);
        let protected = |id| id == data.basic_attack || id == awakening || expert_skill(id);
        let mut trimmed = BTreeSet::new();
        if awakening > 0 && contracted.iter().any(|s| s.id == awakening) {
            trimmed.insert(awakening);
        }
        for skill in &contracted {
            if protected(skill.id) {
                continue;
            }
            let Some(def) = data.definition(row.job, skill.id, grow) else {
                continue;
            };
            if skill.rank > def.cap(level + 5) {
                continue;
            }
            data.trim(
                row.job,
                skill.id,
                &def,
                rank(&floors, skill.id).max(def.cap(level)),
                discount,
                (&mut skills, &mut balance, &mut trimmed),
            );
        }
        loop {
            let count = trimmed.len();
            if count == 0 {
                break;
            }
            for id in skills.iter().map(|s| s.id).collect::<Vec<_>>() {
                if protected(id) {
                    continue;
                }
                let Some(def) = data.definition(row.job, id, grow) else {
                    continue;
                };
                for pair in def.prereq.chunks_exact(2) {
                    if !trimmed.contains(&pair[0])
                        || fixed_rank(pair[0], rank(&skills, pair[0]), awakening, level, false)
                            >= pair[1]
                        || fixed_rank(pair[0], rank(&contracted, pair[0]), awakening, level, true)
                            < pair[1]
                    {
                        continue;
                    }
                    data.trim(
                        row.job,
                        id,
                        &def,
                        rank(&floors, id),
                        discount,
                        (&mut skills, &mut balance, &mut trimmed),
                    );
                    break;
                }
            }
            if count == trimmed.len() {
                break;
            }
        }
    }
    let mut used = skills.iter().map(|s| s.slot).collect::<BTreeSet<_>>();
    let mut old = skills
        .iter()
        .filter(|s| s.slot == 255)
        .map(|s| s.id)
        .collect::<Vec<_>>();
    old.sort();
    for id in old {
        let Some(slot) = (102..=254).find(|n| !used.contains(n)) else {
            break;
        };
        skills
            .iter_mut()
            .find(|s| s.id == id)
            .expect("existing skill")
            .slot = slot;
        used.insert(slot);
    }
    let same = balance == spent(&state)
        && skills.len() == previous.len()
        && skills.iter().all(|s| previous.iter().any(|p| s == p));
    let mut next = state.clone();
    if state.get("expert_job").is_some() && data.refresh_expert(&mut next, level)? {
        if !same && skills.len() <= 255 {
            write_skills(&mut next, &skills, balance);
        }
    } else {
        if same || skills.len() > 255 {
            return Ok(row.clone());
        }
        write_skills(&mut next, &skills, balance.max(0));
    }
    let mut planned = row.clone();
    planned.state_json = next.to_string();
    Ok(planned)
}

#[cfg(test)]
mod branch_choice_tests {
    use super::*;

    fn paid() -> CharacterRecord {
        let catalog = ReconcileCatalog::pinned().unwrap();
        let mut skills = catalog.initial(0, 0, 20).unwrap();
        skills.push(LearnedSkill {
            id: 25,
            rank: 2,
            slot: 4,
        });
        let mut state = json!({
            "grow_type": 0,
            "gold": 500,
            "completed_quests": [3145],
            "accepted_quests": []
        });
        write_skills(&mut state, &skills, 30);
        CharacterRecord {
            id: 1,
            account_id: "branch-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 20,
            job: 0,
            state_json: state.to_string(),
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn stage86_xp_clips_after_boost_and_stops_before_updating_skills() {
        use dof100_domain::native_level_progression::experience_for_level;
        let campaign = crate::campaign86::configured().unwrap().is_some();
        let cap = experience_for_level(86).unwrap();
        let mut before = paid();
        before.level = 85;
        let mut state = before.state().unwrap();
        state["level"] = json!(85);
        state["exp"] = json!(cap - 7);
        state["inventory"] = json!([[65, 490710140, 1]]);
        before.state_json = state.to_string();
        assert_eq!(stage86_xp(&before, 6).unwrap(), 6);
        assert_eq!(
            stage86_xp(&before, u64::MAX).unwrap(),
            if campaign { 7 } else { u64::MAX }
        );
        let target = experience_for_level(95).unwrap();
        let jumped = grant_growth_experience(&before, target, 95).unwrap();
        assert_eq!(jumped.level, if campaign { 86 } else { 95 });
        assert_eq!(
            jumped.effective_experience().unwrap(),
            if campaign { cap } else { target }
        );
        let capsule = crate::golden_growth_capsule::Request {
            slot: 65,
            instance: 1,
            original: vec![],
        };
        let use_item =
            crate::golden_growth_capsule::consume(&before, &capsule, 1_800_000_000).unwrap();
        assert_eq!(use_item.is_none(), campaign);
        if campaign {
            let exact = grant_growth_experience(&before, cap, 86).unwrap();
            assert!(jumped == exact);
            assert_eq!(stage86_xp(&exact, 1).unwrap(), 0);
            assert!(grant_growth_experience(&exact, target, 95).unwrap() == exact);
            let mut old = exact;
            old.level = 95;
            let mut old_state = old.state().unwrap();
            old_state["level"] = json!(95);
            old_state["exp"] = json!(target);
            old.state_json = old_state.to_string();
            assert_eq!(stage86_xp(&old, 1).unwrap(), 0);
            assert!(grant_growth_experience(&old, target + 1, 95).unwrap() == old);
        }
    }

    #[test]
    fn explicit_branch_preserves_paid_higher_rank_and_refunds_overlap() {
        let before = paid();
        let next = ordinary_select_branch(&before, 2).unwrap().unwrap();
        let state = next.state().unwrap();
        assert_eq!(state["grow_type"], 2);
        assert_eq!(state["sp_spent"], 15);
        assert_eq!(state["gold"], 500);
        assert!(
            stored(&state)
                .iter()
                .any(|s| s.id == 25 && s.rank == 2 && s.slot == 4)
        );
        assert!(ordinary_select_branch(&next, 2).unwrap().is_none());
        assert!(ordinary_select_branch(&before, 0).unwrap().is_none());
        assert_eq!(before.state().unwrap()["sp_spent"], 30);
    }

    #[test]
    fn explicit_cap_refund_and_legacy_guard_remain_distinct() {
        let before = paid();
        let new = ordinary_select_branch(&before, 5).unwrap().unwrap();
        let state = new.state().unwrap();
        assert_eq!(state["grow_type"], 5);
        assert_eq!(state["sp_spent"], 0);
        assert_eq!(rank(&stored(&state), 25), 0);
        let data = ReconcileCatalog::pinned().unwrap();
        let previous = data.initial(0, 0, 20).unwrap();
        let floors = data.initial(0, 5, 20).unwrap();
        let mut skills = stored(&before.state().unwrap());
        // A mismatched historical ledger cannot prove its old refund.
        let balance = data.branch_limits(
            &before,
            5,
            &mut skills,
            (&previous, &floors),
            31,
            (false, true),
        );
        assert_eq!(balance, 31);
        assert_eq!(rank(&skills, 25), 2);
        let balance = data.branch_limits(
            &before,
            5,
            &mut skills,
            (&previous, &floors),
            31,
            (false, false),
        );
        assert_eq!(balance, 1);
        assert_eq!(rank(&skills, 25), 0);
    }
    #[test]
    fn original_terminal_completion_slot_projection_preserves_existing_bits() {
        // Fixed fd72 AwakeningProfiles.SlotChains plus QuestCatalog bits:
        // 674→649 (1), 675→650 (2), 2635→2636 (16). First steps alone
        // do not set bits. This is detached arithmetic, not role completion.
        assert_eq!(
            completion_slot_bits().unwrap(),
            &BTreeMap::from([(649, 1), (650, 2), (2636, 16)])
        );
        for before in [0, 4, 8, 16, 31] {
            for mask in 0u8..8 {
                let mut completed = vec![674, 675, 2635, 999_999];
                for (index, terminal) in [649, 650, 2636].into_iter().enumerate() {
                    if mask & (1 << index) != 0 {
                        completed.extend([terminal, terminal]);
                    }
                }
                let unchanged = completed.clone();
                let expected = before
                    | if mask & 1 != 0 { 1 } else { 0 }
                    | if mask & 2 != 0 { 2 } else { 0 }
                    | if mask & 4 != 0 { 16 } else { 0 };
                assert_eq!(
                    completion_slot_projection(before, &completed).unwrap(),
                    expected
                );
                assert_eq!(completed, unchanged);
            }
        }
        // A source-recorded terminal is enough for the read-only bit
        // projection, independently of which old first-step IDs are retained.
        assert_eq!(completion_slot_projection(8, &[649]).unwrap(), 9);
        assert_eq!(completion_slot_projection(8, &[650]).unwrap(), 10);
        assert_eq!(completion_slot_projection(8, &[2636]).unwrap(), 24);
    }
}
