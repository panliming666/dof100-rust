//! Fixed fd72 first9501 original room projection and private stage core.
//! Unregistered: the genuine paid-entry witness type is intentionally not
//! defined here. The actual store path must supply it before integration.
use super::{MessageKey, Services, Session, SharedWriter, db, send};
use crate::{room_loading::RoomRuntime, store::VerifiedAcceleration9501Entry};
use dof100_domain::native_acceleration_9501_metadata::FIRST_SOURCE_ROUTE as ROUTE;
use std::io;

fn index(map: u32) -> Option<usize> {
    ROUTE.rooms.iter().position(|r| r.map == map)
}

fn source_actors(map: u32) -> Option<Vec<u16>> {
    let i = index(map)?;
    let offset: usize = ROUTE.rooms[..i].iter().map(|r| r.monsters.len()).sum();
    (0..ROUTE.rooms[i].monsters.len())
        .map(|j| u16::try_from(402 + offset + j).ok())
        .collect()
}

/// Original full N29 projection for a first visit, not a live actor witness.
/// The caller must already possess the actual current run and first visit.
fn first_room_body(map: u32) -> Option<Vec<u8>> {
    let room = ROUTE.rooms.get(index(map)?)?;
    let actors = source_actors(map)?;
    let mut out = vec![0u8; 23 + 22 * actors.len()];
    out[0] = room.x;
    out[1] = room.y;
    out[3..7].copy_from_slice(&523124044u32.to_le_bytes());
    out[7] = ROUTE.difficulty;
    out[9] = 1;
    out[13] = 1;
    out[14..18].copy_from_slice(&room.map.to_le_bytes());
    out[18] = u8::try_from(actors.len()).ok()?;
    for (i, id) in actors.into_iter().enumerate() {
        let at = 19 + 22 * i;
        out[at + 2..at + 6].copy_from_slice(&u32::try_from(i).ok()?.to_le_bytes());
        out[at + 6..at + 8].copy_from_slice(&id.to_le_bytes());
        out[at + 8..at + 12].copy_from_slice(&room.monsters[i].to_le_bytes());
        out[at + 12] = ROUTE.basis;
        out[at + 13] = if room.boss_slots.contains(&u8::try_from(i).ok()?) {
            3
        } else {
            0
        };
        out[at + 16] = 255;
    }
    *out.last_mut()? = 255;
    Some(out)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Stage {
    Pending(usize),
    Loaded(usize),
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct StageCore {
    stage: Stage,
}
impl StageCore {
    fn cell(i: usize) -> Option<[u32; 3]> {
        let room = ROUTE.rooms.get(i)?;
        Some([u32::from(room.x), u32::from(room.y), room.map])
    }
    fn route_shape(r: &RoomRuntime) -> bool {
        r.dungeon_id == 9501
            && r.dungeon_difficulty == 2
            && r.active_dungeon_route.is_none()
            && r.siroco_chain_quest == 0
            && !r.player_dead
            && !r.settlement_started
            && !r.settlement_published
            && !r.op31_sent
            && r.killed_by_map.is_empty()
            && r.room_kills.is_empty()
            && r.ground_drops.is_empty()
    }
    fn observe_loaded(&mut self, r: &RoomRuntime) -> Option<()> {
        if self.stage != Stage::Pending(0)
            || !Self::route_shape(r)
            || r.phase != "Dungeon"
            || r.map_id != 310307
            || r.room != 0
            || r.pending_room.is_some()
            || r.loaded_rooms.as_slice() != [[0, 0, 310307]]
        {
            return None;
        }
        self.stage = Stage::Loaded(0);
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_first_source_room() {
        assert_eq!(source_actors(310307), Some(vec![402, 403]));
        assert_eq!(first_room_body(310307).unwrap().len(), 67);
        assert!(source_actors(0).is_none());
    }
}

/// Connection-local; no serde/restore from raw state. Only paid known store
/// result below can construct it. Keep as Session field, clear on actual
/// ordinary reselection or exit; not a generic RoomRuntime admission flag.
pub(super) struct Run9501 {
    witness: VerifiedAcceleration9501Entry,
    core: StageCore,
}
impl Run9501 {
    fn from_paid(witness: VerifiedAcceleration9501Entry) -> Self {
        Self {
            witness,
            core: StageCore {
                stage: Stage::Pending(0),
            },
        }
    }
    fn matches(&self, s: &Session, v: &Services) -> io::Result<bool> {
        let Some(row) = s.selected.as_ref() else {
            return Ok(false);
        };
        let Some(cached) = s.owner_snapshot.as_ref() else {
            return Ok(false);
        };
        if !StageCore::route_shape(&s.room_runtime)
            || !super::ordinary_card_owner(s, v)?
            || !self.witness.matches_current_row(
                cached,
                row,
                s.room_runtime.dungeon_entered_at_ticks,
            )
        {
            return Ok(false);
        }
        let actual = v.store.account_snapshot(&row.account_id).map_err(db)?;
        if !self
            .witness
            .matches_current_row(&actual, row, s.room_runtime.dungeon_entered_at_ticks)
        {
            return Ok(false);
        }
        let Some(profile) = super::growth_roster_designation_delivery::capture_profile(v) else {
            return Ok(false);
        };
        if profile.is_closed() {
            return Ok(false);
        }
        let now = (v.clock.unix_millis()? / 1000) as i64;
        let current = v
            .store
            .growth_welcome_current_read(&row.account_id, row.id, now)
            .map_err(db)?;
        let again = v
            .store
            .growth_welcome_current_read(&row.account_id, row.id, now)
            .map_err(db)?;
        Ok(self.witness.matches_current_read(&current)
            && current == again
            && super::ordinary_card_owner(s, v)?)
    }
}

fn install_paid(runtime: &mut RoomRuntime, ticks: i64) -> Option<()> {
    let first = ROUTE.rooms.first()?;
    if ticks <= 0 || runtime.phase != "Town" {
        return None;
    }
    runtime.pre_dungeon_town = runtime.town;
    runtime.pre_dungeon_area = runtime.area;
    runtime.pre_dungeon_x = runtime.x;
    runtime.pre_dungeon_y = runtime.y;
    runtime.pre_dungeon_dir = runtime.dir;
    runtime.dungeon_id = ROUTE.dungeon;
    runtime.dungeon_difficulty = ROUTE.difficulty;
    runtime.map_id = first.map;
    runtime.room = 0;
    runtime.in_login_room = false;
    runtime.active_dungeon_route = None;
    runtime.siroco_chain_quest = 0;
    runtime.ground_drops.clear();
    runtime.player_dead = false;
    runtime.kills = 0;
    runtime.op43_count = 0;
    runtime.picked_drops.clear();
    runtime.room_kills.clear();
    runtime.killed_by_map.clear();
    runtime.destroyed_quest_objects.clear();
    runtime.loaded_rooms.clear();
    runtime.pending_story_object = None;
    runtime.settlement_started = false;
    runtime.settlement_published = false;
    runtime.op31_sent = false;
    runtime.cards = crate::ordinary3_settlement::OrdinaryCardState::default();
    runtime.entry_pet_serial = 0;
    runtime.material_run_paid = false;
    runtime.pet_fatigue_paid = 0;
    runtime.special_peer_ready_map = 0;
    runtime.special_peer_published_map = 0;
    runtime.dungeon_entered_at_ticks = ticks;
    runtime.phase = "DungeonSelect".to_owned();
    runtime.pending_room = Some([u32::from(first.x), u32::from(first.y), first.map]);
    Some(())
}

fn fatigue_body() -> [u8; 10] {
    let mut out = [0u8; 10];
    out[0] = 3;
    out[2] = 156;
    out
}
fn info28() -> [u8; 38] {
    let mut out = [0u8; 38];
    out[..4].copy_from_slice(&ROUTE.dungeon.to_le_bytes());
    out[4] = 2;
    out[8] = 2;
    out[10] = 255;
    out[11] = 255;
    out[16] = 12;
    out[20..24].fill(255);
    out
}

/// Original selector for this independently proved current owner only.
/// Do not register this or entry until full return lifecycle has been reviewed.
pub(super) fn selector(
    writer: &mut SharedWriter,
    s: &Session,
    v: &Services,
    request: &[u8],
) -> io::Result<bool> {
    if !request.is_empty() || s.acceleration9501.is_some() {
        return Ok(false);
    }
    let Some(scope) = super::growth_welcome_delivery::current_natural_lv2_confirmed_scope(s, v)
    else {
        return Ok(false);
    };
    if !scope.still_current() {
        return Ok(false);
    }
    send(writer, 1, 15, &[1, 1, 0])?;
    send(writer, 0, 27, &[0; 47])?;
    Ok(true)
}

pub(super) fn enter(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    request: &[u8],
    now: u64,
) -> io::Result<bool> {
    if request != [29, 37, 0, 0, 2] || s.acceleration9501.is_some() {
        return Ok(false);
    }
    let original = s.room_runtime.clone();
    if original.phase != "Town"
        || original.town != 38
        || original.area != 1
        || s.scene_guild != 0
        || s.scene_circle != 0
        || original.wisdom.is_some()
        || original.active_dungeon_route.is_some()
        || original.story3146_terminal.is_some()
        || original.story3146_settled.is_some()
        || original.story3147_entry.is_some()
        || original.story3148_entry.is_some()
        || original.story3149_entry.is_some()
        || original.story3150_event.is_some()
        || original.story3151_entry.is_some()
    {
        return Ok(false);
    }
    let Some(scope) = super::growth_welcome_delivery::current_natural_lv2_confirmed_scope(s, v)
    else {
        return Ok(false);
    };
    if !scope.still_current() {
        return Ok(false);
    }
    if let Some(binding) = s.endpoint.binding().map_err(db)?
        && v.town_presence
            .lock()
            .map_err(|_| io::Error::other("town-view lock"))?
            .has_multiple_current(&binding)
    {
        return Ok(false);
    }
    let ticks = crate::room_session::entered_at_ticks(now).map_err(db)?;
    let mut next = original;
    install_paid(&mut next, ticks).ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
    let room = first_room_body(ROUTE.entrance)
        .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
    let paid = v.store.commit_first9501_paid(&scope, ticks, request);
    drop(scope);
    let known = match paid {
        Ok(known) => known,
        Err(crate::store::StoreError::CommitOutcomeUnknown) => {
            return Err(db(crate::store::StoreError::CommitOutcomeUnknown));
        }
        Err(_) => {
            send(writer, 1, 16, &[0, 20, 0])?;
            return Ok(true);
        }
    };
    let (saved, witness) = known.into_parts();
    let id = saved.character.id;
    s.adopt_roster_snapshot(&saved.snapshot);
    s.selected = Some(saved.character);
    s.owner_snapshot = Some(saved.snapshot);
    s.room_runtime = next;
    s.acceleration9501 = Some(Run9501::from_paid(witness));
    // Same ordinary solo N9 projection as prepare_ordinary3_entry:
    // existing native actor region99/channel14, no party/peer fields.
    send(writer, 0, 9, &[1, 0, 15, 39, 0, 0, 99, 14, 0, 3, 0])?;
    let mut ack = vec![1, 3];
    ack.extend(id.to_le_bytes());
    send(writer, 1, 16, &ack)?;
    send(writer, 0, 28, &info28())?;
    send(writer, 0, 29, &room)?;
    send(writer, 0, 36, &fatigue_body())?;
    Ok(true)
}

/// Initially only the first paid-load operation. Other room operations
/// remain unregistered until exact return/movement/full clear are installed.
pub(super) fn first_load(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    request: &[u8],
) -> io::Result<bool> {
    let Some(mut run) = s.acceleration9501.take() else {
        return Ok(false);
    };
    let mut next = s.room_runtime.clone();
    let valid = request.is_empty()
        && next.phase == "DungeonSelect"
        && run.core.stage == Stage::Pending(0)
        && next.pending_room == StageCore::cell(0)
        && next.loaded_rooms.is_empty()
        && run.matches(s, v)?;
    if !valid {
        s.acceleration9501 = Some(run);
        return Ok(false);
    }
    let cell = next
        .pending_room
        .take()
        .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
    next.loaded_rooms.push(cell);
    next.phase = "Dungeon".to_owned();
    if run.core.observe_loaded(&next).is_none() {
        s.acceleration9501 = Some(run);
        return Ok(false);
    }
    s.room_runtime = next;
    s.acceleration9501 = Some(run);
    send(writer, 1, 37, &[1])?;
    send(writer, 0, 30, &[0; 5])?;
    send(writer, 0, 36, &fatigue_body())?;
    Ok(true)
}

pub(super) fn return_first(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    request: &[u8],
    now: i64,
) -> io::Result<bool> {
    let Some(run) = s.acceleration9501.take() else {
        return Ok(false);
    };
    if !request.is_empty() || run.core.stage != Stage::Loaded(0) || !run.matches(s, v)? {
        s.acceleration9501 = Some(run);
        return Ok(false);
    }
    let row = s
        .selected
        .as_ref()
        .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
    let snapshot = s
        .owner_snapshot
        .as_ref()
        .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
    let profile =
        crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now).map_err(db)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)
        .map_err(db)?;
    // Exactly the existing prepare_town_exit_command own actor projection.
    let actor = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &snapshot.account.id,
            i32::from(row.id),
        )
        .map_err(db)?,
        guild_id: s.scene_guild,
        guild_group: s.scene_circle,
    };
    let view = s.room_runtime.exit_view();
    let context = crate::town_exit::TownExitContext {
        selected: true,
        current_owner: true,
        now,
        runtime: &view,
        actor: &actor,
    };
    let plan = crate::town_exit::plan_first9501_incomplete(
        snapshot,
        row,
        request,
        &context,
        &s.room_runtime,
        &run.witness,
    )
    .map_err(db)?;
    if plan.character != *row {
        return Err(db(crate::store::StoreError::InvalidRecord));
    }
    s.room_runtime.apply_exit(plan.runtime);
    s.room_runtime.map_id = 0;
    s.room_runtime.room = 0;
    s.room_runtime.pending_room = None;
    s.room_runtime.loaded_rooms.clear();
    s.room_runtime.room_kills.clear();
    s.room_runtime.killed_by_map.clear();
    s.room_runtime.ground_drops.clear();
    s.room_runtime.settlement_started = false;
    s.room_runtime.settlement_published = false;
    s.room_runtime.op31_sent = false;
    for packet in plan.packets {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    // Source C42 ACK then original current confirmed view, no write or
    // new entry marker. Same active profile already verified by run.matches.
    let mut prompt = [0u8; 14];
    prompt[1] = 1;
    for n in [2, 6, 10] {
        prompt[n..n + 4].copy_from_slice(&1i32.to_le_bytes());
    }
    send(writer, 0, 1605, &prompt)?;
    send(writer, 0, 1606, &[0; 12])?;
    for packet in crate::growth_welcome_first::info_packets(false) {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(true)
}
