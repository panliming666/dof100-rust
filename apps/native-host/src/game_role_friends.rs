//! The role friend view uses existing native owner bindings. No account or
//! online status is accepted from a client request.
use super::{Services, Session, current_town_owner, db, send};
use crate::{
    online_delivery::{OwnerBinding, PeerEndpoint, SharedWriter},
    role_friends,
    store::{CharacterRecord, StoreError},
};
use std::{
    io,
    sync::{Arc, atomic::Ordering},
};

struct Peer {
    endpoint: Arc<PeerEndpoint>,
    binding: OwnerBinding,
    ready: bool,
}
fn peers(services: &Services) -> Result<Vec<Peer>, StoreError> {
    let online = services
        .online
        .lock()
        .map_err(|_| StoreError::Unavailable)?;
    let endpoints = services
        .peer_endpoints
        .lock()
        .map_err(|_| StoreError::Unavailable)?;
    let mut out = Vec::new();
    for (&character, peer) in online.iter() {
        let Some(endpoint) = endpoints.get(peer) else {
            continue;
        };
        let Some(binding) = endpoint.binding()? else {
            continue;
        };
        if binding.character != character {
            continue;
        }
        let ready = endpoint.chat_binding()?.as_ref() == Some(&binding);
        out.push(Peer {
            endpoint: Arc::clone(endpoint),
            binding,
            ready,
        });
    }
    Ok(out)
}
fn body(
    owner: &CharacterRecord,
    all: &[CharacterRecord],
    peers: &[Peer],
    group: u8,
    channel: u16,
) -> Result<Vec<u8>, StoreError> {
    role_friends::list_body(owner, all, group, |row| {
        peers
            .iter()
            .any(|p| {
                p.ready && p.binding.character == row.id && p.binding.account == row.account_id
            })
            .then_some((group, channel))
    })
}
fn channel(now: u64) -> Result<(u8, u16), StoreError> {
    let channel = crate::entry_static::channel1_body(99, 14, (now / 1000) as i64)?;
    Ok((channel[7], u16::from(channel[9])))
}
pub(super) fn selected_body(
    session: &Session,
    services: &Services,
    now: u64,
) -> Result<Vec<u8>, StoreError> {
    let Some(owner) = session
        .selected
        .as_ref()
        .filter(|r| session.account.as_deref() == Some(r.account_id.as_str()))
    else {
        return Ok(vec![0; 8]);
    };
    let (snapshot, all) = services
        .store
        .account_snapshot_with_all_characters(&owner.account_id)?;
    let current = snapshot
        .characters
        .iter()
        .find(|r| r.id == owner.id)
        .ok_or(StoreError::InvalidRecord)?;
    let (group, channel) = channel(now)?;
    body(current, &all, &peers(services)?, group, channel)
}
pub(super) fn change(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    request: &[u8],
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        return send(writer, 1, opcode, &[0, 21, 0]);
    }
    let (group, _) = channel(now).map_err(db)?;
    let Some(target) = role_friends::request(opcode, request, group).map_err(db)? else {
        return send(writer, 1, opcode, &[0, 21, 0]);
    };
    let owner = session.selected.as_ref().expect("current owner");
    let edit = role_friends::execute(&services.store, owner, &target, opcode == 290).map_err(db)?;
    if let Some(saved) = edit.saved {
        session.selected = Some(saved.character);
        session.owner_snapshot = Some(saved.snapshot.clone());
        session.adopt_roster_snapshot(&saved.snapshot);
    }
    send(writer, 1, opcode, if edit.ok { &[1] } else { &[0, 21, 0] })?;
    if edit.ok {
        let view = selected_body(session, services, now).map_err(db)?;
        send(writer, 0, 273, &view)?;
    }
    Ok(())
}
/// Notify only currently bound roles whose own persistent friend list names
/// the changed character. Each delivery verifies that watcher's generation.
pub(super) fn refresh_changed(
    services: &Services,
    previous: Option<u16>,
    current: Option<u16>,
    now: u64,
) -> io::Result<()> {
    if previous.is_none() && current.is_none() {
        return Ok(());
    }
    let peers = peers(services).map_err(db)?;
    let Some(first) = peers.first() else {
        return Ok(());
    };
    let (_, all) = services
        .store
        .account_snapshot_with_all_characters(&first.binding.account)
        .map_err(db)?;
    let (group, channel) = channel(now).map_err(db)?;
    for watcher in &peers {
        let Some(owner) = all
            .iter()
            .find(|r| r.id == watcher.binding.character && r.account_id == watcher.binding.account)
        else {
            continue;
        };
        let ids = match role_friends::ids(owner) {
            Ok(ids) => ids,
            Err(StoreError::InvalidRecord) => continue,
            Err(error) => return Err(db(error)),
        };
        if ![previous, current]
            .into_iter()
            .flatten()
            .any(|id| ids.contains(&u32::from(id)))
        {
            continue;
        }
        let view = match body(owner, &all, &peers, group, channel) {
            Ok(body) => body,
            Err(StoreError::InvalidRecord) => continue,
            Err(error) => return Err(db(error)),
        };
        if let Err(error) = watcher
            .endpoint
            .publish_role_friends(&watcher.binding, &view)
        {
            if watcher.endpoint.writer.retired() {
                services
                    .peer_delivery_failures
                    .fetch_add(1, Ordering::AcqRel);
                watcher.endpoint.retire();
            } else {
                return Err(error);
            }
        }
    }
    Ok(())
}
