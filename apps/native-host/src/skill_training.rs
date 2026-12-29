//! Source C29 whole-request skill training and refunds. Compute one plan from
//! the current skill ledger, check all prerequisites and points, then persist
//! exactly once. Both accepted and rejected attempts synchronize N19 afterward.
use crate::{
    skills::{
        NativeTpCatalog, grant_starting_skills, learned_skills, normalized_grow, starting_skills,
    },
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
};
use dof100_domain::{
    native_awakening_source_metadata::{raw_awakening_profile, raw_awakening_skill_cell},
    native_fixed_skill_display::first_awakening_skill,
    native_level_progression::natural_points_for_level,
    native_skill_source_metadata::original_skill_source_metadata,
    native_special_skill_source_metadata::raw_awakening_sp_source,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

struct Definition<'a> {
    cap: i64,
    required: i64,
    interval: i64,
    active: bool,
    prereq: &'static [u16],
    sp: &'static [u16],
    tp: Option<&'a [i32]>,
}
impl Definition<'_> {
    fn cap_at(&self, level: i64) -> i64 {
        if level < self.required {
            return 0;
        }
        let max = self.cap.min(255);
        if self.interval != 0 {
            max.min(1 + (level - self.required) / self.interval)
        } else {
            max
        }
    }
    fn cost(&self, row: &CharacterRecord, id: u16, rank: u32, discount: bool) -> i64 {
        let index = rank.saturating_sub(1) as usize;
        if let Some(tp) = self.tp {
            return i64::from(tp[index.min(tp.len() - 1)]);
        }
        let raw = if self.sp.is_empty() {
            0
        } else {
            i64::from(self.sp[index.min(self.sp.len() - 1)])
        };
        let reduction = if discount {
            raw_awakening_sp_source(row.job, id).map_or(0, |r| {
                i64::from(if rank == 1 { r.first } else { r.subsequent })
            })
        } else {
            0
        };
        (raw - reduction).max(0)
    }
    fn total_cost(
        &self,
        row: &CharacterRecord,
        id: u16,
        from: u32,
        to: u32,
        discount: bool,
    ) -> i64 {
        if from > to {
            return 0;
        }
        // Beyond the source vector's final entry and rank-one discount,
        // every further rank uses the identical tail price.
        let step_limit = self.tp.map_or(self.sp.len(), |v| v.len()).max(1) as u32;
        let prefix_end = to.min(step_limit);
        let prefix = if from <= prefix_end {
            (from..=prefix_end)
                .map(|rank| self.cost(row, id, rank, discount))
                .sum::<i64>()
        } else {
            0
        };
        let tail_start = from.max(step_limit + 1);
        let tail = if tail_start <= to {
            i64::from(to - tail_start + 1) * self.cost(row, id, tail_start, discount)
        } else {
            0
        };
        prefix + tail
    }
}
fn required_stage(job: u8, branch: u8, id: u16) -> u8 {
    if job == 3 && branch == 1 && matches!(id, 16 | 29 | 2) {
        return 0;
    }
    let mut required = 0;
    for phase in 1..=3 {
        let Ok(profile) = raw_awakening_profile(job, branch, phase) else {
            continue;
        };
        if profile.skills.iter().any(|s| s[0] == id) {
            required = if required == 0 {
                phase
            } else {
                required.min(phase)
            };
        }
        for (index, &skill) in profile.selectable.iter().take(2).enumerate() {
            if skill == id && skill > 0 {
                let stage = (index + 1) as u8;
                required = if required == 0 {
                    stage
                } else {
                    required.min(stage)
                };
            }
        }
    }
    required
}
fn definition(job: u8, id: u16, grow: u8, catalog: &NativeTpCatalog) -> Option<Definition<'_>> {
    let raw = original_skill_source_metadata(job, id).ok()?;
    let branch = grow & 15;
    if branch > 5 {
        return None;
    }
    let stage = grow >> 4;
    let mut cap = if raw.growth.is_empty() {
        raw.maximum.first().copied().unwrap_or(0)
    } else {
        raw.growth.get(usize::from(branch)).copied().unwrap_or(0)
    };
    let required = raw.required.first().copied().unwrap_or(1);
    let awake = raw_awakening_skill_cell(job, id, branch, stage);
    if let Some(maximum) = awake {
        cap = u16::from(maximum);
    } else if stage == 0
        && raw.growth.is_empty()
        && raw_awakening_skill_cell(job, id, branch, 1).is_some()
    {
        cap = 0;
    }
    if stage < required_stage(job, branch, id) {
        cap = 0;
    }
    if awake.is_none()
        && required >= 50
        && stage
            < (if required >= 95 {
                3
            } else if required >= 75 {
                2
            } else {
                1
            })
        && raw.growth.contains(&0)
    {
        cap = 0;
    }
    Some(Definition {
        cap: i64::from(cap),
        required: i64::from(required),
        interval: i64::from(raw.interval.first().copied().unwrap_or(0)),
        active: raw.active,
        prereq: raw.prerequisites,
        sp: raw.cost,
        tp: catalog.costs(job, u32::from(id)),
    })
}
fn spent(state: &Value) -> i64 {
    state
        .get("sp_spent")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0)
}
fn bonus(state: &Value, key: &str) -> i64 {
    state
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .map_or(0, i64::from)
}
fn panel_sp(row: &CharacterRecord, state: &Value) -> Result<i64, StoreError> {
    Ok((i64::from(
        natural_points_for_level(row.level.clamp(1, 100))
            .map_err(|_| invalid())?
            .sp,
    ) + bonus(state, "gm_sp"))
    .clamp(0, 65535))
}
fn available_tp(
    row: &CharacterRecord,
    catalog: &NativeTpCatalog,
    grow: u8,
) -> Result<i64, StoreError> {
    if row.level < 50 {
        return Ok(0);
    }
    let state = row.state()?;
    let mut available = i64::from(row.level.min(100)) - 49 + bonus(&state, "gm_tp");
    if state
        .get("completed_quests")
        .and_then(Value::as_array)
        .is_some_and(|v| v.iter().any(|id| id.as_u64() == Some(2674)))
        && state.get("solo_duel_tp").and_then(Value::as_i64) == Some(2)
    {
        available += 2;
    }
    if grow & 15 <= 5 {
        for (id, rank, _) in learned_skills(row)? {
            let Some(costs) = catalog.costs(row.job, id) else {
                continue;
            };
            if rank == 0 {
                continue;
            }
            let prefix = (rank as usize).min(costs.len());
            let total = costs[..prefix].iter().map(|&x| i64::from(x)).sum::<i64>()
                + i64::from(rank.saturating_sub(prefix as u32))
                    * i64::from(*costs.last().ok_or_else(invalid)?);
            available -= total;
            if available <= 0 {
                return Ok(0);
            }
        }
    }
    Ok(available)
}

#[derive(Clone)]
pub struct TrainingPlan {
    pub next: CharacterRecord,
    tree: u8,
    mode: u8,
    changed: Vec<(u32, u16, u32)>,
}

/// C# dev c1a8d2 permits a multi-skill preset to straddle the current
/// class floor or cap. Clamp only the requested direction, never award a
/// missing floor, reduce an over-cap legacy rank, or relax single-skill edits.
pub fn planned_rank(
    current: i32,
    requested: i32,
    refund: bool,
    floor: i32,
    cap: i32,
    batch: bool,
) -> Option<i32> {
    let target = current.wrapping_add(if refund {
        requested.wrapping_neg()
    } else {
        requested
    });
    if target >= floor && (refund || target <= cap) {
        return Some(target);
    }
    if !batch {
        return None;
    }
    if refund {
        return Some(current.min(floor));
    }
    Some(if cap >= floor && cap > current && target >= floor {
        cap
    } else {
        current
    })
}

pub fn plan(
    row: &CharacterRecord,
    body: &[u8],
    contract: bool,
) -> Result<Option<TrainingPlan>, StoreError> {
    if body.len() < 7 {
        return Ok(None);
    }
    let tree = body[0];
    let count = usize::from(body[1]);
    if !matches!(tree, 0 | 1 | 255)
        || count == 0
        || !matches!(body.len(),n if n==3+4*count||n==7+4*count)
    {
        return Ok(None);
    }
    let mode = body[2 + 4 * count];
    if !matches!(mode, 0 | 1 | 3) {
        return Ok(None);
    }
    let grow = normalized_grow(row)?;
    let catalog = NativeTpCatalog::pinned()?;
    let source = learned_skills(row)?;
    let mut planned = source
        .iter()
        .map(|&(id, rank, slot)| (id, (rank, slot)))
        .collect::<BTreeMap<_, _>>();
    let floors = starting_skills(row)?
        .into_iter()
        .map(|(id, rank, _)| (id, rank))
        .collect::<BTreeMap<_, _>>();
    let mut used = source
        .iter()
        .map(|&(_, _, slot)| slot)
        .collect::<BTreeSet<_>>();
    let mut changed = Vec::new();
    let mut seen = BTreeSet::new();
    let mut sp_delta = 0;
    let mut tp_delta = 0;
    let mut state = row.state()?;
    let discount = state
        .get("completed_quests")
        .and_then(Value::as_array)
        .is_some_and(|v| v.iter().any(|id| matches!(id.as_u64(), Some(6413 | 12313))));
    let effective = i64::from(row.level) + if contract { 5 } else { 0 };
    let fixed = first_awakening_skill(row.job, grow)
        .ok()
        .flatten()
        .unwrap_or(0);
    for i in 0..count {
        let at = 2 + 4 * i;
        let id = u16::from_le_bytes([body[at], body[at + 1]]);
        let direction = body[at + 2];
        let n = body[at + 3];
        let Some(def) = definition(row.job, id, grow, catalog) else {
            return Ok(None);
        };
        let key = u32::from(id);
        if id == 174
            || id == fixed
            || matches!(id, 191..=194)
            || !seen.insert(key)
            || direction > 1
            || n == 0
        {
            return Ok(None);
        }
        let old = source.iter().find(|r| r.0 == key);
        let rank = old.map_or(0, |r| r.1);
        let floor = floors.get(&key).copied().unwrap_or(0);
        let Some(target) = planned_rank(
            i32::try_from(rank).map_err(|_| invalid())?,
            i32::from(n),
            direction == 1,
            i32::try_from(floor).map_err(|_| invalid())?,
            i32::try_from(def.cap_at(effective)).map_err(|_| invalid())?,
            count > 1,
        ) else {
            return Ok(None);
        };
        let target = u32::try_from(target).map_err(|_| invalid())?;
        if target == rank {
            continue;
        }
        let mut cost = 0;
        for r in rank.min(target) + 1..=rank.max(target) {
            cost += def.cost(row, id, r, discount);
        }
        if direction == 1 {
            cost = -cost;
        }
        if def.tp.is_some() {
            tp_delta += cost
        } else {
            sp_delta += cost
        }
        let slot = if let Some(old) = old {
            Some(old.2)
        } else {
            (0..14)
                .find(|s| def.active && !used.contains(s))
                .or_else(|| (102..=254).find(|s| !used.contains(s)))
        };
        let Some(slot) = slot else { return Ok(None) };
        if target == 0 {
            planned.remove(&key);
            used.remove(&slot);
        } else {
            planned.insert(key, (target, slot));
            used.insert(slot);
        }
        changed.push((slot, id, target));
    }
    if changed.is_empty() {
        return Ok(None);
    }
    for (&id, &(rank, _)) in &planned {
        let Some(def) = u16::try_from(id)
            .ok()
            .and_then(|id| definition(row.job, id, grow, catalog))
        else {
            continue;
        };
        if rank <= floors.get(&id).copied().unwrap_or(0) {
            continue;
        }
        for req in def.prereq.chunks_exact(2) {
            let pre = u32::from(req[0]);
            let actual = planned.get(&pre).map(|&(rank, _)| {
                if rank == 0 {
                    0
                } else if pre == 174 {
                    u32::from(row.level.clamp(1, 100))
                } else if pre == u32::from(fixed) && row.level >= 50 {
                    1 + (u32::from(row.level.clamp(1, 100)) + if contract { 5 } else { 0 } - 50) / 5
                } else {
                    rank
                }
            });
            if actual.is_none_or(|r| r < u32::from(req[1]))
                && (seen.contains(&id) || seen.contains(&pre))
            {
                return Ok(None);
            }
        }
    }
    let spent = spent(&state).checked_add(sp_delta).ok_or_else(invalid)?;
    if spent < 0
        || spent > panel_sp(row, &state)?
        || tp_delta > available_tp(row, catalog, grow)?
        || planned.len() > 255
    {
        return Ok(None);
    }
    state["skills"] = json!(
        planned
            .into_iter()
            .map(|(id, (rank, slot))| (id, rank, slot))
            .collect::<Vec<_>>()
    );
    state["sp_spent"] = json!(spent);
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(TrainingPlan {
        next,
        tree,
        mode,
        changed,
    }))
}
fn ack(plan: &TrainingPlan, row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let sp = (panel_sp(row, &state)? - spent(&state)).max(0) as u16;
    let tp = available_tp(row, NativeTpCatalog::pinned()?, normalized_grow(row)?)?.max(0) as u16;
    let mut body = vec![1, plan.tree];
    body.extend(sp.to_le_bytes());
    body.extend(tp.to_le_bytes());
    body.push(plan.changed.len() as u8);
    for &(slot, id, rank) in &plan.changed {
        body.push(slot as u8);
        body.extend(id.to_le_bytes());
        body.extend([rank as u8, 0]);
    }
    body.push(plan.mode);
    Ok(body)
}

pub struct TrainingResult {
    pub ack: Vec<u8>,
    pub saved: Option<PreparedSessionCommand>,
}
pub fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    phase: &str,
    body: &[u8],
    now: i64,
) -> Result<TrainingResult, StoreError> {
    execute_scoped(
        store,
        TrainingScope {
            row,
            account,
            phase,
            body,
            now,
            authority: None,
        },
    )
}

pub struct TrainingScope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
    /// Source Selected's logical row and hidden fixed-material revision.
    pub authority: Option<&'a crate::selection_session::RequestedRoster>,
}

pub fn execute_scoped(
    store: &NativeMysqlStore,
    scope: TrainingScope<'_>,
) -> Result<TrainingResult, StoreError> {
    use crate::selection_switch::source_selected_physical;
    let TrainingScope {
        row,
        account,
        phase,
        body,
        now,
        authority,
    } = scope;
    let fail = || TrainingResult {
        ack: vec![0, 217, 0],
        saved: None,
    };
    let Some(row) = row.filter(|r| account == Some(r.account_id.as_str()) && phase == "Town")
    else {
        return Ok(fail());
    };
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != authority.and_then(|a| a.fixed_revision)
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|p| p.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        let logical = authority.map_or(row, |a| &a.row);
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let contract = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?
            .skill_contract(now);
        let Some(plan) = plan(logical, body, contract)? else {
            return Ok(None);
        };
        let next = source_selected_physical(&snapshot, &plan.next)?;
        let next = crate::selection_switch::commit_projection(&snapshot, before, &next, now)?;
        let saved = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        let ack = ack(&plan, &saved.character)?;
        Ok(Some(TrainingResult {
            ack,
            saved: Some(saved),
        }))
    })();
    match attempt {
        Ok(Some(result)) => Ok(result),
        Ok(None)
        | Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(fail())
        }
        Err(error) => Err(error),
    }
}

pub struct TrainingPublication<'a> {
    pub store: &'a NativeMysqlStore,
    pub selected: &'a mut Option<CharacterRecord>,
    pub owner_snapshot: &'a mut Option<crate::store::NativeAccountSnapshot>,
    pub roster: &'a mut Vec<CharacterRecord>,
    pub account: Option<&'a str>,
    pub now: i64,
}

impl TrainingResult {
    /// C29 commits and publishes the selected row, ACK first then N19.
    pub fn publish_training(
        self,
        publication: TrainingPublication<'_>,
        mut send: impl FnMut(u8, u16, &[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let TrainingPublication {
            store,
            selected,
            owner_snapshot,
            roster,
            account,
            now,
        } = publication;
        if let Some(saved) = self.saved {
            *selected = Some(saved.character);
            *roster = saved.snapshot.characters.clone();
            *owner_snapshot = Some(saved.snapshot);
        }
        send(1, 29, &self.ack)?;
        if let Some(row) = selected
            .as_ref()
            .filter(|r| account == Some(r.account_id.as_str()))
        {
            let snapshot = store
                .account_snapshot(&row.account_id)
                .map_err(std::io::Error::other)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)
                    .map_err(std::io::Error::other)?;
            let panel = crate::skills::skill19_body(
                row,
                NativeTpCatalog::pinned().map_err(std::io::Error::other)?,
                premium.skill_contract(now),
            )
            .map_err(std::io::Error::other)?;
            send(0, 19, &panel)?;
        }
        Ok(())
    }
}

/// Source ResetLearnedSkills. Keep slots for retained ranks, preserve
/// unrecognized and expert-job rows, and grant missing free ranks afterward.
pub fn plan_reset(row: &CharacterRecord) -> Result<Option<CharacterRecord>, StoreError> {
    let skills = learned_skills(row)?;
    let mut planned = skills.clone();
    let grow = normalized_grow(row)?;
    let catalog = NativeTpCatalog::pinned()?;
    let floors = starting_skills(row)?
        .into_iter()
        .map(|(id, rank, _)| (id, rank))
        .collect::<BTreeMap<_, _>>();
    let mut state = row.state()?;
    let discount = state
        .get("completed_quests")
        .and_then(Value::as_array)
        .is_some_and(|v| v.iter().any(|id| matches!(id.as_u64(), Some(6413 | 12313))));
    let mut common = row.clone();
    let mut common_state = state.clone();
    common_state["grow_type"] = json!(0);
    common.state_json = common_state.to_string();
    let shared = starting_skills(&common)?
        .into_iter()
        .map(|(id, rank, _)| (id, rank))
        .collect::<BTreeMap<_, _>>();
    let mut refund = 0i64;
    for &(id, rank, _) in &skills {
        if matches!(id, 191..=194) {
            continue;
        }
        let Some((native_id, def)) = u16::try_from(id)
            .ok()
            .and_then(|id| definition(row.job, id, grow, catalog).map(|d| (id, d)))
        else {
            continue;
        };
        let floor = floors.get(&id).copied().unwrap_or(0);
        if rank <= floor {
            continue;
        }
        let free = floor.max(shared.get(&id).copied().unwrap_or(0));
        if def.tp.is_none() {
            refund = refund
                .checked_add(def.total_cost(row, native_id, free + 1, rank, discount))
                .ok_or_else(invalid)?;
        }
        if floor == 0 {
            planned.retain(|&(skill, _, _)| skill != id);
        } else if let Some(old) = planned.iter_mut().find(|r| r.0 == id) {
            old.1 = floor;
        }
    }
    grant_starting_skills(row, &mut planned)?;
    let unknown = planned.iter().any(|&(id, _, _)| {
        !matches!(id, 191..=194)
            && u16::try_from(id)
                .ok()
                .and_then(|id| definition(row.job, id, grow, catalog))
                .is_none()
    });
    let remaining = if unknown {
        (spent(&state) - refund).max(0)
    } else {
        0
    };
    if planned.len() > 255 {
        return Ok(None);
    }
    let actual_reset = skills.iter().any(|&(id, rank, _)| {
        rank > planned
            .iter()
            .find(|r| r.0 == id)
            .map_or(0, |r| r.1)
            .max(shared.get(&id).copied().unwrap_or(0))
    });
    planned.sort_by_key(|r| r.0);
    state["skills"] = json!(planned);
    state["sp_spent"] = json!(remaining);
    // TitleBook.Advance 6577 is earned only for a real paid-rank reset,
    // at level >=10 and until its five-event goal is reached.
    if actual_reset
        && row.level >= 10
        && !state
            .get("completed_quests")
            .and_then(Value::as_array)
            .is_some_and(|rows| rows.iter().any(|id| id.as_u64() == Some(6577)))
    {
        if state.get("title_actions").is_none_or(Value::is_null) {
            state["title_actions"] = json!({});
        }
        if let Some(actions) = state
            .get_mut("title_actions")
            .and_then(Value::as_object_mut)
        {
            let count = actions
                .get("6577")
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
                .unwrap_or(0)
                .max(0);
            if count < 5 {
                actions.insert("6577".to_owned(), json!(count + 1));
            }
        }
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(next))
}

pub fn execute_reset(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    phase: &str,
    body: &[u8],
    now: i64,
) -> Result<TrainingResult, StoreError> {
    execute_reset_scoped(
        store,
        ResetScope {
            row,
            account,
            phase,
            body,
            now,
            authority: None,
        },
    )
}

pub struct ResetScope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
    /// Source logical Selected and its cached hidden fixed material revision.
    /// A fresh snapshot must never substitute its revision for this authority.
    pub authority: Option<&'a crate::selection_session::RequestedRoster>,
}

pub fn execute_reset_scoped(
    store: &NativeMysqlStore,
    scope: ResetScope<'_>,
) -> Result<TrainingResult, StoreError> {
    use crate::selection_switch::source_selected_physical;
    let ResetScope {
        row,
        account,
        phase,
        body,
        now,
        authority,
    } = scope;
    let fail = || TrainingResult {
        ack: vec![0, 19, 0],
        saved: None,
    };
    let Some(row) = row.filter(|r| account == Some(r.account_id.as_str()) && phase == "Town")
    else {
        return Ok(fail());
    };
    if body.len() != 2 || body[0] > 1 || body[1] > 1 {
        return Ok(fail());
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != authority.and_then(|a| a.fixed_revision)
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|p| p.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        let logical = authority.map_or(row, |a| &a.row);
        // Hosted sessions store physical rows, direct source fixtures may
        // already carry the logical projection. Both must match the same
        // authoritative physical row before allowing the always-writing reset.
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let Some(next) = plan_reset(logical)? else {
            return Ok(None);
        };
        let next = source_selected_physical(&snapshot, &next)?;
        let next = crate::selection_switch::commit_projection(&snapshot, before, &next, now)?;
        let saved = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        Ok(Some(TrainingResult {
            ack: vec![1, body[0], body[1]],
            saved: Some(saved),
        }))
    })();
    match attempt {
        Ok(Some(result)) => Ok(result),
        Ok(None)
        | Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(fail())
        }
        Err(e) => Err(e),
    }
}

impl TrainingResult {
    /// Source C483 commits and publishes the selected row first, then N19,
    /// then its ACK. A transport failure truncates that send prefix without
    /// undoing the durable edit or any title count already granted.
    pub fn publish_reset(
        self,
        store: &NativeMysqlStore,
        selected: &mut Option<CharacterRecord>,
        owner_snapshot: &mut Option<crate::store::NativeAccountSnapshot>,
        roster: &mut Vec<CharacterRecord>,
        now: i64,
        mut send: impl FnMut(u8, u16, &[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if let Some(saved) = self.saved {
            *selected = Some(saved.character);
            *roster = saved.snapshot.characters.clone();
            *owner_snapshot = Some(saved.snapshot);
        }
        if let Some(row) = selected.as_ref() {
            let snapshot = store
                .account_snapshot(&row.account_id)
                .map_err(std::io::Error::other)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)
                    .map_err(std::io::Error::other)?;
            let panel = crate::skills::skill19_body(
                row,
                NativeTpCatalog::pinned().map_err(std::io::Error::other)?,
                premium.skill_contract(now),
            )
            .map_err(std::io::Error::other)?;
            send(0, 19, &panel)?;
        }
        send(1, 483, &self.ack)
    }
}
