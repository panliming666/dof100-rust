//! Source-proven six ordinary 3150 cells and current owner events.
//! Historical receipts are observed for unchanged state; no live receipt,
//! reward or settlement authority is constructed by this module.
//! The source-proven first load and ordinary incomplete return are separate
//! from entry; the original adjacent route is fixed through the actual sixth cell.
use crate::{
    ordinary3_entry::Ordinary3Layout,
    room_loading::{RoomGroundDrop, RoomRuntime},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

const DATA: &[u8] = include_bytes!("../resources/native-entry/story3150-first-entry.json");
const HASH: &str = "6e03306c79343d285629e27a7f2a9824f6ec59c1f589c6a27a9ac87243f9096f";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FirstRoom {
    id: u32,
    x: u8,
    y: u8,
    monsters: Vec<(u16, u32, u8, u8, u8, u8)>,
    enemies: Vec<u16>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Directory {
    schema: u32,
    source_commit: String,
    source_directory_sha256: String,
    layout: Ordinary3Layout,
    first_room: FirstRoom,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn directory() -> Result<&'static Directory, StoreError> {
    static CACHE: OnceLock<Result<Directory, StoreError>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            if format!("{:x}", Sha256::digest(DATA)) != HASH {
                return Err(invalid());
            }
            let data: Directory = serde_json::from_slice(DATA).map_err(|_| invalid())?;
            let route = &data.layout;
            let first = &data.first_room;
            if data.schema != 1
                || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                || data.source_directory_sha256
                    != "8973454e62d318b590151e4475fce57734f71db100e2d51f83742ea2ba35dc44"
                || route.quest != 3150
                || route.dungeon != 8
                || route.maze != 1
                || route.secondary
                || route.first != 76171
                || route.boss != 76176
                || route.target != 76176
                || !route.rooms.iter().map(|r| (r.id, r.x, r.y, r.layer)).eq([
                    (76171, 0, 0, false),
                    (76172, 0, 1, false),
                    (76173, 1, 1, false),
                    (76174, 1, 2, false),
                    (76175, 2, 2, false),
                    (76176, 3, 2, false),
                ])
                || (first.id, first.x, first.y) != (76171, 0, 0)
                || !first.enemies.is_empty()
                || first.monsters.as_slice()
                    != [
                        (402, 107000906, 15, 0, 0, 255),
                        (403, 107000907, 15, 0, 0, 255),
                    ]
            {
                return Err(invalid());
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|e| *e)
}
pub(super) fn layout() -> Result<&'static Ordinary3Layout, StoreError> {
    Ok(&directory()?.layout)
}

/// Exact fixed source Packets.StartMap for the two actual first-room friends.
/// This function accepts no map/actor input and cannot serialize later rooms.
pub(super) fn first_room_body() -> Result<Vec<u8>, StoreError> {
    serialize_room(&directory()?.first_room)
}

// Fixed fd72 second cell, independently proven by original actual C45
// in source-only run 52673798312 (no combat or later cells).
fn second_room_body() -> Result<Vec<u8>, StoreError> {
    serialize_room(&FirstRoom {
        id: 76172,
        x: 0,
        y: 1,
        monsters: vec![
            (404, 4, 15, 0, 0, 255),
            (405, 4, 15, 0, 0, 255),
            (406, 4, 15, 0, 0, 255),
            (407, 7, 15, 0, 0, 255),
            (408, 7, 15, 0, 0, 255),
        ],
        enemies: vec![404, 405, 406, 407, 408],
    })
}

// Fixed fd72 original third-cell N29 proven by source run 52681998607.
// #538 subsequently proved the exact ordinary third-cell events.
fn third_room_body() -> Result<Vec<u8>, StoreError> {
    serialize_room(&FirstRoom {
        id: 76173,
        x: 1,
        y: 1,
        monsters: vec![
            (409, 13, 15, 0, 0, 255),
            (410, 11, 15, 0, 0, 255),
            (411, 11, 15, 0, 0, 255),
            (412, 11, 15, 0, 0, 255),
            (413, 13, 15, 0, 0, 255),
            (414, 11, 15, 0, 0, 255),
        ],
        enemies: vec![409, 410, 411, 412, 413, 414],
    })
}

// Fixed fd72 original fourth/fifth N29, independently proven by actual
// source run 52684349621. Fifth actors are presentation only in this scope.
fn fourth_room_body() -> Result<Vec<u8>, StoreError> {
    serialize_room(&FirstRoom {
        id: 76174,
        x: 1,
        y: 2,
        monsters: vec![
            (415, 5002, 15, 0, 0, 255),
            (416, 5002, 15, 0, 0, 255),
            (417, 5003, 15, 0, 0, 255),
            (418, 5002, 15, 0, 0, 255),
            (419, 7, 15, 0, 0, 255),
            (420, 7, 15, 0, 0, 255),
            (421, 7, 15, 0, 0, 255),
            (422, 13, 15, 0, 0, 255),
        ],
        enemies: vec![415, 416, 417, 418, 419, 420, 421, 422],
    })
}

fn fifth_room_body() -> Result<Vec<u8>, StoreError> {
    serialize_room(&FirstRoom {
        id: 76175,
        x: 2,
        y: 2,
        monsters: vec![
            (423, 7, 15, 0, 0, 255),
            (424, 7, 15, 0, 0, 255),
            (425, 4, 15, 0, 0, 255),
            (426, 12, 14, 0, 0, 255),
            (427, 4, 15, 0, 0, 255),
            (428, 7, 15, 0, 0, 255),
        ],
        enemies: vec![423, 424, 425, 426, 427, 428],
    })
}

// Original actual #543 boss presentation; never a generic dungeon-8 map.
fn sixth_room_body() -> Result<Vec<u8>, StoreError> {
    serialize_room(&FirstRoom {
        id: 76176,
        x: 3,
        y: 2,
        monsters: vec![(429, 62523, 15, 3, 0, 255)],
        enemies: vec![429],
    })
}

fn serialize_room(first: &FirstRoom) -> Result<Vec<u8>, StoreError> {
    let mut body = vec![first.x, first.y, 0];
    body.extend(523124044u32.to_le_bytes());
    body.extend([2, 0]);
    body.extend(1u32.to_le_bytes());
    body.push(1);
    body.extend(first.id.to_le_bytes());
    body.push(u8::try_from(first.monsters.len()).map_err(|_| invalid())?);
    for (index, &(actor, code, level, wire_type, passive, passive_index)) in
        first.monsters.iter().enumerate()
    {
        // No phase, team or alternate index in this real source room.
        body.extend(0u16.to_le_bytes());
        body.extend(u32::try_from(index).map_err(|_| invalid())?.to_le_bytes());
        body.extend(actor.to_le_bytes());
        body.extend(code.to_le_bytes());
        body.extend([level, wire_type, 0, passive, passive_index]);
        body.extend(0u32.to_le_bytes());
        // IsExtendedFriend: source friend placements are absent from Enemies.
        body.push(u8::from(!first.enemies.contains(&actor)));
    }
    body.extend([0, 0, 0, 255]);
    if body.len() != 23 + 22 * first.monsters.len() {
        return Err(invalid());
    }
    Ok(body)
}

/// Never select unrelated ordinary dungeon 8 if either current or physical
/// accepted quest explicitly requests this original story.
pub(super) fn requested(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    dungeon: u32,
) -> Result<bool, StoreError> {
    Ok(dungeon == 8
        && (runtime.accepted_quests.contains(&3150)
            || crate::quests::accepted_ids(&row.state()?)?.contains(&3150)))
}

pub(super) struct EntryObservation {
    remaining_fatigue: i32,
}

/// Only the selected currently registered physical owner and exact ordinary
/// source qualification can reach the existing C16 storage CAS. Historical
/// receipt validation is read-only; it is not the new entry's authority.
pub(super) fn preflight(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    difficulty: u8,
    now: i64,
    entered_ticks: i64,
) -> Result<Option<EntryObservation>, StoreError> {
    if !current_owner
        || snapshot.account.id != row.account_id
        || snapshot
            .characters
            .iter()
            .filter(|p| p.id == row.id)
            .count()
            != 1
        || !snapshot.characters.iter().any(|p| p == row)
        || runtime.phase != "Town"
        || runtime.town != 38
        || runtime.area != 2
        || runtime.player_dead
        || runtime.x <= 0
        || runtime.y <= 0
        || runtime.dir > 7
        || runtime.accepted_quests.as_slice() != [3150]
        || difficulty != 0
        || crate::ordinary3_entry::pet_serial(row)? != 0
        || snapshot
            .globals
            .get("DevilServices")
            .and_then(|services| services.get(&row.account_id))
            .is_some_and(|value| !value.is_null())
    {
        return Ok(None);
    }
    let state = row.state()?;
    if !unprotected_rest_zero(row, &state, now)?
        || !crate::story3149_archive::next_3150_reselect_archive_observed(
            &state, row.job, row.level,
        )
        || !state["story_clear_entry"]
            .as_i64()
            .is_some_and(|old| old > 0 && entered_ticks > old)
    {
        return Ok(None);
    }
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let done = quests.effective_completed(row)?.into_iter().collect();
    if !quests.acceptance_character_eligible(row, 3150)?
        || !quests.requirements_state(3150, &done)
        || !quests.manual_acceptance_scope(3150)
    {
        return Ok(None);
    }
    let _ = layout()?;
    let _ = first_room_body()?;
    let fatigue = crate::daily_fatigue::normalize_fatigue(&state, now)?;
    let number = |value: Option<&Value>, default: i32| {
        value
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(default)
    };
    let raw_limit = number(fatigue.get("fatigue_limit"), 156);
    let limit = raw_limit.clamp(0, 65535);
    let available = number(fatigue.get("fatigue"), limit).clamp(0, limit);
    let readable = fatigue
        .get("fatigue")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .map_or(156, |v| v.clamp(0, raw_limit.max(0)));
    if available <= 0 || readable != available {
        return Ok(None);
    }
    Ok(Some(EntryObservation {
        remaining_fatigue: available - 1,
    }))
}

/// Verify the actual normal planner's candidate before its single CAS.
pub(super) fn candidate_matches(
    observation: &EntryObservation,
    before: &CharacterRecord,
    after: &CharacterRecord,
    runtime: &RoomRuntime,
    entered_ticks: i64,
    now: i64,
) -> Result<bool, StoreError> {
    let old = before.state()?;
    let new = after.state()?;
    let mut expected = crate::daily_fatigue::normalize_fatigue(&old, now)?;
    expected["fatigue"] = json!(observation.remaining_fatigue);
    // The existing source commit projection can prune expired skill-switch
    // entries. The verified early story has no changed skill-switch state.
    Ok(before.id == after.id
        && before.account_id == after.account_id
        && before.slot == after.slot
        && before.job == after.job
        && before.level == after.level
        && before.name == after.name
        && before.favorite_slot == after.favorite_slot
        && before.other == after.other
        && expected == new
        && old["dungeon_reward_receipts"] == new["dungeon_reward_receipts"]
        && old["story_clear_entry"] == new["story_clear_entry"]
        && crate::story3149_archive::next_3150_reselect_archive_observed(
            &new,
            after.job,
            after.level,
        )
        && runtime.phase == "DungeonSelect"
        && runtime.dungeon_id == 8
        && runtime.dungeon_difficulty == 0
        && runtime.siroco_chain_quest == 3150
        && runtime.active_dungeon_route.as_ref()
            == Some(&serde_json::to_value(layout()?).map_err(|_| invalid())?)
        && runtime.accepted_quests.as_slice() == [3150]
        && runtime.map_id == 76171
        && runtime.room == 0
        && runtime.pending_room == Some([0, 0, 76171])
        && runtime.room_load
        && runtime.loaded_rooms.is_empty()
        && runtime.killed_by_map.is_empty()
        && runtime.ground_drops.is_empty()
        && !runtime.settlement_started
        && !runtime.settlement_published
        && runtime.story3149_entry.is_none()
        && runtime.story3149_terminal.is_none()
        && runtime.story3149_settled.is_none()
        && runtime.story3149_pickup_ledger.is_none()
        && runtime.story3148_entry.is_none()
        && runtime.story3147_entry.is_none()
        && runtime.story3146_terminal.is_none()
        && runtime.material_run_paid
        && runtime.entry_pet_serial == 0
        && runtime.pet_fatigue_paid == 0
        && runtime.dungeon_entered_at_ticks == entered_ticks
        && runtime.pre_dungeon_town == 38
        && runtime.pre_dungeon_area == 2)
}

fn unprotected_rest_zero(
    row: &CharacterRecord,
    state: &Value,
    now: i64,
) -> Result<bool, StoreError> {
    Ok(crate::town_rest::rest_seconds(row)? == 0
        && state
            .get("pc_rest_guard_until")
            .and_then(Value::as_i64)
            .is_none_or(|until| until <= now.saturating_mul(1000)))
}

/// A loaded or pending first cell is an observation of the actual current
/// normal entry runtime and its still-current physical owner. The old
/// closed receipts are only checked for unchanged historical shape.
pub(super) fn first_room_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
    require_loaded: bool,
) -> Result<bool, StoreError> {
    Ok(runtime.kills == 0
        && runtime.room_kills.is_empty()
        && runtime.killed_by_map.is_empty()
        && runtime.ground_drops.is_empty()
        && runtime.story3150_event.is_none()
        && cell_scope(snapshot, row, runtime, current_owner, now, require_loaded)?)
}

fn cell_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
    require_loaded: bool,
) -> Result<bool, StoreError> {
    exact_cell_scope(
        snapshot,
        row,
        runtime,
        current_owner,
        now,
        require_loaded,
        false,
    )
}

fn exact_cell_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
    require_loaded: bool,
    terminal: bool,
) -> Result<bool, StoreError> {
    if !current_owner
        || snapshot.account.id != row.account_id
        || snapshot
            .characters
            .iter()
            .filter(|p| p.id == row.id)
            .count()
            != 1
        || !snapshot.characters.iter().any(|p| p == row)
        || !first_slice_active(runtime)
        || runtime.dungeon_difficulty != 0
        || runtime.accepted_quests.as_slice() != [3150]
        || !matches!(
            (runtime.map_id, runtime.room),
            (76171, 0) | (76172, 1) | (76173, 2) | (76174, 3) | (76175, 4) | (76176, 5)
        )
        || runtime.active_dungeon_route.as_ref()
            != Some(&serde_json::to_value(layout()?).map_err(|_| invalid())?)
        || !runtime.material_run_paid
        || runtime.entry_pet_serial != 0
        || runtime.pet_fatigue_paid != 0
        || runtime.player_dead
        || runtime.op43_count != 0
        || runtime.op31_sent
        || !runtime.picked_drops.is_empty()
        || !runtime.destroyed_quest_objects.is_empty()
        || runtime.pending_story_object.is_some()
        || runtime.settlement_started != terminal
        || runtime.settlement_published
        || !terminal && runtime.story3150_terminal.is_some()
        || runtime.story3150_settled.is_some()
        || runtime.story3150_claimed.is_some()
        || runtime.story3146_terminal.is_some()
        || runtime.story3146_settled.is_some()
        || runtime.story3146_pickup_ledger.is_some()
        || runtime.story3147_entry.is_some()
        || runtime.story3147_terminal.is_some()
        || runtime.story3147_settled.is_some()
        || runtime.story3147_pickup_ledger.is_some()
        || runtime.story3148_entry.is_some()
        || runtime.story3148_terminal.is_some()
        || runtime.story3148_settled.is_some()
        || runtime.story3148_pickup_ledger.is_some()
        || runtime.story3149_entry.is_some()
        || runtime.story3149_terminal.is_some()
        || runtime.story3149_settled.is_some()
        || runtime.story3149_pickup_ledger.is_some()
        || runtime.pre_dungeon_town != 38
        || runtime.pre_dungeon_area != 2
    {
        return Ok(false);
    }
    let state = row.state()?;
    if !unprotected_rest_zero(row, &state, now)?
        || if terminal {
            !state["story_clear_entry"].as_i64().is_some_and(|previous| {
                crate::story3150_archive::terminal_ready_observed(
                    &state,
                    row.job,
                    row.level,
                    previous,
                    runtime.dungeon_entered_at_ticks,
                )
            })
        } else {
            !crate::story3149_archive::next_3150_reselect_archive_observed(
                &state, row.job, row.level,
            )
        }
        || !state["story_clear_entry"]
            .as_i64()
            .is_some_and(|old| old > 0 && runtime.dungeon_entered_at_ticks > old)
    {
        return Ok(false);
    }
    const FIRST: [u32; 3] = [0, 0, 76171];
    const SECOND: [u32; 3] = [0, 1, 76172];
    const THIRD: [u32; 3] = [1, 1, 76173];
    const FOURTH: [u32; 3] = [1, 2, 76174];
    const FIFTH: [u32; 3] = [2, 2, 76175];
    const SIXTH: [u32; 3] = [3, 2, 76176];
    let (cell, prior, loaded): (_, &[[u32; 3]], &[[u32; 3]]) = match runtime.map_id {
        76171 => (FIRST, &[], &[FIRST]),
        76172 => (SECOND, &[FIRST], &[FIRST, SECOND]),
        76173 => (THIRD, &[FIRST, SECOND], &[FIRST, SECOND, THIRD]),
        76174 => (
            FOURTH,
            &[FIRST, SECOND, THIRD],
            &[FIRST, SECOND, THIRD, FOURTH],
        ),
        76175 => (
            FIFTH,
            &[FIRST, SECOND, THIRD, FOURTH],
            &[FIRST, SECOND, THIRD, FOURTH, FIFTH],
        ),
        76176 => (
            SIXTH,
            &[FIRST, SECOND, THIRD, FOURTH, FIFTH],
            &[FIRST, SECOND, THIRD, FOURTH, FIFTH, SIXTH],
        ),
        _ => return Ok(false),
    };
    let pending = runtime.phase == "DungeonSelect"
        && runtime.room_load
        && runtime.pending_room == Some(cell)
        && runtime.loaded_rooms.as_slice() == prior;
    let ready = runtime.phase == "Dungeon"
        && !runtime.room_load
        && runtime.pending_room.is_none()
        && runtime.loaded_rooms.as_slice() == loaded;
    Ok(ready || !require_loaded && pending)
}

// Nonserialized observation of the *actual successful* source-room events.
// A report, static room metadata or a serialized kill flag cannot create it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3150Event {
    // Exact serialized physical row, compared privately. CharacterRecord
    // deliberately does not derive Eq at the whole-store boundary.
    row: Value,
    revision: i64,
    entered: i64,
    ground: BTreeMap<u32, RoomGroundDrop>,
    killed: BTreeMap<u32, BTreeSet<u32>>,
}

// The independently committed readiness follows a genuine current terminal
// event. It is deliberately nonserialized, not an admission or asset token.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3150Terminal {
    event: VerifiedStory3150Event,
    ready_row: Value,
    revision: i64,
    owner: String,
    role: u16,
}

fn target_event_observed(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    now: i64,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(runtime.map_id == 76176
        && runtime.room_kills == BTreeSet::from([429])
        && runtime.killed_by_map.get(&76176) == Some(&runtime.room_kills)
        && committed_event_scope(snapshot, row, runtime, now, current_owner, true)?)
}

/// The original independent readiness candidate is prepared only after
/// actual XP/wear and actual source event proof. Store CAS is still required.
pub(super) fn plan_terminal_ready(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    now: i64,
    current_owner: bool,
) -> Result<Option<(CharacterRecord, EntryPacket)>, StoreError> {
    if !target_event_observed(snapshot, row, runtime, now, current_owner)? {
        return Ok(None);
    }
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let done = quests.effective_completed(row)?.into_iter().collect();
    if !quests.acceptance_character_eligible(row, 3150)?
        || !quests.requirements_state(3150, &done)
        || !quests.effective_accepted(row, false)?.contains(&3150)
    {
        return Err(invalid());
    }
    let progress = crate::quest_progress::NativeQuestProgressCatalog::pinned()?;
    let logical = crate::inventory::runtime_row(snapshot, row, now)?;
    if crate::quest_progress::NativeQuestProgressView::new(&logical, quests, progress, now)?
        .remaining(3150)?
        != 1
    {
        return Err(invalid());
    }
    let mut state = row.state()?;
    state["wisdom_map_ready"] = json!({"3150":true});
    let mut candidate = row.clone();
    candidate.state_json = state.to_string();
    let logical = crate::inventory::runtime_row(snapshot, &candidate, now)?;
    let ready =
        crate::quest_progress::NativeQuestProgressView::new(&logical, quests, progress, now)?;
    if ready.remaining(3150)? != 0 {
        return Err(invalid());
    }
    Ok(Some((
        candidate,
        EntryPacket {
            class: 0,
            opcode: 561,
            body: ready.active561()?,
            compressed: false,
        },
    )))
}

/// Verify exact successful ready CAS. The current live event is retained
/// and the only saved change is the original readiness flag.
pub(super) fn verify_terminal_saved(
    before: &NativeAccountSnapshot,
    old: &CharacterRecord,
    runtime: &RoomRuntime,
    after: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    current_owner: bool,
) -> Result<VerifiedStory3150Terminal, StoreError> {
    let Some((candidate, _)) = plan_terminal_ready(before, old, runtime, now, current_owner)?
    else {
        return Err(invalid());
    };
    let event = runtime.story3150_event.as_ref().ok_or_else(invalid)?;
    let mut expected = before.characters.clone();
    let index = expected.iter().position(|p| p == old).ok_or_else(invalid)?;
    expected[index] = candidate.clone();
    if row != &candidate
        || after.characters != expected
        || after.revision != before.revision.checked_add(1).ok_or_else(invalid)?
        || before.account.id != after.account.id
        || before.account.created != after.account.created
        || before.account.password_hash != after.account.password_hash
        || before.account.other != after.account.other
        || before.globals != after.globals
    {
        return Err(invalid());
    }
    Ok(VerifiedStory3150Terminal {
        event: event.clone(),
        ready_row: serde_json::to_value(row).map_err(|_| invalid())?,
        revision: after.revision,
        owner: row.account_id.clone(),
        role: row.id,
    })
}

impl VerifiedStory3150Terminal {
    pub(super) fn retained_runtime(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(current_owner
            && snapshot.account.id == self.owner
            && row.account_id == self.owner
            && row.id == self.role
            && snapshot
                .characters
                .iter()
                .filter(|r| r.id == row.id)
                .count()
                == 1
            && snapshot.characters.iter().any(|r| r == row)
            && runtime.story3150_terminal.as_ref() == Some(self)
            && runtime.story3150_event.as_ref() == Some(&self.event)
            && runtime.dungeon_entered_at_ticks == self.event.entered
            && runtime.phase == "Dungeon"
            && runtime.map_id == 76176
            && runtime.room == 5
            && runtime.dungeon_id == 8
            && runtime.siroco_chain_quest == 3150
            && runtime.dungeon_difficulty == 0
            && runtime.active_dungeon_route.as_ref()
                == Some(&serde_json::to_value(layout()?).map_err(|_| invalid())?)
            && runtime.accepted_quests.as_slice() == [3150]
            && runtime.pending_room.is_none()
            && !runtime.room_load
            && runtime.settlement_started
            && runtime.pre_dungeon_town == 38
            && runtime.pre_dungeon_area == 2
            && !runtime.player_dead
            && runtime.op43_count == 0
            && runtime.picked_drops.is_empty()
            && event_scope_shape(runtime)
            && runtime.room_kills == BTreeSet::from([429])
            && runtime.ground_drops == self.event.ground
            && runtime.killed_by_map == self.event.killed)
    }

    pub(super) fn matches_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        now: i64,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(runtime.story3150_terminal.as_ref() == Some(self)
            && runtime.story3150_event.as_ref() == Some(&self.event)
            && runtime.dungeon_entered_at_ticks == self.event.entered
            && event_scope_shape(runtime)
            && runtime.map_id == 76176
            && runtime.room_kills == BTreeSet::from([429])
            && runtime.ground_drops == self.event.ground
            && runtime.killed_by_map == self.event.killed
            && snapshot.revision == self.revision
            && serde_json::to_value(row).map_err(|_| invalid())? == self.ready_row
            && exact_cell_scope(snapshot, row, runtime, current_owner, now, true, true)?)
    }
}

/// Only actual current source actors in the five ordinary combat cells.
pub(super) fn current_actor(map: u32, actor: u32) -> bool {
    matches!(
        (map, actor),
        (76172, 404..=408)
            | (76173, 409..=414)
            | (76174, 415..=422)
            | (76175, 423..=428)
            | (76176, 429)
    )
}

fn combat_cell(map: u32) -> bool {
    matches!(map, 76172..=76176)
}

// Actual per-map prior kill sets and retained ground. A new room starts
// with an empty RoomKills, not a fabricated clear or new KilledByMap.
fn event_scope_shape(runtime: &RoomRuntime) -> bool {
    let total = runtime
        .killed_by_map
        .values()
        .map(BTreeSet::len)
        .sum::<usize>();
    matches!(runtime.map_id, 76172..=76176)
        && !runtime.killed_by_map.is_empty()
        && runtime.killed_by_map.iter().all(|(&map, actors)| {
            map <= runtime.map_id
                && combat_cell(map)
                && !actors.is_empty()
                && actors.iter().all(|&actor| current_actor(map, actor))
        })
        && usize::try_from(runtime.kills).ok() == Some(total)
        && runtime.killed_by_map.get(&runtime.map_id).map_or_else(
            || runtime.room_kills.is_empty(),
            |actors| &runtime.room_kills == actors,
        )
        && runtime.ground_drops.len()
            <= 9 * total
                + usize::from(
                    runtime
                        .killed_by_map
                        .get(&76175)
                        .is_some_and(|actors| actors.contains(&426)),
                )
                + 2 * usize::from(
                    runtime
                        .killed_by_map
                        .get(&76176)
                        .is_some_and(|actors| actors.contains(&429)),
                )
        && runtime
            .ground_drops
            .iter()
            .enumerate()
            .all(|(index, (key, drop))| {
                runtime.killed_by_map.contains_key(&drop.map)
                    && !drop.picked
                    && drop.item >= 0
                    && drop.count > 0
                    && drop.slot == -1
                    && drop.raw.is_none()
                    && drop.coin_source.is_none()
                    && usize::from(drop.scene) == 2000 + index
                    && *key == drop.key
                    && *key == 200000 + u32::from(drop.scene)
            })
}

fn same_event_revision(current: i64, observed: i64) -> bool {
    current == observed
}

#[cfg(test)]
#[test]
fn changed_revision_is_not_current_event_authority() {
    assert!(!same_event_revision(24, 23));
    assert!(!same_event_revision(22, 23));
}

fn committed_event_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    now: i64,
    current_owner: bool,
    require_loaded: bool,
) -> Result<bool, StoreError> {
    let Some(proof) = runtime.story3150_event.as_ref() else {
        return Ok(false);
    };
    Ok(event_scope_shape(runtime)
        && runtime.killed_by_map == proof.killed
        && proof.row == serde_json::to_value(row).map_err(|_| invalid())?
        && proof.entered == runtime.dungeon_entered_at_ticks
        && same_event_revision(snapshot.revision, proof.revision)
        && proof.ground == runtime.ground_drops
        && cell_scope(snapshot, row, runtime, current_owner, now, require_loaded)?)
}

// An ordinary first wear must not enter the unproven break/auto-repair path.
fn safe_wear(row: &CharacterRecord, now: i64) -> Result<bool, StoreError> {
    let state = row.state()?;
    if crate::skill_switch_projection::prune_missing_on_commit(row, &state, now)? != state {
        return Ok(false);
    }
    if let Some(equipment) = state.get("equipment").and_then(Value::as_array) {
        for entry in equipment {
            let Some(part) = entry.get(0).and_then(Value::as_i64) else {
                continue;
            };
            if !matches!(part, 11 | 12..=16 | 25) {
                continue;
            }
            let Some(item) = entry
                .get(1)
                .and_then(Value::as_u64)
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| *id > 0 && *id <= i32::MAX as u32)
            else {
                continue;
            };
            let max = crate::repair_catalog::max_durability(item)?;
            let current = state
                .get("durability")
                .and_then(|d| d.get((65536 + part).to_string()))
                .and_then(Value::as_i64)
                .filter(|v| (0..=i64::from(i32::MAX)).contains(v))
                .unwrap_or(i64::from(max))
                .min(i64::from(max));
            if current == 1 {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub(super) fn event_request_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    body: &[u8],
    now: i64,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if body.len() != 38 || body[4..].iter().any(|&b| b != 0) || !combat_cell(runtime.map_id) {
        return Ok(false);
    }
    let actor = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    if !current_actor(runtime.map_id, actor) {
        return Ok(false);
    }
    let observed = committed_event_scope(snapshot, row, runtime, now, current_owner, true)?;
    if observed && runtime.room_kills.contains(&actor) {
        return Ok(true);
    }
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    Ok((if observed {
        row.level < 70
    } else {
        row.level < 17
    }) && !premium.active(84, now)
        && (observed || first_room_scope(snapshot, row, runtime, current_owner, now, true)?)
        && (!runtime.room_kills.is_empty() || safe_wear(row, now)?))
}

/// Duplicate recognition is bound to the durable current witness. Its replay
/// has no modifier/provider effects; a new actor must recheck those guards.
pub(super) fn observed_duplicate(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    body: &[u8],
    now: i64,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(body.len() == 38
        && body[4..].iter().all(|&b| b == 0)
        && combat_cell(runtime.map_id)
        && runtime.room_kills.contains(&u32::from_le_bytes(
            body[..4].try_into().map_err(|_| invalid())?,
        ))
        && committed_event_scope(snapshot, row, runtime, now, current_owner, true)?)
}

/// The only creator is the successful existing source XP/wear commit chain.
/// Bind exact after-row, current run, unchanged account/other rows/globals,
/// and actual produced ground; no completion or reward authority is granted.
pub(super) fn record_event_after_commit(
    before: &NativeAccountSnapshot,
    old: &CharacterRecord,
    original: &RoomRuntime,
    after: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &mut RoomRuntime,
    now: i64,
) -> Result<(), StoreError> {
    let prior = committed_event_scope(before, old, original, now, true, true)?;
    if !(prior || first_room_scope(before, old, original, true, now, true)?)
        || !combat_cell(original.map_id)
        || runtime.map_id != original.map_id
        || runtime.dungeon_entered_at_ticks != original.dungeon_entered_at_ticks
        || runtime.story3150_event != original.story3150_event
        || !event_scope_shape(runtime)
        || !original
            .killed_by_map
            .iter()
            .filter(|(map, _)| **map != original.map_id)
            .eq(runtime
                .killed_by_map
                .iter()
                .filter(|(map, _)| **map != original.map_id))
        || !original.room_kills.is_subset(&runtime.room_kills)
        || runtime.room_kills.len() != original.room_kills.len() + 1
        || !original
            .ground_drops
            .iter()
            .all(|(key, drop)| runtime.ground_drops.get(key) == Some(drop))
        || !cell_scope(after, row, runtime, true, now, true)?
        || before.account.id != after.account.id
        || before.account.created != after.account.created
        || before.account.password_hash != after.account.password_hash
        || before.account.other != after.account.other
        || before.globals != after.globals
        || !before
            .characters
            .iter()
            .filter(|r| r.id != old.id)
            .eq(after.characters.iter().filter(|r| r.id != row.id))
        || row.level >= 70
    {
        return Err(invalid());
    }
    let mut identity = old.clone();
    identity.level = row.level;
    identity.state_json = row.state_json.clone();
    if identity != *row {
        return Err(invalid());
    }
    let a = old.state()?;
    let b = row.state()?;
    let a = a.as_object().ok_or_else(invalid)?;
    let b = b.as_object().ok_or_else(invalid)?;
    let keys = a.keys().chain(b.keys()).collect::<BTreeSet<_>>();
    let changed = keys
        .into_iter()
        .filter(|k| a.get(*k) != b.get(*k))
        .collect::<Vec<_>>();
    if changed.iter().any(|k| {
        !matches!(
            k.as_str(),
            "exp" | "level" | "skills" | "sp_spent" | "expert_job" | "durability"
        )
    }) {
        return Err(invalid());
    }
    let growth = changed.iter().any(|k| k.as_str() != "durability");
    let wear = changed.iter().any(|k| k.as_str() == "durability");
    if (!original.room_kills.is_empty() && wear)
        || after.revision - before.revision != i64::from(growth) + i64::from(wear)
    {
        return Err(invalid());
    }
    runtime.story3150_event = Some(VerifiedStory3150Event {
        row: serde_json::to_value(row).map_err(|_| invalid())?,
        revision: after.revision,
        entered: runtime.dungeon_entered_at_ticks,
        ground: runtime.ground_drops.clone(),
        killed: runtime.killed_by_map.clone(),
    });
    Ok(())
}

pub(super) fn retreat_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    now: i64,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(
        first_room_scope(snapshot, row, runtime, current_owner, now, true)?
            || committed_event_scope(snapshot, row, runtime, now, current_owner, true)?,
    )
}

/// The current owner may load the original adjacent cell, retaining the
/// exact prior committed per-map proof. C37 must never reset current kills.
pub(super) fn loading_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
    require_loaded: bool,
) -> Result<bool, StoreError> {
    Ok(
        first_room_scope(snapshot, row, runtime, current_owner, now, require_loaded)?
            || (matches!(runtime.map_id, 76173..=76176)
                && runtime.room_kills.is_empty()
                && committed_event_scope(
                    snapshot,
                    row,
                    runtime,
                    now,
                    current_owner,
                    require_loaded,
                )?),
    )
}

// The only newly proven source movement: loaded first cell to the original
// adjacent second cell. No reverse/new room, combat, or durable mutation.
pub(super) fn plan_move(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    runtime: &RoomRuntime,
    now: i64,
    current_owner: bool,
) -> Result<crate::ordinary3_room::Ordinary3RoomPlan, StoreError> {
    let mut out = crate::ordinary3_room::Ordinary3RoomPlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: vec![],
    };
    let reply = |accepted| EntryPacket {
        class: 1,
        opcode: 45,
        body: if accepted { vec![1] } else { vec![0, 20, 0] },
        compressed: false,
    };
    let source_current = first_room_scope(snapshot, row, runtime, current_owner, now, true)?
        || committed_event_scope(snapshot, row, runtime, now, current_owner, true)?;
    let destination = match (runtime.map_id, body.get(..2)) {
        (76171, Some([0, 1])) => Some((76172, 1, second_room_body()?)),
        (76172, Some([1, 1])) => Some((76173, 2, third_room_body()?)),
        (76173, Some([1, 2])) => Some((76174, 3, fourth_room_body()?)),
        (76174, Some([2, 2])) => Some((76175, 4, fifth_room_body()?)),
        (76175, Some([3, 2])) => Some((76176, 5, sixth_room_body()?)),
        _ => None,
    };
    // Original 3150 does not require full clear to move. The current proof
    // only ties existing committed events to this owner; zero is valid too.
    if !source_current || body.len() != 64 || body[10] != 0 || destination.is_none() {
        out.packets.push(reply(false));
        return Ok(out);
    }
    let (map_id, room, map_body) = destination.ok_or_else(invalid)?;
    let next = &mut out.runtime;
    next.map_id = map_id;
    next.room = room;
    next.room_kills.clear();
    next.phase = "DungeonSelect".into();
    next.room_load = true;
    let map = crate::ordinary3_room::visit(next, map_body);
    if !loading_scope(snapshot, row, next, current_owner, now, false)? {
        return Err(invalid());
    }
    out.packets.push(reply(true));
    out.packets.push(EntryPacket {
        class: 0,
        opcode: 29,
        body: map,
        compressed: false,
    });
    Ok(out)
}

/// The ordinary source exit planner must propose only the proven rest save
/// and restored town location before its existing independent CAS. No
/// settlement/collection/title or receipt operation can enter this slice.
pub(super) fn retreat_plan_matches(
    row: &CharacterRecord,
    before: &RoomRuntime,
    plan: &crate::ordinary3_exit::Ordinary3ExitPlan,
) -> Result<bool, StoreError> {
    let mut expected = row.clone();
    let mut state = row.state()?;
    state["town_rest_seconds"] = json!(600);
    expected.state_json = plan.character.state_json.clone();
    let rest_matches = if let Some(rest) = plan.rest_candidate.as_ref() {
        rest.id == row.id && rest.account_id == row.account_id && rest.state()? == state
    } else {
        false
    };
    Ok(rest_matches
        && plan.title_candidate.is_none()
        && plan.town_rest_reset == Some(600)
        && plan.character == expected
        && plan.character.state()? == state
        && plan.runtime.phase == "Town"
        && plan.runtime.town == before.pre_dungeon_town
        && plan.runtime.area == before.pre_dungeon_area
        && plan.runtime.x == before.pre_dungeon_x
        && plan.runtime.y == before.pre_dungeon_y
        && plan.runtime.dir == before.pre_dungeon_dir
        && !plan.runtime.settlement_started
        && !plan.runtime.settlement_published)
}

/// Only the proven prefix of the fixed source route is active; C7/C4 or
/// disconnect remains independent. No combat or rewards.
pub(super) fn first_slice_active(runtime: &RoomRuntime) -> bool {
    runtime.dungeon_id == 8
        && runtime.siroco_chain_quest == 3150
        && matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
}

/// After actual C7/C4 the original source clears the active room fields,
/// but retains SirocoChainQuest and ActiveDungeonRoute as inert metadata.
/// This is only the post-commit C34 owner-HUD scope, never entry/combat
/// authority and never a reason to rewrite the retained source runtime.
pub(super) fn handin_progress_town_scope(runtime: &RoomRuntime) -> Result<bool, StoreError> {
    if runtime.phase != "Town"
        || runtime.dungeon_id != 0
        || runtime.map_id != 0
        || runtime.room != 0
        || runtime.kills != 0
        || runtime.op43_count != 0
        || runtime.op31_sent
        || runtime.room_load
        || runtime.settlement_started
        || runtime.pending_room.is_some()
        || !runtime.loaded_rooms.is_empty()
        || !runtime.killed_by_map.is_empty()
        || !runtime.room_kills.is_empty()
        || !runtime.picked_drops.is_empty()
        || !runtime.accepted_quests.is_empty()
    {
        return Ok(false);
    }
    match runtime.siroco_chain_quest {
        0 => Ok(runtime.active_dungeon_route.is_none()),
        3150 => Ok(runtime.active_dungeon_route.as_ref()
            == Some(&serde_json::to_value(layout()?).map_err(|_| invalid())?)),
        _ => Ok(false),
    }
}

pub(super) fn downstream_blocked(opcode: u16) -> bool {
    matches!(
        opcode,
        18 | 38 | 39 | 43 | 40 | 41 | 46 | 117 | 69 | 70 | 71 | 72
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handin_progress_only_on_inactive_own_town_after_reselect() {
        let mut runtime = RoomRuntime {
            phase: "Town".into(),
            ..Default::default()
        };
        assert!(handin_progress_town_scope(&runtime).unwrap());
        runtime.siroco_chain_quest = 3150;
        runtime.active_dungeon_route = Some(serde_json::to_value(layout().unwrap()).unwrap());
        // Source explicitly retains the old route and published flag
        // across C7/C4; neither is new live authority.
        runtime.settlement_published = true;
        assert!(handin_progress_town_scope(&runtime).unwrap());
        for phase in ["Dungeon", "DungeonSelect", "CharacterList"] {
            let mut wrong = runtime.clone();
            wrong.phase = phase.into();
            assert!(!handin_progress_town_scope(&wrong).unwrap());
        }
        let mut wrong = runtime.clone();
        wrong.dungeon_id = 8;
        assert!(!handin_progress_town_scope(&wrong).unwrap());
        wrong = runtime.clone();
        wrong.pending_room = Some([0, 0, 76171]);
        assert!(!handin_progress_town_scope(&wrong).unwrap());
        wrong = runtime.clone();
        wrong.accepted_quests = vec![3150];
        assert!(!handin_progress_town_scope(&wrong).unwrap());
        wrong = runtime.clone();
        wrong.siroco_chain_quest = 3149;
        assert!(!handin_progress_town_scope(&wrong).unwrap());
        wrong = runtime.clone();
        wrong.active_dungeon_route = Some(json!({"quest":3150}));
        assert!(!handin_progress_town_scope(&wrong).unwrap());
    }

    #[test]
    fn downstream_scope_excludes_every_unrelated_quest_operation() {
        for op in [18, 38, 39, 43, 40, 41, 46, 117, 69, 70, 71, 72] {
            assert!(downstream_blocked(op));
        }
        for op in [16, 37, 42, 45, 4, 7] {
            assert!(!downstream_blocked(op));
        }
    }

    #[test]
    fn source_current_actor_set_excludes_other_source_cells() {
        for (map, first, last) in [
            (76172, 404, 408),
            (76173, 409, 414),
            (76174, 415, 422),
            (76175, 423, 428),
            (76176, 429, 429),
        ] {
            assert!((first..=last).all(|actor| current_actor(map, actor)));
            assert!(!current_actor(map, first - 1));
            assert!(!current_actor(map, last + 1));
        }
        let bad = RoomRuntime {
            map_id: 76175,
            kills: 1,
            room_kills: BTreeSet::from([429]),
            killed_by_map: BTreeMap::from([(76175, BTreeSet::from([429]))]),
            ..Default::default()
        };
        assert!(!event_scope_shape(&bad));
    }

    #[test]
    fn first_room_serialization_only_contains_source_friends() {
        let body = first_room_body().unwrap();
        assert!(body.len() == 67 && body[0..3] == [0, 0, 0] && body[13] == 1);
        assert_eq!(u32::from_le_bytes(body[14..18].try_into().unwrap()), 76171);
        assert_eq!(body[18], 2);
        assert_eq!(body[40], 1);
        assert_eq!(body[62], 1);
        assert_eq!(body[63..], [0, 0, 0, 255]);
        for phase in ["Town", "CharacterList", "DungeonSelect", "Dungeon"] {
            let runtime = RoomRuntime {
                phase: phase.into(),
                dungeon_id: 8,
                siroco_chain_quest: 3150,
                ..Default::default()
            };
            assert_eq!(
                first_slice_active(&runtime),
                matches!(phase, "DungeonSelect" | "Dungeon")
            );
        }
    }
}
