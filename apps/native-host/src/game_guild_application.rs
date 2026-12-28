//! Native local guild application and decision dispatch, with current-bound
//! recipient publications. No client-declared authority or external service.
use super::{Services, Session, current_town_owner, db, send};
use crate::{
    guild::{self, GuildRuntime, NativeGuildEntry, application as app, create::feedback},
    online_delivery::{GuildPeerUpdate, OwnerBinding, PeerEndpoint, SharedWriter},
    store::{CharacterRecord, NativeAccountSnapshot, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io,
    sync::{Arc, atomic::Ordering},
};

struct Peer {
    binding: OwnerBinding,
    endpoint: Arc<PeerEndpoint>,
}
fn peers(services: &Services) -> io::Result<Vec<Peer>> {
    let online = services
        .online
        .lock()
        .map_err(|_| io::Error::other("online session lock"))?;
    let endpoints = services
        .peer_endpoints
        .lock()
        .map_err(|_| io::Error::other("peer registry lock"))?;
    let mut result = Vec::new();
    for (&actor, peer) in online.iter() {
        let Some(endpoint) = endpoints.get(peer) else {
            continue;
        };
        let Some(binding) = endpoint.binding().map_err(db)? else {
            continue;
        };
        if binding.character == actor {
            result.push(Peer {
                binding,
                endpoint: Arc::clone(endpoint),
            });
        }
    }
    Ok(result)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn publish(writer: &mut SharedWriter, packets: &[EntryPacket]) -> io::Result<()> {
    for p in packets {
        writer.write_packet(
            MessageKey {
                class: p.class,
                opcode: p.opcode,
            },
            &p.body,
            p.compressed,
        )?;
    }
    Ok(())
}
fn to_peer(
    services: &Services,
    peer: &Peer,
    packets: &[EntryPacket],
    update: Option<GuildPeerUpdate>,
) -> io::Result<()> {
    if let Err(error) = peer.endpoint.publish_guild(&peer.binding, packets, update) {
        if peer.endpoint.writer.retired() {
            services
                .peer_delivery_failures
                .fetch_add(1, Ordering::AcqRel);
            peer.endpoint.retire();
        } else {
            return Err(error);
        }
    }
    Ok(())
}
fn online_runtime(peers: &[Peer], circles: Value) -> GuildRuntime {
    GuildRuntime {
        online: peers
            .iter()
            .filter(|p| p.endpoint.chat_binding().ok().flatten().as_ref() == Some(&p.binding))
            .map(|p| p.binding.character)
            .collect::<BTreeSet<_>>(),
        circles,
    }
}
type BoundSnapshot = (NativeAccountSnapshot, CharacterRecord, Vec<CharacterRecord>);
fn snapshot_for(services: &Services, binding: &OwnerBinding) -> io::Result<Option<BoundSnapshot>> {
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&binding.account)
        .map_err(db)?;
    let row = snapshot
        .characters
        .iter()
        .find(|r| r.id == binding.character)
        .cloned();
    Ok(row.map(|row| (snapshot, row, roster)))
}
fn adopt(session: &mut Session, saved: PreparedSessionCommand) {
    session.selected = Some(saved.character);
    session.owner_snapshot = Some(saved.snapshot.clone());
    session.adopt_roster_snapshot(&saved.snapshot);
}
fn adopt_update(session: &mut Session, update: GuildPeerUpdate) {
    session.selected = Some(update.row);
    session.owner_snapshot = Some(update.snapshot.clone());
    session.adopt_roster_snapshot(&update.snapshot);
    session.scene_guild = update.guild;
    session.scene_circle = update.circle;
    session.guild_circles = update.circles;
}
/// Apply a committed peer guild change only to the same binding, before its next command.
pub(super) fn adopt_pending(session: &mut Session) -> io::Result<()> {
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return Ok(());
    };
    if session
        .selected
        .as_ref()
        .is_some_and(|r| r.id == binding.character && r.account_id == binding.account)
        && let Some(update) = session.endpoint.take_guild_update(&binding).map_err(db)?
    {
        adopt_update(session, update);
    }
    Ok(())
}
fn pending_peer(services: &Services, peer: &Peer) -> io::Result<()> {
    if let Some((snap, row, roster)) = snapshot_for(services, &peer.binding)? {
        let body = app::pending(&snap, &row, &roster).map_err(db)?;
        to_peer(services, peer, &[packet(0, 308, body)], None)?;
    }
    Ok(())
}
fn applications_peer(services: &Services, peer: &Peer) -> io::Result<()> {
    if let Some((snap, row, roster)) = snapshot_for(services, &peer.binding)?
        && let Some(body) = app::list(&snap, &row, &roster).map_err(db)?
    {
        to_peer(services, peer, &[packet(1, 352, body)], None)?;
    }
    Ok(())
}
fn login_prepare(
    services: &Services,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
    runtime: &GuildRuntime,
) -> io::Result<(Vec<EntryPacket>, GuildPeerUpdate)> {
    let initial =
        NativeGuildEntry::prepare(&snapshot.globals, row, roster, now, runtime).map_err(db)?;
    let (result, saved) = if let Some(book) = initial.book.as_ref() {
        let mut globals = snapshot.globals.clone();
        globals["Guilds"] = book.clone();
        match services
            .store
            .save_native_world_stage(snapshot, &initial.row, &globals, true)
        {
            Ok(saved) => (initial, Some(saved)),
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => (
                NativeGuildEntry::rejected_save(&snapshot.globals, row, roster, now, runtime)
                    .map_err(db)?,
                None,
            ),
            Err(error) => return Err(db(error)),
        }
    } else {
        (initial, None)
    };
    let (row, snapshot) = saved.map_or_else(
        || (result.row.clone(), snapshot.clone()),
        |saved| (saved.character, saved.snapshot),
    );
    let update = GuildPeerUpdate {
        row,
        snapshot,
        guild: result.scene_guild,
        circle: result.scene_circle,
        circles: result.circles,
    };
    Ok((
        result
            .packets
            .into_iter()
            .filter(|p| p.opcode != 308)
            .collect(),
        update,
    ))
}
fn login_peer(services: &Services, peer: &Peer, all: &[Peer], now: i64) -> io::Result<()> {
    let Some((snapshot, row, roster)) = snapshot_for(services, &peer.binding)? else {
        return Ok(());
    };
    // Source publishes pending state before its independent GuildDo(Login) save.
    let body = app::pending(&snapshot, &row, &roster).map_err(db)?;
    to_peer(services, peer, &[packet(0, 308, body)], None)?;
    if peer.endpoint.writer.retired() {
        return Ok(());
    }
    let runtime = online_runtime(all, Value::Null);
    let (packets, update) = login_prepare(services, &snapshot, &row, &roster, now, &runtime)?;
    to_peer(services, peer, &packets, Some(update))
}
fn login_self(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    all: &[Peer],
    now: i64,
) -> io::Result<()> {
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return Ok(());
    };
    let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
        return Ok(());
    };
    send(
        writer,
        0,
        308,
        &app::pending(&snapshot, &row, &roster).map_err(db)?,
    )?;
    let runtime = online_runtime(all, session.guild_circles.clone());
    let (packets, update) = login_prepare(services, &snapshot, &row, &roster, now, &runtime)?;
    adopt_update(session, update);
    publish(writer, &packets)
}
fn refresh_views(services: &Services, all: &[Peer], id: i64, now: i64) -> io::Result<()> {
    for peer in all {
        let Some((snapshot, row, roster)) = snapshot_for(services, &peer.binding)? else {
            continue;
        };
        let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
            continue;
        };
        if guild::n(&view.group, "Id").map_err(db)? != id {
            continue;
        }
        let runtime = online_runtime(all, view.group["Extension"]["Circles"].clone());
        let packets =
            crate::guild_packets::application_show(&row, &view, now, &runtime).map_err(db)?;
        to_peer(services, peer, &packets, None)?;
    }
    Ok(())
}
pub(super) fn dispatch(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        return send(writer, 1, opcode, &[0, 23, 0]);
    }
    let row = session
        .selected
        .as_ref()
        .expect("current guild owner")
        .clone();
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
        .map_err(db)?;
    let now = (now / 1000) as i64;
    let fail = |writer: &mut SharedWriter| send(writer, 1, opcode, &[0, 23, 0]);
    match opcode {
        347 | 737 => {
            let Some(name) = app::parse_name(body).map_err(db)? else {
                return fail(writer);
            };
            let Some(directory) = app::find(&snapshot, &name, &roster, now).map_err(db)? else {
                return fail(writer);
            };
            send(
                writer,
                1,
                opcode,
                &app::directory_packet(&directory, opcode).map_err(db)?,
            )
        }
        348 => {
            let Some(request) = app::parse_application(body).map_err(db)? else {
                return fail(writer);
            };
            let result = app::submit(&services.store, &snapshot, &row, &roster, &request, now)
                .map_err(db)?;
            let result = match result {
                Ok(result) => result,
                Err(message) => {
                    fail(writer)?;
                    return publish(writer, &feedback(message, true).map_err(db)?);
                }
            };
            let id = result.directory.id().map_err(db)?;
            if let Some(saved) = result.saved {
                adopt(session, saved);
            }
            send(
                writer,
                1,
                opcode,
                &app::directory_packet(&result.directory, opcode).map_err(db)?,
            )?;
            let all = peers(services)?;
            if result.joined {
                login_self(writer, session, services, &all, now)?;
                refresh_views(services, &all, id, now)?;
            } else {
                let snap = services
                    .store
                    .account_snapshot(&row.account_id)
                    .map_err(db)?;
                send(
                    writer,
                    0,
                    308,
                    &app::pending(&snap, &row, &roster).map_err(db)?,
                )?;
            }
            if let Some(leader) = all.iter().find(|p| {
                p.binding.character == result.directory.leader.id
                    && p.binding.account == result.directory.leader.account_id
            }) {
                applications_peer(services, leader)?;
            }
            Ok(())
        }
        349 => {
            if body.len() < 4 || !app::padding(body, 4) {
                return fail(writer);
            }
            let guild = i32::from_le_bytes(body[..4].try_into().expect("checked guild id"));
            let Some(saved) =
                app::cancel(&services.store, &snapshot, &row, &roster, guild, now).map_err(db)?
            else {
                return fail(writer);
            };
            let pending = app::pending(&saved.snapshot, &saved.character, &roster).map_err(db)?;
            adopt(session, saved);
            send(writer, 1, opcode, &[1])?;
            send(writer, 0, 308, &pending)
        }
        352 => {
            if !body.is_empty() {
                return fail(writer);
            }
            let Some(packet) = app::list(&snapshot, &row, &roster).map_err(db)? else {
                return fail(writer);
            };
            send(writer, 1, opcode, &packet)
        }
        365 => {
            if !body.is_empty() {
                return fail(writer);
            }
            send(
                writer,
                0,
                308,
                &app::pending(&snapshot, &row, &roster).map_err(db)?,
            )
        }
        350 | 351 => {
            let Some((request, width)) = app::parse_decision(opcode, body) else {
                return fail(writer);
            };
            let result =
                app::decide(&services.store, &snapshot, &row, &roster, request, now).map_err(db)?;
            let result = match result {
                Ok(result) => result,
                Err(message) => {
                    let mut reply = vec![0, 23, 0];
                    if request.approve {
                        reply.extend(&body[..width]);
                    }
                    send(writer, 1, opcode, &reply)?;
                    return publish(writer, &feedback(message, true).map_err(db)?);
                }
            };
            let id = result.directory.id().map_err(db)?;
            if let Some(saved) = result.saved {
                adopt(session, saved);
            }
            let mut ack = vec![1];
            ack.extend(&body[..width]);
            send(writer, 1, opcode, &ack)?;
            let all = peers(services)?;
            if let Some(approver) = all
                .iter()
                .find(|p| p.binding.character == row.id && p.binding.account == row.account_id)
            {
                applications_peer(services, approver)?;
            }
            if let Some(target) = all.iter().find(|p| {
                p.binding.character == result.target.id
                    && p.binding.account == result.target.account_id
            }) {
                if result.joined {
                    login_peer(services, target, &all, now)?;
                } else {
                    pending_peer(services, target)?;
                }
            }
            refresh_views(services, &all, id, now)
        }
        _ => fail(writer),
    }
}
