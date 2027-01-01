//! Source-proven 3151 first cell and one north adjacent cell only.
//! The layered directory is fixed presentation metadata; later cells,
//! combat, clear and rewards remain unsupported. The live proof begins
//! only with an actual paid current entry.
use crate::{
    ordinary3_entry::{Ordinary3Cell, Ordinary3Layout},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

// Fixed fd72 epic-quest-layouts and extended-quest-rooms override. Actual
// original first entry/room and incomplete return passed #615. The two
// original records at (3,1) retain their distinct layer flags; they are not
// enabled for movement or loading in this slice.
pub(super) fn layout() -> Result<&'static Ordinary3Layout, StoreError> {
    static LAYOUT: OnceLock<Ordinary3Layout> = OnceLock::new();
    Ok(LAYOUT.get_or_init(|| Ordinary3Layout {
        quest: 3151,
        dungeon: 1000,
        first: 76181,
        boss: 76186,
        target: 76187,
        rooms: [
            (76181, 0, 1, false),
            (76182, 0, 0, false),
            (76183, 1, 0, false),
            (76184, 1, 1, false),
            (76185, 2, 1, false),
            (76187, 3, 1, true),
            (76186, 3, 1, false),
        ]
        .into_iter()
        .map(|(id, x, y, layer)| Ordinary3Cell { id, x, y, layer })
        .collect(),
        maze: 1,
        secondary: false,
    }))
}

pub(super) fn first_room_body() -> Result<Vec<u8>, StoreError> {
    // Original source StartMap(76181,523124044), explicit overlay teams.
    // No client-controlled actor/map or subsequent room serialization.
    let mut body = vec![0, 1, 0];
    body.extend(523124044u32.to_le_bytes());
    body.extend([2, 0]);
    body.extend(1u32.to_le_bytes());
    body.push(1);
    body.extend(76181u32.to_le_bytes());
    body.push(9);
    for index in 0..9u32 {
        let friend = index == 8;
        body.extend(0u16.to_le_bytes());
        body.extend(index.to_le_bytes());
        body.extend((402 + index as u16).to_le_bytes());
        body.extend((if friend { 107000907u32 } else { 210u32 }).to_le_bytes());
        body.extend([16, 0, 0, 0, 255]);
        body.extend((if friend { 0u32 } else { 100u32 }).to_le_bytes());
        body.push(u8::from(friend));
    }
    body.extend([0, 0, 0, 255]);
    if body.len() != 221 {
        return Err(invalid());
    }
    Ok(body)
}

// Actual fixed fd72 original north N29 in #636 run52727974831.
// Presentation only: actor type/passive/team are the original base room
// values; no actor is registered for combat or a reward path.
fn north_room_body() -> Result<Vec<u8>, StoreError> {
    let mut body = vec![0, 0, 0];
    body.extend(523124044u32.to_le_bytes());
    body.extend([2, 0]);
    body.extend(1u32.to_le_bytes());
    body.push(1);
    body.extend(76182u32.to_le_bytes());
    body.push(7);
    for index in 0..7u32 {
        body.extend(0u16.to_le_bytes());
        body.extend(index.to_le_bytes());
        body.extend((411 + index as u16).to_le_bytes());
        body.extend((if index < 3 { 5002u32 } else { 210u32 }).to_le_bytes());
        body.extend([16, 0, 0, 0, 255]);
        body.extend(0u32.to_le_bytes());
        body.push(0);
    }
    body.extend([0, 0, 0, 255]);
    if body.len() != 177 {
        return Err(invalid());
    }
    Ok(body)
}

pub(super) fn requested(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    dungeon: u32,
) -> Result<bool, StoreError> {
    Ok(dungeon == 1000
        && (runtime.accepted_quests.contains(&3151)
            || crate::quests::accepted_ids(&row.state()?)?.contains(&3151)))
}
pub(super) struct EntryObservation {
    remaining_fatigue: i32,
}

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
        || runtime.dungeon_id != 0
        || runtime.map_id != 0
        || runtime.room != 0
        || runtime.pending_room.is_some()
        || runtime.pending_story_walk.is_some()
        || runtime.wisdom.is_some()
        || runtime.story3151_entry.is_some()
        || runtime.town != 38
        || runtime.area != 2
        || runtime.player_dead
        || runtime.x <= 0
        || runtime.y <= 0
        || runtime.dir > 7
        || runtime.accepted_quests.as_slice() != [3151]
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
        || !crate::story3150_archive::next_3151_reselect_archive_observed(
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
    if !quests.acceptance_character_eligible(row, 3151)?
        || !quests.requirements_state(3151, &done)
        || !quests.manual_acceptance_scope(3151)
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
        && crate::story3150_archive::next_3151_reselect_archive_observed(
            &new,
            after.job,
            after.level,
        )
        && runtime.phase == "DungeonSelect"
        && runtime.dungeon_id == 1000
        && runtime.dungeon_difficulty == 0
        && runtime.siroco_chain_quest == 3151
        && runtime.active_dungeon_route.as_ref()
            == Some(&serde_json::to_value(layout()?).map_err(|_| invalid())?)
        && runtime.accepted_quests.as_slice() == [3151]
        && runtime.map_id == 76181
        && runtime.room == 0
        && runtime.pending_room == Some([0, 1, 76181])
        && runtime.room_load
        && runtime.loaded_rooms.is_empty()
        && runtime.killed_by_map.is_empty()
        && runtime.ground_drops.is_empty()
        && !runtime.settlement_started
        && !runtime.settlement_published
        && runtime.story3151_entry.is_none()
        && runtime.story3150_event.is_none()
        && runtime.story3150_terminal.is_none()
        && runtime.story3150_settled.is_none()
        && runtime.story3150_claimed.is_none()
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

/// This owner/role/entry proof is minted only after the actual ordinary
/// entry CAS returns this exact candidate; it is not a clearance/receipt.
#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedStory3151Entry {
    revision: i64,
    entered_ticks: i64,
    physical: Value,
    north_visited: bool,
}

impl std::fmt::Debug for VerifiedStory3151Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The exact physical row includes private persisted character data.
        f.debug_struct("VerifiedStory3151Entry")
            .finish_non_exhaustive()
    }
}

pub(super) fn after_saved(
    before: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    prepared: &PreparedSessionCommand,
    runtime: &RoomRuntime,
    entered_ticks: i64,
) -> Result<VerifiedStory3151Entry, StoreError> {
    if prepared.snapshot.revision != before.revision.checked_add(1).ok_or_else(invalid)?
        || prepared.snapshot.account.id != candidate.account_id
        || before.account.id != candidate.account_id
        || prepared.snapshot.globals != before.globals
        || prepared.character != *candidate
        || !prepared
            .snapshot
            .characters
            .iter()
            .any(|row| row == candidate)
        || runtime.dungeon_entered_at_ticks != entered_ticks
        || runtime.story3151_entry.is_some()
    {
        return Err(invalid());
    }
    Ok(VerifiedStory3151Entry {
        revision: prepared.snapshot.revision,
        entered_ticks,
        physical: serde_json::to_value(candidate).map_err(|_| invalid())?,
        north_visited: false,
    })
}

pub(super) fn first_slice_active(runtime: &RoomRuntime) -> bool {
    !runtime.campaign86
        && runtime.dungeon_id == 1000
        && runtime.siroco_chain_quest == 3151
        && matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
}

pub(super) fn loading_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
    require_loaded: bool,
) -> Result<bool, StoreError> {
    let Some(proof) = runtime.story3151_entry.as_ref() else {
        return Ok(false);
    };
    // Other owners may advance the world revision. This is a read-only
    // current-entry observation, not mutation authority: require the exact
    // same physical row and live owner/tick, never an older revision.
    // C42 still commits the retreat against its fresh current snapshot CAS.
    if !current_owner
        || snapshot.account.id != row.account_id
        || snapshot.revision < proof.revision
        || proof.physical != serde_json::to_value(row).map_err(|_| invalid())?
        || snapshot
            .characters
            .iter()
            .filter(|p| p.id == row.id)
            .count()
            != 1
        || !snapshot.characters.iter().any(|p| p == row)
        || proof.entered_ticks != runtime.dungeon_entered_at_ticks
        || runtime.dungeon_entered_at_ticks <= 0
        || !first_slice_active(runtime)
        || runtime.dungeon_difficulty != 0
        || runtime.accepted_quests.as_slice() != [3151]
        || runtime.active_dungeon_route.as_ref()
            != Some(&serde_json::to_value(layout()?).map_err(|_| invalid())?)
        || !runtime.material_run_paid
        || runtime.entry_pet_serial != 0
        || runtime.pet_fatigue_paid != 0
        || runtime.player_dead
        || runtime.kills != 0
        || runtime.op43_count != 0
        || runtime.op31_sent
        || !runtime.room_kills.is_empty()
        || !runtime.killed_by_map.is_empty()
        || !runtime.ground_drops.is_empty()
        || !runtime.picked_drops.is_empty()
        || !runtime.destroyed_quest_objects.is_empty()
        || runtime.pending_story_object.is_some()
        || runtime.settlement_started
        || runtime.settlement_published
        || runtime.cards != crate::ordinary3_settlement::OrdinaryCardState::default()
        || runtime.story3150_event.is_some()
        || runtime.story3150_terminal.is_some()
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
        || !crate::story3150_archive::next_3151_reselect_archive_observed(
            &state, row.job, row.level,
        )
        || !state["story_clear_entry"]
            .as_i64()
            .is_some_and(|old| old > 0 && runtime.dungeon_entered_at_ticks > old)
    {
        return Ok(false);
    }
    Ok(room_stage(runtime, proof.north_visited, require_loaded))
}

// This exact route stage remains private to the actual paid entry witness.
// The north marker is set only by the accepted read-only C45 plan below.
fn room_stage(runtime: &RoomRuntime, north_visited: bool, require_loaded: bool) -> bool {
    let (cell, prior): ([u32; 3], &[[u32; 3]]) = match (runtime.map_id, runtime.room, north_visited)
    {
        (76181, 0, false) => ([0, 1, 76181], &[]),
        (76182, 1, true) => ([0, 0, 76182], &[[0, 1, 76181]]),
        _ => return false,
    };
    let pending = runtime.phase == "DungeonSelect"
        && runtime.room_load
        && runtime.pending_room == Some(cell)
        && runtime.loaded_rooms.as_slice() == prior;
    let ready = runtime.phase == "Dungeon"
        && !runtime.room_load
        && runtime.pending_room.is_none()
        && runtime.loaded_rooms.len() == prior.len() + 1
        && runtime.loaded_rooms.starts_with(prior)
        && runtime.loaded_rooms.last() == Some(&cell);
    ready || (!require_loaded && pending)
}

/// Original reciprocal door first (0,1) -> north (0,0) only.
/// The source does not require combat before this edge; no other cell,
/// return movement, actor mutation, physical save or authority is allowed.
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
    if !loading_scope(snapshot, row, runtime, current_owner, now, true)?
        || (runtime.map_id, runtime.room) != (76181, 0)
        || body.len() != 64
        || body[..2] != [0, 0]
        || body[10] != 0
    {
        out.packets.push(reply(false));
        return Ok(out);
    }
    let next = &mut out.runtime;
    next.map_id = 76182;
    next.room = 1;
    next.phase = "DungeonSelect".into();
    next.room_load = true;
    next.story3151_entry
        .as_mut()
        .ok_or_else(invalid)?
        .north_visited = true;
    let map = crate::ordinary3_room::visit(next, north_room_body()?);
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

pub(super) fn downstream_blocked(opcode: u16) -> bool {
    matches!(
        opcode,
        16 | 18 | 38 | 39 | 40 | 41 | 43 | 45 | 46 | 69 | 70 | 71 | 72 | 117
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_first_room_teams_and_layered_directory() {
        let route = layout().unwrap();
        assert_eq!(
            (
                route.quest,
                route.dungeon,
                route.first,
                route.boss,
                route.target
            ),
            (3151, 1000, 76181, 76186, 76187)
        );
        assert_eq!(route.rooms.len(), 7);
        assert!(route.rooms[5].layer && !route.rooms[6].layer);
        let body = first_room_body().unwrap();
        assert_eq!(body.len(), 221);
        assert_eq!(&body[..2], &[0, 1]);
        assert_eq!(body[18], 9);
        for (index, actor) in body[19..217].chunks_exact(22).enumerate() {
            assert_eq!(
                u16::from_le_bytes(actor[6..8].try_into().unwrap()),
                402 + index as u16
            );
            assert_eq!(
                u32::from_le_bytes(actor[17..21].try_into().unwrap()),
                if index == 8 { 0 } else { 100 }
            );
            assert_eq!(actor[21], u8::from(index == 8));
        }
        for opcode in [16, 18, 38, 39, 40, 41, 43, 45, 46, 69, 70, 71, 72, 117] {
            assert!(downstream_blocked(opcode));
        }
        assert!(!downstream_blocked(37) && !downstream_blocked(42));
    }
    #[test]
    fn fixed_north_room_and_exact_prefix_stage() {
        let body = north_room_body().unwrap();
        assert_eq!(body.len(), 177);
        assert_eq!(&body[..3], &[0, 0, 0]);
        assert_eq!(u32::from_le_bytes(body[14..18].try_into().unwrap()), 76182);
        assert_eq!(body[18], 7);
        for (index, actor) in body[19..173].chunks_exact(22).enumerate() {
            assert_eq!(
                u16::from_le_bytes(actor[6..8].try_into().unwrap()),
                411 + index as u16
            );
            assert_eq!(
                u32::from_le_bytes(actor[8..12].try_into().unwrap()),
                if index < 3 { 5002 } else { 210 }
            );
            assert_eq!(&actor[12..17], &[16, 0, 0, 0, 255]);
            assert_eq!(&actor[17..22], &[0; 5]);
        }
        let mut runtime = RoomRuntime {
            phase: "Dungeon".into(),
            map_id: 76181,
            room: 0,
            loaded_rooms: vec![[0, 1, 76181]],
            ..Default::default()
        };
        assert!(room_stage(&runtime, false, true));
        assert!(!room_stage(&runtime, true, true));
        runtime.map_id = 76182;
        runtime.room = 1;
        runtime.phase = "DungeonSelect".into();
        runtime.room_load = true;
        runtime.pending_room = Some([0, 0, 76182]);
        assert!(!room_stage(&runtime, false, false));
        assert!(room_stage(&runtime, true, false));
        assert!(!room_stage(&runtime, true, true));
        runtime.phase = "Dungeon".into();
        runtime.room_load = false;
        runtime.pending_room = None;
        runtime.loaded_rooms.push([0, 0, 76182]);
        assert!(room_stage(&runtime, true, true));
        assert!(!room_stage(&runtime, false, true));
        runtime.loaded_rooms.reverse();
        assert!(!room_stage(&runtime, true, true));
        runtime.loaded_rooms.reverse();
        runtime.map_id = 76183;
        runtime.room = 2;
        assert!(!room_stage(&runtime, true, true));
    }

    #[test]
    fn retained_route_without_actual_entry_proof_cannot_load_or_retreat() {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 15,
            job: 9,
            state_json: json!({
                "tutorial_finished":true,"accepted_quests":[3151],
                "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150],
                "wisdom_map_ready":{},"npc_quest_ready":{},
                "story_clear_entry":60,
                "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,
                    "card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:3":true,
                    "card:50":true,"pickup:50:1":true,"card:60":true}
            })
            .to_string(),
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        let mut runtime = RoomRuntime {
            phase: "DungeonSelect".into(),
            dungeon_id: 1000,
            map_id: 76181,
            siroco_chain_quest: 3151,
            active_dungeon_route: Some(serde_json::to_value(layout().unwrap()).unwrap()),
            accepted_quests: vec![3151],
            pending_room: Some([0, 1, 76181]),
            room_load: true,
            material_run_paid: true,
            dungeon_entered_at_ticks: 61,
            ..Default::default()
        };
        assert!(first_slice_active(&runtime));
        assert!(!loading_scope(&snapshot, &row, &runtime, true, 0, false).unwrap());
        runtime.phase = "Dungeon".into();
        runtime.pending_room = None;
        runtime.room_load = false;
        runtime.loaded_rooms = vec![[0, 1, 76181]];
        assert!(!loading_scope(&snapshot, &row, &runtime, true, 0, true).unwrap());
        let denied = plan_move(&snapshot, &row, &[0; 64], &runtime, 0, true).unwrap();
        assert_eq!(denied.runtime, runtime);
        assert_eq!(denied.character, row);
        assert_eq!(denied.packets.len(), 1);
        assert_eq!(denied.packets[0].body, [0, 20, 0]);
        runtime.map_id = 76182;
        runtime.room = 1;
        runtime.loaded_rooms.push([0, 0, 76182]);
        assert!(!loading_scope(&snapshot, &row, &runtime, true, 0, true).unwrap());
    }
}
