//! Optional single-player season. An owned session and an admitted
//! lobby are required in addition to the dungeon number.
use super::*;
use crate::{
    anton_maps::AntonRun,
    anton_wire::{self as wire, Request},
    store::anton86::inspect,
    town_entry::EntryPacket,
};
use dof100_domain::anton86::{AntonRaid, AntonState};
#[path = "game_anton86_resume.rs"]
mod resume;
#[path = "game_anton86_shop.rs"]
mod shop;
pub(super) use resume::{Resumes, suspend};

// A global raid tab, a bare town location or a team in combat cannot
// authorize a lobby NPC purchase. The active trial owns the location.
pub(super) fn exchange_lobby(s: &Session, shop: u32) -> bool {
    let (Some(t), Some(row)) = (&s.anton86, &s.selected) else {
        return false;
    };
    let room = &s.room_runtime;
    let area = (room.town, room.area);
    row.id == t.owner
        && !t.paid
        && t.map.is_none()
        && t.raid.state() == AntonState::Recruiting
        && matches!(
            (shop, t.raid.is_luke(), area, t.team.is_some()),
            (10257, false, (19, 1), false)
                | (10257, false, (19, 2), true)
                | (10258, true, (32, 3), false)
                | (10258, true, (32, 4), true)
        )
}

fn physical(s: &Session) -> Result<CharacterRecord, StoreError> {
    let row = s.selected.as_ref().ok_or(StoreError::InvalidRecord)?;
    let snapshot = s.owner_snapshot.as_ref().ok_or(StoreError::InvalidRecord)?;
    let cached = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::RevisionConflict)?;
    if row != cached && *row != crate::selection_switch::source_selected_runtime(snapshot, cached)?
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok(cached.clone())
}

fn card_payload(loot: &crate::store::anton86::Loot) -> Option<(u8, u32, u16)> {
    u16::try_from(loot.count)
        .ok()
        .filter(|&n| n > 0)
        .map(|n| (loot.flags, loot.item, n))
}
const GROUP: u8 = 99;
const LINE: u8 = 14;
pub(super) struct Trial {
    party: crate::ordinary_party::OrdinaryParties,
    selecting: bool,
    movie_skipped: bool,
    movie_completed: bool,
    owner: u16,
    team: Option<wire::Raid>,
    raid: AntonRaid,
    map: Option<AntonRun>,
    entered: u64,
    paid: bool,
    cost_checked: bool,
    gate_pending: bool,
    defeat_until: Option<u64>,
}
impl Trial {
    fn lobby(owner: u16, luke: bool) -> Self {
        Self {
            owner,
            party: Default::default(),
            selecting: false,
            movie_skipped: false,
            movie_completed: false,
            team: None,
            raid: if luke {
                AntonRaid::luke90()
            } else {
                AntonRaid::default()
            },
            map: None,
            entered: 0,
            paid: false,
            cost_checked: false,
            gate_pending: false,
            defeat_until: None,
        }
    }
    fn take_gate(&mut self) -> bool {
        self.gate_pending
            && self.raid.state() == AntonState::Fighting
            && self.map.is_none()
            && std::mem::take(&mut self.gate_pending)
    }
    fn refresh(&mut self, now: u64, tickets: u16) -> Vec<EntryPacket> {
        self.team
            .as_mut()
            .map(|r| r.project(&self.raid, now, tickets, self.paid))
            .unwrap_or_default()
    }
}
fn roster(
    party: &crate::ordinary_party::Party,
    f: [u8; 10],
    refresh: bool,
) -> io::Result<EntryPacket> {
    let stats = (
        u16::from_le_bytes([f[0], f[1]]),
        u16::from_le_bytes([f[2], f[3]]),
    );
    let body = crate::ordinary_party::view_with_refresh(party, GROUP, LINE, &[stats], refresh)
        .ok_or_else(|| io::Error::other("invalid Anton squad"))?;
    Ok(wire::notice(9, body))
}
pub(super) fn area(
    s: &mut Session,
    id: u16,
    town: u32,
    zone: u8,
    x: u16,
    y: u16,
) -> Vec<EntryPacket> {
    let rt = &mut s.room_runtime;
    rt.phase = "Town".into();
    rt.town = town;
    rt.area = zone.into();
    rt.x = x.into();
    rt.y = y.into();
    rt.dir = 5;
    rt.in_login_room = town == 38 && zone == 1;
    rt.dungeon_id = 0;
    rt.map_id = 0;
    rt.room = 0;
    rt.pending_room = None;
    rt.player_dead = false;
    rt.seria_motion = None;
    rt.loaded_rooms.clear();
    rt.room_kills.clear();
    rt.killed_by_map.clear();
    let mut pos = id.to_le_bytes().to_vec();
    pos.extend(town.to_le_bytes());
    pos.push(zone);
    let mut users = pos[2..].to_vec();
    users.extend(1u16.to_le_bytes());
    users.extend(id.to_le_bytes());
    for v in [&mut pos, &mut users] {
        v.extend(x.to_le_bytes());
        v.extend(y.to_le_bytes());
        // A normal town transfer precedes the attack-force waiting area.
        v.extend([5, u8::from(matches!((town, zone), (19, 2) | (32, 4)))]);
    }
    users.push(1);
    vec![wire::notice(23, pos), wire::notice(24, users)]
}
fn staging(s: &mut Session, id: u16, gate: bool) -> Vec<EntryPacket> {
    if s.anton86.as_ref().is_some_and(|t| t.raid.is_luke()) {
        area(s, id, 32, 4, 790, 320)
    } else if gate {
        area(s, id, 19, 2, 1006, 459)
    } else {
        area(s, id, 19, 2, 710, 320)
    }
}
fn send_packet(w: &mut SharedWriter, packet: EntryPacket) -> io::Result<()> {
    w.write_packet(
        MessageKey {
            class: packet.class,
            opcode: packet.opcode,
        },
        &packet.body,
        packet.compressed,
    )
}
fn packets(w: &mut SharedWriter, items: Vec<EntryPacket>) -> io::Result<bool> {
    for item in items {
        send_packet(w, item)?;
    }
    Ok(true)
}
fn deny(w: &mut SharedWriter, op: u16) -> io::Result<bool> {
    packets(w, vec![wire::fail(op)])
}
// A wiped solo party has no other member who could leave the room.
// Treat the end of the defeat countdown like retreat, never a clear.
fn retreat(
    w: &mut SharedWriter,
    s: &mut Session,
    now: u64,
    tickets: u16,
    requested: bool,
) -> io::Result<bool> {
    let Some(t) = s.anton86.as_mut() else {
        return Ok(false);
    };
    let Some(visit) = t.raid.visit() else {
        return deny(w, 42);
    };
    let Some(map) = t.map.as_ref() else {
        return deny(w, 42);
    };
    if t.raid.abort(visit, now).is_err() {
        return deny(w, 42);
    }
    let id = t.owner;
    let mut items = vec![wire::participation(map.dungeon(), false, id)];
    t.map = None;
    t.defeat_until = None;
    items.extend(t.refresh(now, tickets));
    items.extend(staging(s, id, false));
    if requested {
        items.push(wire::ack(42))
    }
    packets(w, items)
}
// N581 starts a client countdown. Publish the fighting state even if the
// client is idle and waiting for the gate before sending its next command.
pub(super) fn poll(
    w: &mut SharedWriter,
    s: &mut Session,
    svc: &Services,
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(s, svc)? {
        return Ok(());
    }
    let (Some(t), Some(row)) = (&mut s.anton86, &s.selected) else {
        return Ok(());
    };
    if t.owner != row.id || !t.paid {
        return Ok(());
    }
    let changed = t.raid.tick(now);
    if t.defeat_until.is_some_and(|end| now >= end) && t.raid.visit().is_some() && t.map.is_some() {
        let tickets = inspect(row, now).map_err(db)?.tickets;
        retreat(w, s, now, tickets, false)?;
        return Ok(());
    }
    if !changed {
        return Ok(());
    }
    let id = t.owner;
    let access = inspect(row, now).map_err(db)?;
    for p in t.refresh(now, access.tickets) {
        send_packet(w, p)?
    }
    if t.take_gate() {
        packets(w, staging(s, id, true))?;
        return Ok(());
    }
    if t.raid.visit().is_none() && t.map.take().is_some() {
        packets(w, staging(s, id, false))?;
    }
    Ok(())
}

pub(super) fn dispatch(
    w: &mut SharedWriter,
    s: &mut Session,
    svc: &Services,
    op: u16,
    b: &[u8],
    ms: u64,
    remote: bool,
) -> io::Result<bool> {
    let now = ms / 1000;
    let Some(row) = s.selected.as_ref() else {
        s.anton86 = None;
        return Ok(false);
    };
    let id = row.id;
    if s.anton86.as_ref().is_some_and(|t| t.owner != id) || matches!(op, 1 | 4 | 7 | 8) {
        if remote {
            suspend(s, svc, now);
        } else {
            s.anton86 = None;
        }
        return Ok(false);
    }
    let luke = !remote && row.level == 90;
    let (home, wait) = if luke {
        ((32, 3), (32, 4))
    } else {
        ((19, 1), (19, 2))
    };
    let radio = op == 36 && b.len() == 21 && b.starts_with(&[19, 0, 0, 0, 1]);
    let warp = if luke {
        op == 36 && b.len() == 21 && b.starts_with(&[32, 0, 0, 0, 3])
    } else {
        radio
    };
    let purchase = remote && op == 21 && shop::routed(b);
    let rejoin = if remote && op == 660 {
        let Some(Request::Rejoin(id)) = wire::parse(op, b) else {
            return deny(w, op);
        };
        Some(id)
    } else {
        None
    };
    let lobby = radio || warp || rejoin.is_some();
    if s.anton86.is_none() && !lobby && !purchase {
        return Ok(false);
    }
    if !current_town_owner(s, svc)? {
        return Ok(false);
    }
    let row = row.clone();
    let loc = (s.room_runtime.town, s.room_runtime.area);
    let Some(binding) = s
        .endpoint
        .binding()
        .map_err(db)?
        .filter(|x| x.character == id && x.account == row.account_id)
    else {
        return deny(w, op);
    };
    if remote && (row.level != 86 || s.ordinary_run.is_some()) {
        return deny(w, op);
    }
    if purchase {
        if s.room_runtime.phase != "Town" || s.anton86.as_ref().is_some_and(|t| t.map.is_some()) {
            return deny(w, op);
        }
        return shop::purchase(w, s, svc, b, now as i64);
    }
    if remote && s.anton86.is_some() && matches!(op, 10 | 11 | 14) {
        return deny(w, op);
    }
    if lobby && s.anton86.is_none() {
        if svc
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town lock"))?
            .current_party(&binding)
            .is_some()
        {
            return deny(w, op);
        }
        if s.room_runtime.phase != "Town"
            || loc != (38, 1)
            || !matches!(row.level, 86 | 90)
            || !inspect(&row, now).is_ok_and(|a| a.quest)
        {
            return deny(w, op);
        }
        if remote {
            if let Some(items) = resume::resume(s, svc, &row, &binding, now, rejoin)? {
                return packets(w, items);
            }
            if rejoin.is_some() {
                return deny(w, op);
            }
        }
        s.anton86 = Some(Trial::lobby(id, luke));
        return packets(w, area(s, id, home.0, home.1 as u8, 875, 305));
    }
    let physical_row = if matches!(op, 36 | 652 | 658) {
        if remote {
            physical(s).ok()
        } else {
            Some(row.clone())
        }
    } else {
        None
    };
    let Some(t) = s.anton86.as_mut() else {
        return Ok(false);
    };
    let Ok(access) = inspect(&row, now) else {
        return deny(w, op);
    };
    if t.raid.is_luke() != luke || !access.quest || !matches!(row.level, 86 | 90) {
        return deny(w, op);
    }
    if t.raid.tick(now) {
        for p in t.refresh(now, access.tickets) {
            send_packet(w, p)?
        }
        if t.take_gate() {
            packets(w, staging(s, id, true))?;
        } else if t.map.is_some() && t.raid.visit().is_none() {
            t.map = None;
            packets(w, staging(s, id, false))?;
        }
    }
    let Some(t) = s.anton86.as_mut() else {
        return Ok(false);
    };
    // Ships are not public town resume points. Apply native position updates
    // locally instead of asking the ordinary street planner about town 19.
    if matches!(op, 35 | 623) && (loc == home || loc == wait) && t.map.is_none() {
        if b.len() == if op == 35 { 7 } else { 13 } {
            s.room_runtime.x = u16::from_le_bytes([b[0], b[1]]).into();
            s.room_runtime.y = u16::from_le_bytes([b[2], b[3]]).into();
            s.room_runtime.dir = b[4];
        }
        return Ok(true);
    }
    if matches!(op, 10 | 11) && b.get(2).is_some_and(|k| matches!(k, 0 | 15)) {
        return deny(w, op);
    }
    if matches!(op, 12 | 13 | 105) {
        if op == 12 {
            if loc != wait
                || s.room_runtime.phase != "Town"
                || !wire::confirms_solo(b)
                || !t.paid
                || !matches!(t.raid.state(), AntonState::Preparing | AntonState::Fighting)
                || !t.team.as_ref().is_some_and(|r| r.solo_leader(id))
            {
                return deny(w, op);
            }
            if t.party.party(&binding).is_none() && t.party.create(&binding).is_none() {
                return deny(w, op);
            }
        }
        if op == 13 {
            if b.len() != 4 || t.map.is_some() || t.raid.state() == AntonState::Reward {
                return deny(w, op);
            }
            let previous = t.party.leave(&binding).map(|p| p.id).unwrap_or(0);
            t.selecting = false;
            return packets(
                w,
                vec![
                    wire::ack(13),
                    wire::notice(9, crate::ordinary_party::solo_view(GROUP, LINE, previous)),
                ],
            );
        }
        if let Some(party) = t.party.party(&binding) {
            let mut items = vec![];
            if op == 12 {
                items.push(wire::ack(12))
            }
            items.push(roster(
                party,
                crate::daily_session::fatigue_body(&row, now as i64),
                false,
            )?);
            return packets(w, items);
        }
        return Ok(false);
    }
    // The standalone gateway pins radio-E, where Zactor explicitly
    // confirms the cost. Ordinary travel never starts a raid: C650 stage 1,
    // the bound solo lobby, and the exact waiting area must agree.
    let radio_menu =
        remote || (cfg!(test) && std::env::var("ANTON_QA_ZACTOR").as_deref() == Ok("radio-E"));
    let confirmed = radio_menu
        && warp
        && loc == wait
        && t.team.is_some()
        && t.map.is_none()
        && t.cost_checked
        && matches!(
            t.raid.state(),
            AntonState::Recruiting | AntonState::Intermission
        );
    #[cfg(test)]
    if op == 36 && b.len() == 21 {
        eprintln!(
            "anton-ui move from={loc:?} to={:?} confirmed={confirmed}",
            &b[..5]
        );
    }
    let menu_select = radio_menu
        && warp
        && loc == wait
        && t.team.is_some()
        && t.map.is_none()
        && t.paid
        && t.raid.state() == AntonState::Fighting;
    if op == 36 && t.map.is_none() && !confirmed && !menu_select {
        if t.team.is_some() {
            return deny(w, 36);
        }
        // C657 can be followed by C13 and a duplicate C36 to the lobby.
        if warp && loc == home {
            return packets(w, area(s, id, home.0, home.1 as u8, 875, 305));
        }
        if b.starts_with(&[38, 0, 0, 0, 1]) || b.starts_with(&[19, 0, 0, 0, 0]) {
            s.anton86 = None;
            return packets(w, area(s, id, 38, 1, 450, 234));
        }
        return deny(w, 36);
    }
    // The selector's delayed close must not cancel an already loading room.
    if op == 132 && loc == wait && t.team.is_some() && b.is_empty() {
        if t.map.is_some() || !t.selecting {
            return Ok(true);
        }
        t.selecting = false;
        return packets(w, staging(s, id, false));
    }
    #[cfg(test)]
    if op == 16 && b.len() == 25 {
        eprintln!(
            "anton-ui C16 id={} difficulty={} party={} phase={:?} selecting={}",
            u32::from_le_bytes(b[..4].try_into().unwrap()),
            b[4],
            t.party.party(&binding).is_some(),
            t.raid.state(),
            t.selecting
        );
    }
    if menu_select || matches!(op, 15 | 16) {
        let Some(party) = t.party.party(&binding) else {
            return deny(w, op);
        };
        if op == 16 && !t.selecting {
            return deny(w, op);
        }
        if loc != wait
            || t.team.is_none()
            || !t.paid
            || t.map.is_some()
            || t.raid.state() != AntonState::Fighting
            || s.room_runtime.phase != "Town"
        {
            return deny(w, op);
        }
        if op == 15 || menu_select {
            let mut items = wire::selector(&t.raid);
            items.extend(t.refresh(now, access.tickets));
            t.selecting = true;
            return packets(w, items);
        }
        let Some(map) = AntonRun::enter(b) else {
            eprintln!("anton-local C16 invalid map or options");
            return deny(w, 16);
        };
        if t.raid.enter(map.dungeon() as u16, now).is_err() {
            return deny(w, 16);
        }
        let fatigue = crate::daily_session::fatigue_body(&row, now as i64);
        let roster_packet = roster(party, fatigue, luke)?;
        let entries = map.entry_packets(id, roster_packet, fatigue);
        t.selecting = false;
        let rt = &mut s.room_runtime;
        rt.phase = "Dungeon".into();
        rt.dungeon_id = map.dungeon();
        rt.map_id = map.cell()[2];
        rt.room = map.room_index();
        t.defeat_until = None;
        t.map = Some(map);
        t.entered = ms;
        return packets(w, entries);
    }
    if let Some(map) = t.map.as_mut() {
        if op == 40 {
            if b.len() != 6 || s.room_runtime.phase != "Dungeon" {
                return deny(w, op);
            }
            if !s.room_runtime.player_dead {
                let Some(visit) = t.raid.visit() else {
                    return deny(w, op);
                };
                if t.raid.record_death(visit, now).is_err() {
                    return deny(w, op);
                }
                t.defeat_until = Some(now.saturating_add(10));
                s.room_runtime.player_dead = true;
                s.room_runtime.potion_ready_at.clear();
            }
            let mut dead = id.to_le_bytes().to_vec();
            dead.extend([0, 0]);
            return packets(w, vec![wire::notice(32, dead)]);
        }
        if op == 41 || (s.room_runtime.player_dead && matches!(op, 45 | 46)) {
            return deny(w, op);
        }
        if op == 42 && b.is_empty() {
            return retreat(w, s, now, access.tickets, true);
        }
        if matches!(op, 37 | 39 | 45) {
            #[cfg(test)]
            if luke && matches!(op, 37 | 45) {
                eprintln!(
                    "luke-room C{op} from={:?} target={:?} layer={:?}",
                    map.cell(),
                    b.get(..2),
                    b.get(10)
                );
            }
            let Some(mut items) =
                map.command(op, b, crate::daily_session::fatigue_body(&row, now as i64))
            else {
                return Ok(true);
            };
            s.room_runtime.map_id = map.cell()[2];
            s.room_runtime.room = map.room_index();
            if op == 37 {
                // CN100 waits for USER_STATE after loading before sending a door request.
                // An empty entrance has no combat updates to refresh that state.
                if luke && !s.room_runtime.player_dead {
                    let [lo, hi] = id.to_le_bytes();
                    items.insert(2, wire::notice(3, vec![1, lo, hi, 1]));
                }
                items.push(wire::participation(map.dungeon(), true, id));
                items.extend(t.refresh(now, access.tickets));
            }
            return packets(w, items);
        }
        if op == 46 {
            if !map.can_settle(b) {
                return deny(w, 46);
            }
            let Some(visit) = t.raid.visit() else {
                return deny(w, 46);
            };
            if t.raid.clear(visit, now).is_err() {
                return deny(w, 46);
            }
            let elapsed = ms.saturating_sub(t.entered).min(u32::MAX as u64) as u32;
            let mut items = vec![
                wire::notice(34, crate::ordinary3_settlement::play_result(id, elapsed, 0)),
                wire::participation(map.dungeon(), false, id),
            ];
            t.map = None;
            items.extend(t.refresh(now, access.tickets));
            if t.raid.state() == AntonState::Reward {
                t.movie_skipped = false;
                t.movie_completed = false;
                items.push(wire::result(
                    t.raid.phase(),
                    t.raid.clear_seconds(),
                    t.raid.deaths(),
                ))
            }
            items.extend(staging(s, id, false));
            return packets(w, items);
        }
        if op == 36 {
            return deny(w, op);
        }
    }
    if !confirmed && !matches!(op, 650..=662 | 1353) {
        return Ok(false);
    }
    #[cfg(test)]
    if matches!(op, 650 | 656 | 657 | 658 | 1353) {
        eprintln!("anton-ui op={op} first={:?}", b.first());
    }
    let Some(req) = (if confirmed {
        Some(Request::Start)
    } else {
        wire::parse(op, b)
    }) else {
        return deny(w, op);
    };
    if let Request::Info { part, id } = req {
        return packets(w, vec![wire::info(t.team.as_ref(), part, id)]);
    }
    if let Request::Create {
        title,
        filter,
        kind,
    } = req
    {
        // The Luke NPC sends C656 kind 0 on the ordinary shared line.
        // The validated lobby and the character stage select the raid.
        if kind == 1 && !luke {
            return deny(w, op);
        }
        if loc != home || s.room_runtime.phase != "Town" || t.team.is_some() {
            return deny(w, op);
        }
        let Some(mut team) = wire::Member::new(id, &row.name, row.job, access.grow)
            .and_then(|m| wire::Raid::new(GROUP, LINE, title, filter, m))
        else {
            return deny(w, op);
        };
        team.bind_lobby(luke, kind);
        if team.assign(id, 1, 0).is_none() {
            return deny(w, op);
        }
        let mut items = team.created();
        t.team = Some(team);
        items.extend(staging(s, id, false));
        return packets(w, items);
    }
    let Some(team) = t.team.as_mut() else {
        return deny(w, op);
    };
    let mut items = vec![];
    match req {
        Request::Cost(stage) => {
            t.cost_checked |= stage == 1;
            items.push(team.entry_cost(t.paid || access.tickets > 0, access.tickets));
            items.push(wire::ack(op));
        }
        Request::Waiting(_) => items.push(wire::ack(op)),
        Request::Manager {
            action: 0,
            target,
            party,
        } if target == u32::from(id) && party == 1 && t.raid.state() == AntonState::Recruiting => {
            if team.assign(id, party as u8, 0).is_none() {
                return deny(w, op);
            }
            items.extend([team.modify(false), team.roster(), wire::ack(op)])
        }
        Request::Leave(actor)
            if actor == id && t.map.is_none() && t.raid.state() != AntonState::Reward =>
        {
            if let Some(party) = t.party.leave(&binding) {
                items.push(wire::notice(
                    9,
                    crate::ordinary_party::solo_view(GROUP, LINE, party.id),
                ))
            }
            items.extend([team.removed(), wire::ack(op)]);
            *t = Trial::lobby(id, luke);
            items.extend(area(s, id, home.0, home.1 as u8, 875, 305))
        }
        Request::Start if loc == wait && s.room_runtime.phase == "Town" && t.map.is_none() => {
            if !team.solo_leader(id) {
                return deny(w, op);
            }
            // A second click during countdown only acknowledges the original
            // start. Repeating N581 would prompt another auto-party C12.
            if t.paid && t.raid.state() == AntonState::Preparing {
                return packets(w, vec![wire::ack(op)]);
            }
            let first = !t.paid;
            if !t.paid {
                if !access.can_enter {
                    let mut items = vec![wire::fail(op)];
                    crate::ordinary3_entry::feedback(
                        &mut items,
                        if access.weekly >= dof100_domain::anton86::WEEKLY_CLEAR_LIMIT {
                            "本周该攻坚战通关次数已用完。"
                        } else if luke {
                            "请先准备黑白的守护。"
                        } else {
                            "请先准备一张有效的安徒恩门票。"
                        },
                    )
                    .map_err(db)?;
                    return packets(w, items);
                }
                let Some(physical) = &physical_row else {
                    return deny(w, op);
                };
                let saved = match svc.store.commit_anton86_start(physical, &mut t.raid, now) {
                    Ok(saved) => saved,
                    Err(StoreError::CommitOutcomeUnknown) => {
                        return Err(db(StoreError::CommitOutcomeUnknown));
                    }
                    Err(_) => return deny(w, op),
                };
                t.paid = true;
                items.extend(saved.packets);
                s.selected = Some(saved.character);
                s.owner_snapshot = Some(saved.snapshot);
            } else if t.raid.prepare(now).is_err() {
                return deny(w, op);
            }
            t.gate_pending = confirmed;
            if !confirmed {
                items.push(wire::ack(op));
            }
            items.extend(t.refresh(now, access.tickets.saturating_sub(u16::from(first))));
            items.push(wire::notice(581, vec![]));
            if let Some(snapshot) = s.owner_snapshot.clone() {
                s.adopt_roster_snapshot(&snapshot);
            }
        }
        Request::Card { kind, card } if t.paid && t.map.is_none() && loc == wait => {
            if t.raid.selected_card(kind) == Some(card) {
                return packets(w, vec![wire::ack(op)]);
            }
            let Some(physical) = &physical_row else {
                return deny(w, op);
            };
            let saved = match svc
                .store
                .commit_anton86_card(physical, &mut t.raid, kind, card, now)
            {
                Ok(saved) => saved,
                Err(StoreError::CommitOutcomeUnknown) => {
                    return Err(db(StoreError::CommitOutcomeUnknown));
                }
                Err(_) => return deny(w, op),
            };
            let results = crate::store::anton86::rewards(&saved.character).map_err(db)?;
            items.extend(saved.packets);
            items.push(wire::ack(op));
            for loot in results {
                items.push(team.reward(loot.kind, loot.card, card_payload(&loot)));
            }
            if t.raid.rewards_complete() {
                items.push(wire::notice(31, vec![1]))
            }
            items.extend(t.refresh(now, access.tickets));
            s.selected = Some(saved.character);
            s.adopt_roster_snapshot(&saved.snapshot);
            s.owner_snapshot = Some(saved.snapshot);
        }
        Request::Movie(action)
            if t.paid && loc == wait && t.map.is_none() && t.raid.state() == AntonState::Reward =>
        {
            items.push(wire::ack(op));
            if action == 0 && !t.movie_skipped && !t.movie_completed {
                items.push(wire::notice(586, vec![]));
                t.movie_skipped = true;
            } else if action == 1 && !t.movie_completed {
                if t.raid.movie_done().is_err() {
                    return deny(w, op);
                }
                t.movie_completed = true;
                items.push(team.state_packet());
                for kind in [0, 1] {
                    items.push(team.reward(kind, 0, None))
                }
            }
        }
        Request::Behavior(body)
            if t.raid.visit().is_some() && t.map.as_ref().is_some_and(AntonRun::loaded) =>
        {
            items.extend([wire::ack(op), wire::notice(569, body.to_vec())]);
        }
        Request::Message(body)
            if t.raid.visit().is_some() && t.map.as_ref().is_some_and(AntonRun::loaded) =>
        {
            items.extend([wire::ack(op), wire::notice(575, body)]);
        }
        Request::Symbol { value, op: action }
            if t.map.as_ref().is_some_and(AntonRun::loaded)
                && t.raid.change_barrier(value as u16, action, now).is_ok() =>
        {
            items.push(wire::ack(op));
            items.extend(t.refresh(now, access.tickets));
        }
        _ => return deny(w, op),
    }
    packets(w, items)
}
