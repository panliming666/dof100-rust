//! Read-only owner Adventure view from two current related Town peers.
//! No cache adoption, peer publication, award, persistence or selection.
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
    // Reading and planning the complete shared view must not silently rebind
    // or consume a newer session generation. No other peer is written to:
    // Source skips the shared challenge notification for an equal cache.
    if live_roles(services, snapshot)? != live
        || !endpoints_current(services, session, other_peer, &other)?
        || !both_town(services, &own, &peer)?
        || !session
            .endpoint
            .warm_adventure_peer()
            .map_err(db)?
            .is_some_and(|current| own.same_view(&current))
        || !other
            .warm_adventure_peer()
            .map_err(db)?
            .is_some_and(|current| peer.same_view(&current))
    {
        return Ok(None);
    }
    Ok(Some(packets))
}
