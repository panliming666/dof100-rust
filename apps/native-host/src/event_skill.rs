//! Original C18 -> C38 paid-skill and title boundary. Receipts and the
//! source's half-second body dedupe are connection-local, never durable.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::{
    native_awakening_source_metadata::{raw_awakening_profile, raw_awakening_skill_cell},
    native_skill_source_metadata::original_skill_source_metadata,
    native_title_count_metadata::title_count_source_metadata,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
type Costs = BTreeMap<(u8, u16), u8>;
fn costs() -> Result<&'static Costs, StoreError> {
    static TABLE: OnceLock<Result<Costs, StoreError>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let mut rows = BTreeMap::new();
            for line in include_str!("../resources/native-entry/event-skill-costs.txt")
                .lines()
                .filter(|l| !l.starts_with('#'))
            {
                let fields: Vec<_> = line.split(',').collect();
                if fields.len() != 3 {
                    return Err(invalid());
                }
                let job = fields[0].parse::<u8>().map_err(|_| invalid())?;
                let skill = fields[1].parse::<u16>().map_err(|_| invalid())?;
                let cost = fields[2].parse::<u8>().map_err(|_| invalid())?;
                if job >= 16
                    || skill == 0
                    || !(1..=15).contains(&cost)
                    || rows.insert((job, skill), cost).is_some()
                {
                    return Err(invalid());
                }
            }
            if rows.len() != 777
                || rows.keys().map(|(j, _)| *j).collect::<BTreeSet<_>>().len() != 16
            {
                return Err(invalid());
            }
            Ok(rows)
        })
        .as_ref()
        .map_err(|e| *e)
}
pub fn paid_cost(job: u8, skill: u16, count: u8) -> Result<bool, StoreError> {
    Ok(costs()?
        .get(&(job, skill))
        .is_some_and(|&cost| count == cost || job == 6 && skill == 278 && count == 2))
}
pub fn consumes_cube(job: u8, skill: u16) -> Result<bool, StoreError> {
    Ok(costs()?.contains_key(&(job, skill)))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub character: u16,
    pub dungeon: u32,
    pub map: u32,
    pub tick: i64,
    pub count: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Previous {
    pub character: u16,
    pub dungeon: u32,
    pub tick: i64,
    pub body: [u8; 11],
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub dungeon: u32,
    pub map: u32,
    pub player_dead: bool,
    pub settlement_started: bool,
    pub tick: i64,
    pub now: i64,
    pub battle_pass_open: bool,
    pub accepted: &'a [u32],
}
pub struct Outcome {
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn empty() -> Outcome {
    Outcome {
        saved: None,
        packets: Vec::new(),
    }
}
fn grow(row: &CharacterRecord, state: &Value) -> Result<u8, StoreError> {
    let raw = u8::try_from(
        state
            .get("grow_type")
            .map_or(Some(0), Value::as_u64)
            .ok_or_else(invalid)?,
    )
    .map_err(|_| invalid())?;
    Ok(if matches!(row.job, 9 | 10) && raw & 15 == 1 {
        raw & 240
    } else {
        raw
    })
}
fn awakening(job: u8, grow: u8, skill: u16) -> u8 {
    let stage = grow >> 4;
    let branch = grow & 15;
    if stage < 2 || skill == 0 {
        return 0;
    }
    if raw_awakening_profile(job, branch, stage)
        .ok()
        .and_then(|p| p.selectable.get(1))
        .copied()
        == Some(skill)
        || job == 10 && skill == 262
    {
        return 13;
    }
    if stage != 3 || raw_awakening_skill_cell(job, skill, branch, stage).is_none_or(|n| n == 0) {
        return 0;
    }
    if let Ok(raw) = original_skill_source_metadata(job, skill)
        && raw.required.first().copied().unwrap_or(1) == 100
        && (raw.active || job == 4 && skill == 299 || job == 10 && skill == 411)
    {
        22
    } else {
        0
    }
}
fn title_flag(job: u8, grow: u8, skill: u16, mission: u8) -> bool {
    let stage = grow >> 4;
    mission != 0
        || stage >= 1
            && raw_awakening_profile(job, grow & 15, stage)
                .ok()
                .and_then(|p| p.selectable.first())
                .copied()
                == Some(skill)
}
fn advance(row: &CharacterRecord, state: &mut Value, id: u32, units: u32) -> bool {
    let Some(goal) = title_count_source_metadata(id) else {
        return false;
    };
    if units == 0
        || row.level < goal.source_minimum_level
        || state["completed_quests"]
            .as_array()
            .is_some_and(|r| r.iter().any(|v| v.as_u64() == Some(u64::from(id))))
    {
        return false;
    }
    let key = id.to_string();
    let prior = state["title_actions"][&key]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0) as u32;
    if prior >= goal.source_goal_count {
        return false;
    }
    if state.get("title_actions").is_none_or(Value::is_null) {
        state["title_actions"] = json!({});
    }
    let Some(actions) = state["title_actions"].as_object_mut() else {
        return false;
    };
    actions.insert(
        key,
        json!(prior + units.min(goal.source_goal_count - prior)),
    );
    true
}

/// A source C38 consumes the previous receipt even when its body or the
/// character/run is ineligible. No inventory write occurs in this handler.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    cached: Option<&NativeAccountSnapshot>,
    body: &[u8],
    receipt: &mut Option<Receipt>,
    previous: &mut Option<Previous>,
    context: &Context<'_>,
) -> Result<Outcome, StoreError> {
    let receipt = receipt.take();
    let Ok(bytes) = <&[u8; 11]>::try_from(body) else {
        return Ok(empty());
    };
    let Some(row) = selected.filter(|_| {
        context.current_owner
            && context.phase == "Dungeon"
            && context.dungeon != 0
            && !context.player_dead
            && !context.settlement_started
    }) else {
        return Ok(empty());
    };
    let skill = u16::from_le_bytes([bytes[1], bytes[2]]);
    if skill == 0 {
        return Ok(empty());
    }
    let state = row.state()?;
    let grow = grow(row, &state)?;
    let awakening = awakening(row.job, grow, skill);
    let title = title_flag(row.job, grow, skill, awakening);
    let mut mission = if row.level >= 100 { awakening } else { 0 };
    if mission == 0
        && row.level >= 100
        && row.state_json.contains("\"skill_switch_cn\"")
        && crate::skill_switch_projection::active_switch(row, context.now, false)?.skill == skill
    {
        mission = 15;
    }
    let cube = context.battle_pass_open && consumes_cube(row.job, skill)?;
    let paid = match receipt {
        Some(cost)
            if cost.character == row.id
                && cost.dungeon == context.dungeon
                && cost.map == context.map
                && (0..5000).contains(&context.tick.wrapping_sub(cost.tick))
                && paid_cost(row.job, skill, cost.count)? =>
        {
            cost.count
        }
        _ => 0,
    };
    if !cube && mission == 0 && !title && paid == 0 {
        return Ok(empty());
    }
    if !crate::skills::learned_skills(row)?
        .iter()
        .any(|&(id, rank, _)| id == u32::from(skill) && rank > 0)
    {
        return Ok(empty());
    }
    if previous.is_some_and(|prior| {
        prior.character == row.id
            && prior.dungeon == context.dungeon
            && context.tick.wrapping_sub(prior.tick) < 500
            && prior.body == *bytes
    }) {
        return Ok(empty());
    }
    *previous = Some(Previous {
        character: row.id,
        dungeon: context.dungeon,
        tick: context.tick,
        body: *bytes,
    });
    // BladeSong/BattlePass activity facts are not opened or invented by this
    // port. Their source eligibility still participates in the original
    // connection-local dedupe; the durable paid/awakening titles are separate.
    let mut next = state;
    let mut changed = title && advance(row, &mut next, 6597, 1);
    if paid > 0 {
        changed |= advance(row, &mut next, 6532, u32::from(paid));
    }
    if !changed {
        return Ok(empty());
    }
    let Some(cached) = cached else {
        return Ok(empty());
    };
    let live = match store.account_snapshot(&row.account_id) {
        Ok(value) => value,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(empty());
        }
        Err(e) => return Err(e),
    };
    let before = match crate::quest_shared_cube::physical_selected(cached, &live, row) {
        Ok(r) => r,
        Err(StoreError::RevisionConflict | StoreError::InvalidRecord) => return Ok(empty()),
        Err(e) => return Err(e),
    };
    let mut candidate = before.clone();
    candidate.state_json = next.to_string();
    let candidate =
        crate::selection_switch::commit_projection(&live, &before, &candidate, context.now)?;
    let saved = match store.save_native_character_no_cera_delta_stage(&live, &candidate) {
        Ok(s) => s,
        Err(StoreError::RevisionConflict | StoreError::InvalidRecord | StoreError::Unavailable) => {
            return Ok(empty());
        }
        Err(e) => return Err(e),
    };
    let mut packets = Vec::new();
    if (title && context.accepted.contains(&6597)) || (paid > 0 && context.accepted.contains(&6532))
    {
        let catalog = crate::quests::NativeQuestCatalog::pinned()?;
        let mut logical =
            crate::inventory::runtime_row(&saved.snapshot, &saved.character, context.now)?;
        let mut view = logical.state()?;
        view["accepted_quests"] = json!(context.accepted);
        logical.state_json = view.to_string();
        let progress = crate::quest_progress::NativeQuestProgressView::new(
            &logical,
            catalog,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            context.now,
        )?;
        packets.push(EntryPacket {
            class: 0,
            opcode: 561,
            body: progress.active561()?,
            compressed: false,
        });
    }
    Ok(Outcome {
        saved: Some(saved),
        packets,
    })
}
pub fn publish(
    packets: &[EntryPacket],
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for packet in packets {
        send(packet)?;
    }
    Ok(())
}
