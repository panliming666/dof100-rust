//! Deterministic Toby object C39 for ordinary dungeon 3 / story 3146 only.
use crate::{
    ordinary3_entry::Ordinary3Layout,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub struct Ordinary3ObjectContext<'a> {
    pub selected: bool,
    pub current_owner: bool,
    pub now: i64,
    pub siroco_chain_quest: u32,
    pub store_ok: bool,
    pub runtime: &'a RoomRuntime,
}
pub struct Ordinary3ObjectPlan {
    pub handled: bool,
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub candidate: Option<CharacterRecord>,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Report {
    character: u16,
    entry: Value,
    route: u32,
    dungeon: u32,
    map: u32,
    code: u32,
    body: String,
}
/// System.Text.Json's DateTimeOffset UTC representation, retaining 100 ns ticks.
pub fn entry_json(ticks: i64) -> Result<Value, StoreError> {
    if ticks < 0 {
        return Err(invalid());
    }
    let unix = ticks / 10_000_000 - 62_135_596_800;
    let days = unix.div_euclid(86400);
    let second = unix.rem_euclid(86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    if !(1..=9999).contains(&year) {
        return Err(invalid());
    }
    let fraction = ticks % 10_000_000;
    let tail = if fraction == 0 {
        String::new()
    } else {
        format!(".{fraction:07}").trim_end_matches('0').to_owned()
    };
    Ok(json!(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}{tail}+00:00",
        second / 3600,
        second % 3600 / 60,
        second % 60
    )))
}
pub fn is_object_report(body: &[u8]) -> bool {
    body.len() >= 70
        && body[4..6] == [255, 255]
        && body[6..36].iter().all(|v| *v == 0)
        && body[37] == 1
}
fn layout(runtime: &RoomRuntime) -> Result<Option<Ordinary3Layout>, StoreError> {
    runtime
        .active_dungeon_route
        .as_ref()
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| invalid()))
        .transpose()
}
fn current(layout: &Ordinary3Layout, runtime: &RoomRuntime) -> bool {
    if usize::try_from(runtime.room)
        .ok()
        .and_then(|i| layout.rooms.get(i))
        .is_some_and(|r| r.id == runtime.map_id)
    {
        return true;
    }
    layout
        .rooms
        .iter()
        .filter(|r| r.id == runtime.map_id)
        .count()
        == 1
}
fn toby(layout: &Ordinary3Layout, runtime: &RoomRuntime, siroco: u32) -> bool {
    layout.quest == 3146
        && layout.dungeon == 3
        && layout.first == 76131
        && siroco == 3146
        && runtime.dungeon_id == 3
        && runtime.map_id == 76131
        && !runtime.settlement_started
        && !runtime.settlement_published
}
fn result(row: &CharacterRecord, runtime: &RoomRuntime) -> Ordinary3ObjectPlan {
    Ordinary3ObjectPlan {
        handled: false,
        character: row.clone(),
        runtime: runtime.clone(),
        packets: vec![],
        candidate: None,
    }
}
fn packet(opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed,
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Clear {
    quest: u32,
    sub_type: i32,
    required: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Clears {
    clears: Vec<Clear>,
}
fn clears() -> Result<&'static Clears, StoreError> {
    static DATA: OnceLock<Result<Clears, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-catalog.json"
        ))
        .map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
fn add_next(active: &mut Vec<u32>, done: &[u32]) -> Result<(), StoreError> {
    let definitions = clears()?
        .clears
        .iter()
        .map(|r| (r.quest, r))
        .collect::<BTreeMap<_, _>>();
    if active.contains(&8736)
        && !done.contains(&8736)
        && let Some(def) = definitions.get(&8736)
    {
        for id in &def.required {
            if !active.contains(id) && !done.contains(id) {
                active.push(*id);
            }
        }
    }
    for parent in active.clone() {
        let Some(def) = definitions.get(&parent).filter(|d| d.sub_type == 2) else {
            continue;
        };
        if done.contains(&parent) {
            continue;
        }
        if let Some(next) = def.required.iter().find(|q| !done.contains(q))
            && *next != 0
            && !active.contains(next)
        {
            active.push(*next);
        }
    }
    Ok(())
}
// Source FinishObjectStep revalidates CharacterEligible and CanUseStep
// against the current physical row before accepting the verified event.
fn eligible_toby_step(
    row: &CharacterRecord,
    active: &[u32],
    done: &[u32],
) -> Result<bool, StoreError> {
    let catalog = crate::quests::NativeQuestCatalog::pinned()?;
    let active_ids = active.iter().copied().collect::<BTreeSet<_>>();
    let done_ids = done.iter().copied().collect::<BTreeSet<_>>();
    Ok(catalog.acceptance_character_eligible(row, 3157)?
        && catalog.finish_step_allowed(3157, &active_ids, &done_ids)
        && catalog.next_accept_step(3146, &done_ids) == Some(3157))
}
fn finish(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &Ordinary3ObjectContext<'_>,
    mut out: Ordinary3ObjectPlan,
) -> Result<Ordinary3ObjectPlan, StoreError> {
    let mut state = row.state()?;
    let mut active = crate::quests::accepted_ids(&state)?;
    let mut done = crate::quests::ids(&state, "completed_quests")?;
    if done.contains(&3157)
        || done.contains(&3146)
        || !active.contains(&3157)
        || !active.contains(&3146)
        || !eligible_toby_step(row, &active, &done)?
    {
        return Ok(out);
    }
    done.push(3157);
    active.retain(|id| *id != 3157);
    add_next(&mut active, &done)?;
    state["accepted_quests"] = json!(active);
    state["completed_quests"] = json!(done);
    for key in [
        "npc_quest_ready",
        "epic_hunt_counts",
        "quest_hunt_ready",
        "wisdom_map_ready",
        "quest_clear_counts",
        "quest_last_clear_day",
    ] {
        if let Some(map) = state.get_mut(key).and_then(Value::as_object_mut) {
            map.remove("3157");
        }
    }
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    let projected = crate::inventory::runtime_row(snapshot, &candidate, context.now)?;
    let counts = &snapshot.globals["AccountFixedMaterials"][row.account_id.as_str()]["Counts"];
    let original = if counts
        .as_array()
        .is_some_and(|counts| counts.iter().any(|n| n.as_i64().is_some_and(|n| n > 0)))
    {
        crate::inventory::runtime_row(snapshot, row, context.now)?
    } else {
        row.clone()
    };
    let pruned = crate::skill_switch_projection::prune_missing_on_commit(
        &original,
        &projected.state()?,
        context.now,
    )?;
    if let Some(value) = pruned.get("skill_switch_cn") {
        state["skill_switch_cn"] = value.clone();
    } else {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("skill_switch_cn");
    }
    candidate.state_json = state.to_string();
    out.candidate = Some(candidate.clone());
    if !context.store_ok {
        return Ok(out);
    }
    out.character = candidate;
    let previous = out
        .runtime
        .destroyed_quest_objects
        .entry(76131)
        .or_default()
        .entry(13099)
        .or_default();
    *previous = previous.saturating_add(1);
    out.runtime.accepted_quests = active;
    let catalog = crate::quests::NativeQuestCatalog::pinned()?;
    let physical = &out.character;
    let source = crate::inventory::runtime_row(snapshot, physical, context.now)?;
    out.packets
        .push(packet(342, catalog.completed342_body(physical)?, true));
    let events = BTreeSet::new();
    let environment = crate::quests::QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    out.packets.push(packet(
        21,
        catalog
            .entry_view(&source, &environment)?
            .available_quest21()
            .to_vec(),
        false,
    ));
    out.packets.push(packet(
        561,
        crate::quest_progress::NativeQuestProgressView::new(
            &source,
            catalog,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            context.now,
        )?
        .active561()?,
        false,
    ));
    Ok(out)
}
pub fn plan39(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ObjectContext<'_>,
) -> Result<Ordinary3ObjectPlan, StoreError> {
    let mut out = result(row, context.runtime);
    if context.selected && !context.current_owner {
        out.handled = true;
        out.packets.push(EntryPacket {
            class: 1,
            opcode: 39,
            body: vec![0, 20, 0],
            compressed: false,
        });
        return Ok(out);
    }
    if body.len() < 4 || u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?) != 13099 {
        return Ok(out);
    }
    if out.runtime.dungeon_id != 3 {
        return Ok(out);
    }
    // The known passive code never falls through to the ordinary monster
    // reward path, including stale routes and a report before room loading.
    out.handled = true;
    let Some(route) = layout(&out.runtime)? else {
        return Ok(out);
    };
    if route.quest != 3146 || route.dungeon != 3 {
        return Ok(out);
    }
    if out.runtime.phase == "DungeonSelect"
        && is_object_report(body)
        && context.selected
        && context.current_owner
        && !out.runtime.player_dead
        && !out.runtime.settlement_started
        && !out.runtime.settlement_published
        && out.runtime.dungeon_entered_at_ticks != 0
        && context.siroco_chain_quest == 3146
        && out.runtime.dungeon_id == 3
        && current(&route, &out.runtime)
        && out.runtime.accepted_quests.contains(&3157)
        && out.runtime.map_id == 76131
    {
        out.handled = true;
        if !out
            .runtime
            .destroyed_quest_objects
            .get(&76131)
            .is_some_and(|m| m.contains_key(&13099))
            && out.runtime.pending_story_object.is_none()
        {
            out.runtime.pending_story_object = Some(
                serde_json::to_value(Report {
                    character: row.id,
                    entry: entry_json(out.runtime.dungeon_entered_at_ticks)?,
                    route: 3146,
                    dungeon: 3,
                    map: 76131,
                    code: 13099,
                    body: STANDARD.encode(&body[..70]),
                })
                .map_err(|_| invalid())?,
            );
        }
        return Ok(out);
    }
    if out.runtime.phase != "Dungeon" {
        return Ok(out);
    }
    out.handled = true;
    if !toby(&route, &out.runtime, context.siroco_chain_quest)
        || !context.selected
        || !context.current_owner
        || out.runtime.player_dead
        || !current(&route, &out.runtime)
        || !out.runtime.accepted_quests.contains(&3157)
        || !is_object_report(body)
        || out
            .runtime
            .destroyed_quest_objects
            .get(&76131)
            .and_then(|m| m.get(&13099))
            .is_some_and(|n| *n >= 1)
    {
        return Ok(out);
    }
    finish(snapshot, row, context, out)
}
pub fn resume(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &Ordinary3ObjectContext<'_>,
) -> Result<Ordinary3ObjectPlan, StoreError> {
    let mut out = result(row, context.runtime);
    let Some(value) = out.runtime.pending_story_object.as_ref() else {
        return Ok(out);
    };
    let report: Report = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
    if report.code != 13099 {
        return Ok(out);
    }
    out.handled = true;
    out.runtime.pending_story_object = None;
    if out.runtime.phase != "Dungeon"
        || out.runtime.player_dead
        || out.runtime.settlement_started
        || out.runtime.settlement_published
        || !context.selected
        || !context.current_owner
        || row.id != report.character
        || entry_json(out.runtime.dungeon_entered_at_ticks)? != report.entry
        || context.siroco_chain_quest != report.route
        || out.runtime.dungeon_id != report.dungeon
        || out.runtime.map_id != report.map
    {
        return Ok(out);
    }
    let Some(route) = layout(&out.runtime)? else {
        return Ok(out);
    };
    if route.quest != report.route
        || route.dungeon != out.runtime.dungeon_id
        || !current(&route, &out.runtime)
    {
        return Ok(out);
    }
    let body = STANDARD.decode(report.body).map_err(|_| invalid())?;
    let next = Ordinary3ObjectContext {
        runtime: &out.runtime,
        ..*context
    };
    let mut resumed = plan39(snapshot, row, &body, &next)?;
    resumed.handled = true;
    Ok(resumed)
}
#[cfg(test)]
mod eligibility_tests {
    use super::*;

    #[test]
    fn toby_step_rejects_unreadable_stored_growth() {
        // Fixed source CharStore.GetGrowType uses GetByte when the field
        // exists. Malformed stored values must not validate a completion.
        // These are pure guard inputs, never an admitted event or SQL row.
        for grow in [json!("bad"), json!(null), json!(-1), json!(256), json!(1.5)] {
            let row = CharacterRecord {
                id: 7,
                account_id: "guard-test".to_owned(),
                slot: 0,
                name: "role".to_owned(),
                level: 3,
                job: 9,
                state_json: json!({
                    "accepted_quests": [3146, 3157],
                    "completed_quests": [3145, 4873],
                    "grow_type": grow,
                })
                .to_string(),
                favorite_slot: 0,
                other: Default::default(),
            };
            let prior = row.state_json.clone();
            assert!(eligible_toby_step(&row, &[3146, 3157], &[3145, 4873]).is_err());
            assert!(row.state_json == prior);
        }
    }
}
