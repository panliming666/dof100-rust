//! Fixed original fd72 next 9503 route from actual #785.
//! Current same-session returned9502 proof required; no reconstructed admission.
use super::{MessageKey, Services, Session, SharedWriter, db, send};
use crate::{room_loading::RoomRuntime, store::Verified9503Paid};
use dof100_domain::native_acceleration_9501_metadata::{
    SourceAccelerationRoom, SourceAccelerationRoute,
};
use std::collections::BTreeSet;
use std::io;

const ROUTE: SourceAccelerationRoute = SourceAccelerationRoute {
    dungeon: 9503,
    levels: &[17, 18, 19],
    basis: 17,
    difficulty: 2,
    fatigue: 3,
    clear_exp: 698958,
    entrance: 310321,
    boss: 310327,
    rooms: &[
        SourceAccelerationRoom {
            map: 310321,
            x: 3,
            y: 1,
            exits: 4,
            monsters: &[51, 51, 50],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310322,
            x: 2,
            y: 1,
            exits: 5,
            monsters: &[70, 72, 50, 50, 51, 72, 72],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310323,
            x: 1,
            y: 1,
            exits: 5,
            monsters: &[70, 72, 50, 51, 50, 51],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310324,
            x: 0,
            y: 1,
            exits: 3,
            monsters: &[50, 51, 71, 72, 50, 72],
            boss_slots: &[2],
        },
        SourceAccelerationRoom {
            map: 310325,
            x: 0,
            y: 0,
            exits: 9,
            monsters: &[34, 33, 33, 38, 37, 50094, 33],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310326,
            x: 1,
            y: 0,
            exits: 5,
            monsters: &[39, 50008, 75, 75, 37, 50094, 34],
            boss_slots: &[],
        },
        SourceAccelerationRoom {
            map: 310327,
            x: 2,
            y: 0,
            exits: 4,
            monsters: &[34, 3001, 75, 75, 50094],
            boss_slots: &[1],
        },
    ],
};
fn source_door_link(from_map: u32, to_map: u32) -> bool {
    let Some(from) = ROUTE.rooms.iter().find(|r| r.map == from_map) else {
        return false;
    };
    let Some(to) = ROUTE.rooms.iter().find(|r| r.map == to_map) else {
        return false;
    };
    let (forward, reverse) = match (
        i16::from(to.x) - i16::from(from.x),
        i16::from(to.y) - i16::from(from.y),
    ) {
        (1, 0) => (1, 4),
        (-1, 0) => (4, 1),
        (0, -1) => (2, 8),
        (0, 1) => (8, 2),
        _ => return false,
    };
    from.exits & forward != 0 && to.exits & reverse != 0
}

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
    Terminal,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Death {
    First { terminal: bool },
    Replay,
}

/// Private, incomplete stage core. No public constructor, no deserialize,
/// no route registration, no entry witness constructor. The genuine paid
/// store path must bind actual physical owner and entry tick before adoption.
#[derive(Clone, Debug, Eq, PartialEq)]
struct StageCore {
    stage: Stage,
    confirmed: [BTreeSet<u16>; 7],
}
#[derive(Debug)]
struct NextCell {
    from: usize,
    to: usize,
    entry_tick: i64,
}
impl StageCore {
    fn cell(i: usize) -> Option<[u32; 3]> {
        let r = ROUTE.rooms.get(i)?;
        Some([u32::from(r.x), u32::from(r.y), r.map])
    }
    fn route_shape(r: &RoomRuntime) -> bool {
        r.dungeon_id == ROUTE.dungeon
            && r.dungeon_difficulty == ROUTE.difficulty
            && r.active_dungeon_route.is_none()
            && r.siroco_chain_quest == 0
            && !r.player_dead
            && !r.settlement_published
            && r.ground_drops.is_empty()
    }
    fn loaded(r: &RoomRuntime, i: usize) -> bool {
        Self::cell(i).is_some_and(|c| {
            r.phase == "Dungeon"
                && r.map_id == c[2]
                && usize::try_from(r.room).ok() == Some(i)
                && r.pending_room.is_none()
                && r.loaded_rooms.iter().filter(|v| **v == c).count() == 1
        })
    }
    fn ledger_matches(&self, r: &RoomRuntime, i: usize) -> bool {
        let Some(c) = Self::cell(i) else { return false };
        let expected = self.confirmed[i]
            .iter()
            .copied()
            .map(u32::from)
            .collect::<BTreeSet<_>>();
        r.killed_by_map.get(&c[2]).cloned().unwrap_or_default() == expected
    }
    fn all_ledger_matches(&self, r: &RoomRuntime) -> bool {
        r.killed_by_map.keys().all(|map| index(*map).is_some())
            && (0..ROUTE.rooms.len()).all(|i| self.ledger_matches(r, i))
    }
    fn full(&self, i: usize) -> bool {
        ROUTE
            .rooms
            .get(i)
            .and_then(|r| source_actors(r.map))
            .is_some_and(|ids| self.confirmed[i] == ids.into_iter().collect::<BTreeSet<_>>())
    }
    // The private paid-run wrapper must verify the actual current owner and
    // exact paid-entry token FIRST, then call this only after real C37 adoption.
    fn observe_loaded(&mut self, r: &RoomRuntime) -> Option<()> {
        let Stage::Pending(i) = self.stage else {
            return None;
        };
        if !Self::route_shape(r)
            || !Self::loaded(r, i)
            || !self.all_ledger_matches(r)
            || r.settlement_started
            || r.op31_sent
        {
            return None;
        }
        self.stage = Stage::Loaded(i);
        Some(())
    }
    fn next_cell(&self, r: &RoomRuntime, x: u8, y: u8) -> Option<NextCell> {
        let Stage::Loaded(i) = self.stage else {
            return None;
        };
        let current = ROUTE.rooms.get(i)?;
        let next = ROUTE.rooms.get(i + 1)?;
        if !Self::route_shape(r)
            || !Self::loaded(r, i)
            || !self.full(i)
            || !self.all_ledger_matches(r)
            || r.settlement_started
            || r.op31_sent
            || r.dungeon_entered_at_ticks <= 0
            || (next.x, next.y) != (x, y)
            || !source_door_link(current.map, next.map)
        {
            return None;
        }
        Some(NextCell {
            from: i,
            to: i + 1,
            entry_tick: r.dungeon_entered_at_ticks,
        })
    }
    // Consumes the private pre-movement observation, only after the real
    // original movement has installed its exact current pending room.
    fn observe_move(&mut self, r: &RoomRuntime, next: NextCell) -> Option<()> {
        let Stage::Loaded(i) = self.stage else {
            return None;
        };
        let c = Self::cell(next.to)?;
        if !Self::route_shape(r)
            || next.from != i
            || next.to != i.checked_add(1)?
            || next.entry_tick != r.dungeon_entered_at_ticks
            || r.phase != "Dungeon"
            || r.map_id != c[2]
            || usize::try_from(r.room).ok() != Some(next.to)
            || r.pending_room != Some(c)
            || r.loaded_rooms.contains(&c)
            || r.settlement_started
            || r.op31_sent
            || !self.full(i)
            || !self.all_ledger_matches(r)
        {
            return None;
        }
        self.stage = Stage::Pending(next.to);
        Some(())
    }
    // Pre-mutation validated own actor report. No physical mutation, XP,
    // source notification, authority or runtime kill flag is created here.
    fn observe_death(&mut self, r: &RoomRuntime, id: u16) -> Option<Death> {
        let i = match self.stage {
            Stage::Loaded(i) => i,
            Stage::Terminal => 6,
            Stage::Pending(_) => return None,
        };
        if !Self::route_shape(r)
            || !Self::loaded(r, i)
            || !self.all_ledger_matches(r)
            || !source_actors(r.map_id)?.contains(&id)
        {
            return None;
        }
        if self.confirmed[i].contains(&id) {
            if self.stage == Stage::Terminal && (!r.settlement_started || !r.op31_sent) {
                return None;
            }
            return Some(Death::Replay);
        }
        if self.stage == Stage::Terminal || r.settlement_started || r.op31_sent {
            return None;
        }
        self.confirmed[i].insert(id);
        let terminal = i == 6 && (0..ROUTE.rooms.len()).all(|j| self.full(j));
        if terminal {
            self.stage = Stage::Terminal;
        }
        Some(Death::First { terminal })
    }
    fn terminal(&self, r: &RoomRuntime) -> bool {
        self.stage == Stage::Terminal
            && Self::route_shape(r)
            && Self::loaded(r, 6)
            && r.op31_sent
            && r.settlement_started
            && self.all_ledger_matches(r)
            && (0..ROUTE.rooms.len()).all(|i| self.full(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_first_source_room() {
        assert_eq!(source_actors(310321), Some(vec![402, 403, 404]));
        assert_eq!(first_room_body(310321).unwrap().len(), 89);
        assert!(source_actors(0).is_none());
        let starts = [402u16, 405, 412, 418, 424, 431, 438];
        let counts = [3usize, 7, 6, 6, 7, 7, 5];
        assert_eq!(counts.iter().sum::<usize>(), 41);
        for (i, room) in ROUTE.rooms.iter().enumerate() {
            assert_eq!(
                source_actors(room.map).unwrap(),
                (starts[i]..starts[i] + counts[i] as u16).collect::<Vec<_>>()
            );
            let body = first_room_body(room.map).unwrap();
            assert_eq!((body[0], body[1]), (room.x, room.y));
            assert_eq!(body.len(), 23 + 22 * counts[i]);
            for j in 0..counts[i] {
                assert_eq!(
                    body[19 + 22 * j + 13],
                    if (i == 3 && j == 2) || (i == 6 && j == 1) {
                        3
                    } else {
                        0
                    }
                );
            }
            if i > 0 {
                assert!(source_door_link(ROUTE.rooms[i - 1].map, room.map));
                assert!(source_door_link(room.map, ROUTE.rooms[i - 1].map));
            }
        }
        assert_eq!(ROUTE.boss, 310327);
        assert_ne!(ROUTE.rooms[3].map, ROUTE.boss);
    }
}

/// Connection-local; no serde/restore from raw state. Only paid known store
/// result below can construct it. Keep as Session field, clear on actual
/// ordinary reselection or exit; not a generic RoomRuntime admission flag.
pub(super) struct Run9503 {
    witness: Verified9503Paid,
    core: StageCore,
    settled: Option<crate::store::Verified9503Settled>,
}
impl Run9503 {
    fn from_paid(witness: Verified9503Paid) -> Self {
        Self {
            witness,
            settled: None,
            core: StageCore {
                stage: Stage::Pending(0),
                confirmed: std::array::from_fn(|_| BTreeSet::new()),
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
            || !self.core.all_ledger_matches(&s.room_runtime)
            || !super::ordinary_card_owner(s, v)?
            || !self.witness.matches_current_row(
                cached,
                row,
                s.room_runtime.dungeon_entered_at_ticks,
            )
        {
            return Ok(false);
        }
        let Some(profile) = super::growth_roster_designation_delivery::capture_profile(v) else {
            return Ok(false);
        };
        if profile.is_closed() {
            return Ok(false);
        }
        Ok(v.store.verify_next9503_paid(&self.witness).map_err(db)?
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
    out[0] = 12;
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
    if !request.is_empty() || s.acceleration9503.is_some() {
        return Ok(false);
    }
    let Some(marker) = s.returned9502.as_ref() else {
        return Ok(false);
    };
    let Some(scope) =
        super::acceleration9502_delivery::Next9503ReturnedCurrent::observe(marker, s, v)?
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
    if request != [31, 37, 0, 0, 2] || s.acceleration9503.is_some() {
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
    let Some(marker) = s.returned9502.as_ref() else {
        return Ok(false);
    };
    let Some(scope) =
        super::acceleration9502_delivery::Next9503ReturnedCurrent::observe(marker, s, v)?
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
    let paid = v
        .store
        .commit_next9503_paid(&scope, ticks, request, (now / 1000) as i64);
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
    s.returned9502 = None;
    s.acceleration9503 = Some(Run9503::from_paid(witness));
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
    let Some(mut run) = s.acceleration9503.take() else {
        return Ok(false);
    };
    let mut next = s.room_runtime.clone();
    let valid = request.is_empty()
        && match run.core.stage {
            Stage::Pending(i) => {
                let expected_phase = if i == 0 { "DungeonSelect" } else { "Dungeon" };
                next.phase == expected_phase
                    && next.pending_room == StageCore::cell(i)
                    && next.loaded_rooms.len() == i
                    && StageCore::cell(i).is_some_and(|c| next.map_id == c[2])
            }
            _ => false,
        }
        && run.matches(s, v)?;
    if !valid {
        s.acceleration9503 = Some(run);
        return Ok(false);
    }
    let cell = next
        .pending_room
        .take()
        .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
    next.loaded_rooms.push(cell);
    next.phase = "Dungeon".to_owned();
    if run.core.observe_loaded(&next).is_none() {
        s.acceleration9503 = Some(run);
        return Ok(false);
    }
    s.room_runtime = next;
    s.acceleration9503 = Some(run);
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
    let Some(run) = s.acceleration9503.take() else {
        return Ok(false);
    };
    if !request.is_empty()
        || !matches!(run.core.stage, Stage::Loaded(_))
        || s.room_runtime.settlement_started
        || !run.matches(s, v)?
    {
        s.acceleration9503 = Some(run);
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
    let plan = crate::town_exit::plan_next9503_incomplete(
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

// Future-only handlers. Do not add the dispatch arms without the actual
// settled return and fresh retained read path installed as one candidate.
pub(super) fn move_forward(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    request: &[u8],
) -> io::Result<bool> {
    let Some(mut run) = s.acceleration9503.take() else {
        return Ok(false);
    };
    let outcome: io::Result<Option<Vec<u8>>> = (|| {
        let &[x, y] = request else {
            return Ok(None);
        };
        if !run.matches(s, v)? {
            return Ok(None);
        }
        let Some(step) = run.core.next_cell(&s.room_runtime, x, y) else {
            return Ok(None);
        };
        let Some(cell) = StageCore::cell(step.to) else {
            return Ok(None);
        };
        let mut next = s.room_runtime.clone();
        next.map_id = cell[2];
        next.room =
            i32::try_from(step.to).map_err(|_| db(crate::store::StoreError::InvalidRecord))?;
        next.pending_room = Some(cell);
        next.room_kills.clear();
        next.special_peer_ready_map = 0;
        next.special_peer_published_map = 0;
        let room =
            first_room_body(cell[2]).ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
        if run.core.observe_move(&next, step).is_none() {
            return Ok(None);
        }
        s.room_runtime = next;
        Ok(Some(room))
    })();
    s.acceleration9503 = Some(run);
    let Some(room) = outcome? else {
        send(writer, 1, 45, &[0, 20, 0])?;
        return Ok(true);
    };
    send(writer, 1, 45, &[1])?;
    send(writer, 0, 29, &room)?;
    send(writer, 0, 36, &fatigue_body())?;
    Ok(true)
}

fn fixed_exp37(level: u8, total: u64, sp: u16) -> Vec<u8> {
    let mut out = vec![0u8; 91];
    out[0] = level;
    out[1..9].copy_from_slice(&total.to_le_bytes());
    out[13..15].copy_from_slice(&sp.to_le_bytes());
    out[15..17].copy_from_slice(&sp.to_le_bytes());
    out
}

pub(super) fn report_known_death(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    request: &[u8],
) -> io::Result<bool> {
    let Some(mut run) = s.acceleration9503.take() else {
        return Ok(false);
    };
    let outcome: io::Result<Option<(u16, Death)>> = (|| {
        let Ok(body) = <&[u8; 4]>::try_from(request) else {
            return Ok(None);
        };
        let Ok(id) = u16::try_from(u32::from_le_bytes(*body)) else {
            return Ok(None);
        };
        if !run.matches(s, v)? {
            return Ok(None);
        }
        let mut core = run.core.clone();
        let Some(death) = core.observe_death(&s.room_runtime, id) else {
            return Ok(None);
        };
        if let Death::First { terminal } = death {
            let mut next = s.room_runtime.clone();
            if !next.room_kills.insert(u32::from(id))
                || !next
                    .killed_by_map
                    .entry(next.map_id)
                    .or_default()
                    .insert(u32::from(id))
            {
                return Ok(None);
            }
            next.kills = next
                .kills
                .checked_add(1)
                .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
            if terminal {
                next.settlement_started = true;
                next.op31_sent = true;
            }
            if !core.all_ledger_matches(&next) || (terminal && !core.terminal(&next)) {
                return Ok(None);
            }
            s.room_runtime = next;
            run.core = core;
        }
        Ok(Some((id, death)))
    })();
    s.acceleration9503 = Some(run);
    let Some((id, death)) = outcome? else {
        return Ok(true);
    };
    let mut ground = [0u8; 9];
    ground[..2].copy_from_slice(&id.to_le_bytes());
    ground[6] = 255;
    send(writer, 0, 38, &ground)?;
    if let Death::First { terminal } = death {
        // Exact paid source Lv17/521000/690; fixed source run no per-kill XP/drop.
        send(writer, 0, 37, &fixed_exp37(17, 521000, 690))?;
        if terminal {
            send(writer, 0, 31, &[0])?;
        }
    }
    Ok(true)
}

// Paste inside exact game_acceleration9503.rs only after replacing StageCore
// with the reviewed full actual private stage; no public constructor.
pub(crate) struct ClearCurrent<'a> {
    session: &'a Session,
    services: &'a Services,
    run: &'a Run9503,
}
impl<'a> ClearCurrent<'a> {
    fn observe(
        session: &'a Session,
        services: &'a Services,
        run: &'a Run9503,
    ) -> io::Result<Option<Self>> {
        if !run.core.terminal(&session.room_runtime) || !run.matches(session, services)? {
            return Ok(None);
        }
        let scope = Self {
            session,
            services,
            run,
        };
        Ok(scope.still_current().then_some(scope))
    }

    pub(crate) fn paid(&self) -> &Verified9503Paid {
        &self.run.witness
    }

    // Called only after observe, before the session's cached row can change.
    pub(crate) fn snapshot(&self) -> &crate::store::NativeAccountSnapshot {
        self.session
            .owner_snapshot
            .as_ref()
            .expect("verified immutable current scope")
    }

    // No database queries while the existing store transaction holds locks.
    // Original actor lifecycle remains bound by command serialization.
    pub(crate) fn still_current(&self) -> bool {
        let Some(row) = self.session.selected.as_ref() else {
            return false;
        };
        let Some(cached) = self.session.owner_snapshot.as_ref() else {
            return false;
        };
        let runtime = &self.session.room_runtime;
        self.run.core.terminal(runtime)
            && self
                .run
                .witness
                .matches_current_row(cached, row, runtime.dungeon_entered_at_ticks)
            && super::ordinary_card_owner(self.session, self.services).unwrap_or(false)
            && super::growth_roster_designation_delivery::capture_profile(self.services)
                .is_some_and(|profile| !profile.is_closed())
    }
}

pub(super) fn settle_known_clear(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    request: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    let Some(mut run) = s.acceleration9503.take() else {
        return Ok(false);
    };
    if run.settled.is_some() || request != [0; 16] {
        s.acceleration9503 = Some(run);
        return Ok(true);
    }
    let Some(scope) = ClearCurrent::observe(s, v, &run)? else {
        s.acceleration9503 = Some(run);
        return Ok(true);
    };
    let ticks = crate::room_session::entered_at_ticks(now_ms).map_err(db)?;
    let elapsed = ticks
        .saturating_sub(s.room_runtime.dungeon_entered_at_ticks)
        .div_euclid(10_000)
        .clamp(0, i64::from(i32::MAX)) as u32;
    let saved = v.store.commit_next9503_clear(&scope);
    let known = match saved {
        Ok(known) => known,
        Err(crate::store::StoreError::CommitOutcomeUnknown) => {
            return Err(db(crate::store::StoreError::CommitOutcomeUnknown));
        }
        Err(_) => {
            s.acceleration9503 = Some(run);
            return Ok(true);
        }
    };
    let (saved, settled) = known.into_parts();
    let row = saved.character.clone();
    let snapshot = saved.snapshot.clone();
    s.adopt_roster_snapshot(&saved.snapshot);
    s.selected = Some(saved.character);
    s.owner_snapshot = Some(saved.snapshot);
    s.room_runtime.settlement_published = true;
    run.settled = Some(settled);
    s.acceleration9503 = Some(run);
    // The genuine committed settlement is adopted once before any send.
    let after_state = row.state().map_err(db)?;
    if row.level != 20 || after_state["exp"] != 1219958 {
        return Err(db(crate::store::StoreError::InvalidRecord));
    }
    let at = (now_ms / 1000) as i64;
    let premium =
        crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id).map_err(db)?;
    let skill = crate::skills::skill19_body(
        &row,
        crate::skills::NativeTpCatalog::pinned().map_err(db)?,
        premium.skill_contract(at),
    )
    .map_err(db)?;
    let quests = crate::quests::NativeQuestCatalog::pinned().map_err(db)?;
    let source = crate::inventory::runtime_row(&snapshot, &row, at).map_err(db)?;
    let events = BTreeSet::new();
    let environment = crate::quests::QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
    let available = quests
        .entry_view(&source, &environment)
        .map_err(db)?
        .available_quest21()
        .to_vec();
    let mut reward35 = vec![0u8; 261];
    reward35[..4].copy_from_slice(&698958u32.to_le_bytes());
    for at in [4, 139, 195] {
        reward35[at] = 1;
    }
    send(
        writer,
        0,
        34,
        &crate::ordinary3_settlement::play_result(row.id, elapsed, 0),
    )?;
    send(writer, 0, 37, &fixed_exp37(20, 1219958, 870))?;
    send(writer, 0, 35, &reward35)?;
    send(writer, 0, 19, &skill)?;
    send(writer, 0, 21, &available)?;
    send(writer, 0, 36, &fatigue_body())?;
    send(writer, 0, 261, &[1])?;
    Ok(true)
}

pub(super) fn return_known_settled(
    writer: &mut SharedWriter,
    s: &mut Session,
    v: &Services,
    request: &[u8],
    now: i64,
) -> io::Result<bool> {
    let Some(run) = s.acceleration9503.take() else {
        return Ok(false);
    };
    let valid: io::Result<bool> = (|| {
        let Some(settled) = run.settled.as_ref() else {
            return Ok(false);
        };
        let Some(row) = s.selected.as_ref() else {
            return Ok(false);
        };
        let Some(snapshot) = s.owner_snapshot.as_ref() else {
            return Ok(false);
        };
        let runtime = &s.room_runtime;
        if !request.is_empty()
            || run.core.stage != Stage::Terminal
            || !runtime.settlement_published
            || !runtime.settlement_started
            || !runtime.op31_sent
            || !StageCore::loaded(runtime, 6)
            || !run.core.all_ledger_matches(runtime)
            || !(0..7).all(|i| run.core.full(i))
            || !settled.matches_current_row(snapshot, row, runtime.dungeon_entered_at_ticks)
            || !super::ordinary_card_owner(s, v)?
        {
            return Ok(false);
        }
        Ok(v.store
            .verify_next9503_settled(&run.witness, settled)
            .map_err(db)?
            && super::ordinary_card_owner(s, v)?)
    })();
    if !valid? {
        s.acceleration9503 = Some(run);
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
    let entry_ticks = s.room_runtime.dungeon_entered_at_ticks;
    let view = s.room_runtime.exit_view();
    let context = crate::town_exit::TownExitContext {
        selected: true,
        current_owner: true,
        now,
        runtime: &view,
        actor: &actor,
    };
    let settled = run
        .settled
        .as_ref()
        .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?;
    let plan = crate::town_exit::plan_next9503_settled(
        snapshot,
        row,
        request,
        &context,
        &s.room_runtime,
        settled,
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
    // Optional new reward witness only after the original real return frames.
    // Failure to observe it leaves the already-completed old return intact.
    s.returned9503 = reward::Returned9503::after_actual_return(run, entry_ticks, s, v)
        .ok()
        .flatten();
    Ok(true)
}

#[path = "game_acceleration9503_reward.rs"]
pub(crate) mod reward;
