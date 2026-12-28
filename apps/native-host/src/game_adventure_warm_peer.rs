//! Current warm Adventure views and strictly bounded ordinary preferences.
//! Only verified source skill/preset/weekly display notices may be delivered to a current peer.
use super::*;
use crate::{
    adventure_session::AdventureSession,
    online_delivery::WarmAdventurePeer,
    store::{CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
};

fn live_roles(
    services: &Services,
    snapshot: &NativeAccountSnapshot,
) -> io::Result<Vec<(u16, u32)>> {
    let online = services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?;
    Ok(snapshot
        .characters
        .iter()
        .filter_map(|row| online.get(&row.id).map(|&peer| (row.id, peer)))
        .collect())
}

fn endpoints_current(
    services: &Services,
    caller: &Session,
    other_peer: u32,
    other: &Arc<PeerEndpoint>,
) -> io::Result<bool> {
    let registry = services
        .peer_endpoints
        .lock()
        .map_err(|_| io::Error::other("peer registry lock"))?;
    Ok(registry
        .get(&caller.peer)
        .is_some_and(|endpoint| Arc::ptr_eq(endpoint, &caller.endpoint))
        && registry
            .get(&other_peer)
            .is_some_and(|endpoint| Arc::ptr_eq(endpoint, other)))
}

fn both_town(
    services: &Services,
    caller: &WarmAdventurePeer,
    peer: &WarmAdventurePeer,
) -> io::Result<bool> {
    let town = services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town presence lock"))?;
    Ok(town.current_town_binding(&caller.binding) && town.current_town_binding(&peer.binding))
}

struct DualWarm {
    live: Vec<(u16, u32)>,
    other_peer: u32,
    other: Arc<PeerEndpoint>,
    own: WarmAdventurePeer,
    peer: WarmAdventurePeer,
}

impl DualWarm {
    fn still_current(
        &self,
        session: &Session,
        services: &Services,
        snapshot: &NativeAccountSnapshot,
    ) -> io::Result<bool> {
        Ok(live_roles(services, snapshot)? == self.live
            && endpoints_current(services, session, self.other_peer, &self.other)?
            && both_town(services, &self.own, &self.peer)?
            && session
                .endpoint
                .warm_adventure_peer()
                .map_err(db)?
                .is_some_and(|current| self.own.same_view(&current))
            && self
                .other
                .warm_adventure_peer()
                .map_err(db)?
                .is_some_and(|current| self.peer.same_view(&current)))
    }

    fn publish_preference(
        &self,
        session: &Session,
        services: &Services,
        snapshot: &NativeAccountSnapshot,
        notice: &EntryPacket,
    ) -> io::Result<()> {
        if notice.class != 0
            || !(matches!(notice.opcode, 1878 | 1879)
                || (notice.opcode == 708
                    && crate::adventure_account::valid_weekly_dungeons_selection(&notice.body)))
            || notice.compressed
            || !self.still_current(session, services, snapshot)?
        {
            return Ok(());
        }
        for proof in [&self.own, &self.peer] {
            let Some(physical) = snapshot
                .characters
                .iter()
                .find(|r| r.id == proof.binding.character && r.account_id == proof.binding.account)
            else {
                return Ok(());
            };
            let Ok(runtime) = crate::selection_switch::source_selected_runtime(snapshot, physical)
            else {
                return Ok(());
            };
            if !proof.matches_row(&runtime) {
                return Ok(());
            }
        }
        if !self.still_current(session, services, snapshot)? {
            return Ok(());
        }
        // Source sends precisely this preference notification to the current
        // other account member; no profile cache is adopted or refreshed.
        if self
            .other
            .writer
            .write_packet(
                MessageKey {
                    class: 0,
                    opcode: notice.opcode,
                },
                &notice.body,
                false,
            )
            .is_err()
        {
            services
                .peer_delivery_failures
                .fetch_add(1, Ordering::AcqRel);
            self.other.retire();
        }
        Ok(())
    }
}

fn dual_plan(
    session: &Session,
    services: &Services,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
    live: Vec<(u16, u32)>,
) -> io::Result<Option<(DualWarm, Vec<EntryPacket>)>> {
    if live.len() != 2
        || session.arad_region != 0
        || snapshot.account.id != row.account_id
        || snapshot
            .characters
            .iter()
            .any(|r| r.account_id != snapshot.account.id)
        || !live.contains(&(row.id, session.peer))
    {
        return Ok(None);
    }
    let Some(&(other_id, other_peer)) = live
        .iter()
        .find(|(id, peer)| *id != row.id && *peer != session.peer)
    else {
        return Ok(None);
    };
    let other = {
        services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?
            .get(&other_peer)
            .cloned()
    };
    let Some(other) = other else {
        return Ok(None);
    };
    let (Some(own), Some(peer)) = (
        session.endpoint.warm_adventure_peer().map_err(db)?,
        other.warm_adventure_peer().map_err(db)?,
    ) else {
        return Ok(None);
    };
    if own.binding.account != snapshot.account.id
        || peer.binding.account != snapshot.account.id
        || peer.binding.character != other_id
        || !own.matches_row(row)
        || !own.matches_cache(cache)
        || own.cache.day != peer.cache.day
        || own.cache.challenges != peer.cache.challenges
        || own.cache.progress != peer.cache.progress
        || !endpoints_current(services, session, other_peer, &other)?
        || !both_town(services, &own, &peer)?
    {
        return Ok(None);
    }
    let Some(other_physical) = snapshot.characters.iter().find(|r| r.id == other_id) else {
        return Ok(None);
    };
    let Ok(other_runtime) =
        crate::selection_switch::source_selected_runtime(snapshot, other_physical)
    else {
        return Ok(None);
    };
    if !peer.matches_row(&other_runtime)
        || !matches!(
            crate::adventure_day::warm_owner_overview(snapshot, &other_runtime, &peer.cache, now),
            Ok(Some(_))
        )
    {
        return Ok(None);
    }
    let Ok(Some(packets)) = crate::adventure_day::warm_owner_overview(snapshot, row, cache, now)
    else {
        return Ok(None);
    };
    let dual = DualWarm {
        live,
        other_peer,
        other,
        own,
        peer,
    };
    // Revalidate both transport generations after the pure warm plan.
    if !dual.still_current(session, services, snapshot)? {
        return Ok(None);
    }
    Ok(Some((dual, packets)))
}

pub(super) fn overview(
    session: &Session,
    services: &Services,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
) -> io::Result<Option<Vec<EntryPacket>>> {
    let live = live_roles(services, snapshot)?;
    if live.iter().all(|(_, peer)| *peer == session.peer) {
        // Keep the existing solitary view unchanged.
        return Ok(crate::adventure_day::warm_region_overview(
            snapshot,
            row,
            cache,
            now,
            session.arad_region,
        )
        .ok()
        .flatten());
    }
    Ok(dual_plan(session, services, snapshot, row, cache, now, live)?.map(|(_, packets)| packets))
}

pub(super) fn edit(
    session: &mut Session,
    services: &Services,
    writer: &mut SharedWriter,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> io::Result<()> {
    let rejected = |writer: &mut SharedWriter| send(writer, 1, opcode, &[0, 1, 0]);
    if !matches!(opcode, 1795 | 1798 | 1799)
        || session.room_runtime.phase != "Town"
        || !session.room_runtime.backpack_init_sent
        || session.entry_quest_pending
        || session.arad_refresh_at != 0
        || !current_town_owner(session, services)?
    {
        return rejected(writer);
    }
    let (Some(row), Ok(Some(cache))) = (session.selected.as_ref(), session.endpoint.adventure())
    else {
        return rejected(writer);
    };
    let Ok(snapshot) = services.store.account_snapshot(&row.account_id) else {
        return rejected(writer);
    };
    let live = live_roles(services, &snapshot)?;
    let dual = if live.iter().all(|(_, peer)| *peer == session.peer) {
        None
    } else {
        let Some((dual, _)) = dual_plan(session, services, &snapshot, row, &cache, now, live)?
        else {
            return rejected(writer);
        };
        if !crate::adventure_day::warm_shared_preference_safe(&snapshot, &cache, opcode, body, now)
            .map_err(db)?
            || !dual.still_current(session, services, &snapshot)?
        {
            return rejected(writer);
        }
        Some(dual)
    };
    let change = match opcode {
        1795 => crate::adventure_day::warm_arad_skill_edit(
            &services.store,
            &snapshot,
            row,
            &cache,
            body,
            now,
        )
        .map_err(db)?
        .map(|v| (v.snapshot, v.notification, v.acknowledgement)),
        1798 | 1799 => crate::adventure_day::warm_arad_preset_edit(
            &services.store,
            &snapshot,
            row,
            &cache,
            opcode,
            body,
            now,
        )
        .map_err(db)?
        .map(|v| (v.snapshot, v.notification, v.acknowledgement)),
        _ => None,
    };
    let Some((saved, notice, ack)) = change else {
        return rejected(writer);
    };
    session.owner_snapshot = Some(saved.clone());
    session.adopt_roster_snapshot(&saved);
    send(writer, 0, notice.opcode, &notice.body)?;
    if let Some(dual) = dual {
        dual.publish_preference(session, services, &saved, &notice)?;
    }
    send(writer, 1, opcode, &ack.body)
}

pub(super) fn weekly(
    session: &mut Session,
    services: &Services,
    writer: &mut SharedWriter,
    body: &[u8],
    now: i64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        return Ok(());
    }
    let rejected = |writer: &mut SharedWriter| send(writer, 1, 783, &[0, 1, 0]);
    if session.room_runtime.phase != "Town"
        || !session.room_runtime.backpack_init_sent
        || session.entry_quest_pending
        || session.arad_refresh_at != 0
        || session.arad_region != 0
    {
        return rejected(writer);
    }
    let (Some(row), Ok(Some(cache))) =
        (session.selected.as_ref(), session.endpoint.adventure())
    else {
        return rejected(writer);
    };
    let Ok(snapshot) = services.store.account_snapshot(&row.account_id) else {
        return rejected(writer);
    };
    let live = live_roles(services, &snapshot)?;
    let dual = if live.iter().all(|(_, peer)| *peer == session.peer) {
        None
    } else {
        let Some((dual, _)) = dual_plan(session, services, &snapshot, row, &cache, now, live)?
        else {
            return rejected(writer);
        };
        if !dual.still_current(session, services, &snapshot)? {
            return rejected(writer);
        }
        Some(dual)
    };
    // The existing weekly preference transaction requires a current warm
    // account, a valid selection and exact unchanged normalized account data.
    // It modifies only the five stored display preferences, never eligibility.
    let Some(preference) = crate::weekly_display::choose(
        &services.store,
        &snapshot,
        row,
        &cache,
        now,
        body,
    )
    .map_err(db)?
    else {
        return rejected(writer);
    };
    let saved = preference.saved.as_ref().unwrap_or(&snapshot);
    if preference.saved.is_some() {
        session.owner_snapshot = Some(saved.clone());
        session.adopt_roster_snapshot(saved);
    }
    send(writer, 0, 708, &preference.body)?;
    if let Some(dual) = dual {
        let notice = EntryPacket {
            class: 0,
            opcode: 708,
            body: preference.body.to_vec(),
            compressed: false,
        };
        dual.publish_preference(session, services, saved, &notice)?;
    }
    Ok(())
}
