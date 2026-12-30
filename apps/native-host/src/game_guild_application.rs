//! Native local guild application and decision dispatch, with current-bound
//! recipient publications. No client-declared authority or external service.
use super::{Services, Session, current_town_owner, db, send, story3147_current_town_owner};
use crate::{
    guild::{self, GuildRuntime, NativeGuildEntry, application as app, create::feedback},
    online_delivery::{GuildPeerUpdate, OwnerBinding, PeerEndpoint, SharedWriter},
    store::{CharacterRecord, NativeAccountSnapshot, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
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
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        return send(writer, 1, opcode, &[0, 23, 0]);
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        return send(writer, 1, opcode, &[0, 23, 0]);
    };
    if !services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town membership lock"))?
        .current_town_binding(&binding)
    {
        return send(writer, 1, opcode, &[0, 23, 0]);
    }
    let Some(row) = session
        .selected
        .as_ref()
        .filter(|r| r.id == binding.character && r.account_id == binding.account)
        .cloned()
    else {
        return send(writer, 1, opcode, &[0, 23, 0]);
    };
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

#[derive(Default)]
pub(super) struct Invitations {
    pending: BTreeMap<u16, Invitation>,
}
struct Invitation {
    from: Peer,
    to: Peer,
    guild: i64,
    deadline: i64,
}
impl Invitation {
    fn involves(&self, endpoint: &Arc<PeerEndpoint>) -> bool {
        Arc::ptr_eq(&self.from.endpoint, endpoint) || Arc::ptr_eq(&self.to.endpoint, endpoint)
    }
}
fn current_peer(peer: &Peer) -> bool {
    peer.endpoint.binding().ok().flatten().as_ref() == Some(&peer.binding)
}
fn town_peer(services: &Services, peer: &Peer) -> io::Result<bool> {
    Ok(current_peer(peer)
        && services
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town membership lock"))?
            .current_town_binding(&peer.binding))
}
pub(super) fn clear_invites(services: &Services, session: &Session) -> io::Result<()> {
    services
        .guild_invitations
        .lock()
        .map_err(|_| io::Error::other("guild invitation lock"))?
        .pending
        .retain(|_, invite| !invite.involves(&session.endpoint));
    Ok(())
}
fn same_session(peer: &Peer, session: &Session) -> bool {
    Arc::ptr_eq(&peer.endpoint, &session.endpoint)
}
pub(super) fn invite(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let reject = |writer: &mut SharedWriter, error: u8| send(writer, 1, 151, &[0, error, 0]);
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        return reject(writer, 3);
    }
    let Some(name) = app::parse_invite(body).map_err(db)? else {
        return reject(writer, 3);
    };
    let origin = session.selected.as_ref().expect("current guild inviter");
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&origin.account_id)
        .map_err(db)?;
    let mut all = peers(services)?;
    let targets = all
        .iter()
        .filter(|p| {
            roster.iter().any(|row| {
                row.id == p.binding.character
                    && row.account_id == p.binding.account
                    && row.name == name
            })
        })
        .take(2)
        .collect::<Vec<_>>();
    if targets.len() != 1 {
        return reject(writer, 3);
    }
    let target = targets[0];
    if same_session(target, session)
        || target.binding.account == origin.account_id
        || !town_peer(services, target)?
    {
        return reject(writer, 3);
    }
    let now = (now / 1000) as i64;
    let Some(view) = app::invite_view(&snapshot, origin, &roster, now).map_err(db)? else {
        return reject(writer, 36);
    };
    let Some((target_snapshot, target_row, target_roster)) =
        snapshot_for(services, &target.binding)?
    else {
        return reject(writer, 3);
    };
    if app::view_for(&target_snapshot, &target_row, &target_roster, now)
        .map_err(db)?
        .is_some()
    {
        return reject(writer, 39);
    }
    if view.members.len() >= 300 {
        return reject(writer, 38);
    }
    let payload = app::invite_packet(&view, &origin.name).map_err(db)?;
    let tick = services.clock.monotonic_millis()?;
    let target = Peer {
        binding: target.binding.clone(),
        endpoint: Arc::clone(&target.endpoint),
    };
    let Some(index) = all.iter().position(|p| {
        same_session(p, session)
            && p.binding.character == origin.id
            && p.binding.account == origin.account_id
    }) else {
        return reject(writer, 3);
    };
    let source = all.swap_remove(index);
    if !town_peer(services, &source)? {
        return reject(writer, 3);
    }
    {
        let mut invites = services
            .guild_invitations
            .lock()
            .map_err(|_| io::Error::other("guild invitation lock"))?;
        invites
            .pending
            .retain(|_, i| i.deadline > tick && current_peer(&i.from) && current_peer(&i.to));
        if invites
            .pending
            .values()
            .any(|i| i.involves(&source.endpoint) || i.involves(&target.endpoint))
        {
            return reject(writer, 103);
        }
        invites.pending.insert(
            target.binding.character,
            Invitation {
                from: source,
                to: Peer {
                    binding: target.binding.clone(),
                    endpoint: Arc::clone(&target.endpoint),
                },
                guild: guild::n(&view.group, "Id").map_err(db)?,
                deadline: tick.saturating_add(15_000),
            },
        );
    }
    send(writer, 1, 151, &[1])?;
    to_peer(services, &target, &[packet(0, 147, payload)], None)
}
pub(super) fn answer(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let reject = |writer: &mut SharedWriter| send(writer, 1, 152, &[0, 103, 0]);
    if body.len() != 1 || body[0] > 1 {
        return reject(writer);
    }
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return reject(writer);
    };
    let Some(recipient) = session
        .selected
        .as_ref()
        .filter(|r| {
            r.id == binding.character
                && r.account_id == binding.account
                && session.account.as_deref() == Some(r.account_id.as_str())
        })
        .cloned()
    else {
        return reject(writer);
    };
    let all = peers(services)?;
    if !all
        .iter()
        .any(|p| same_session(p, session) && p.binding == binding)
    {
        return reject(writer);
    }
    let invite = services
        .guild_invitations
        .lock()
        .map_err(|_| io::Error::other("guild invitation lock"))?
        .pending
        .remove(&recipient.id);
    let now = (now / 1000) as i64;
    let tick = services.clock.monotonic_millis()?;
    let mut joined = None;
    if let Some(invite) = invite.as_ref() {
        if body[0] == 1
            && invite.to.binding == binding
            && same_session(&invite.to, session)
            && invite.deadline > tick
            && town_peer(services, &invite.from)?
            && town_peer(services, &invite.to)?
            && let Some((snapshot, inviter, roster)) = snapshot_for(services, &invite.from.binding)?
        {
            joined = app::join_invitation(
                &services.store,
                &snapshot,
                &inviter,
                &recipient,
                &roster,
                invite.guild,
                now,
            )
            .map_err(db)?;
        }
    }
    if body[0] == 1 {
        if joined.is_some() {
            send(writer, 1, 152, &[1])?;
        } else {
            reject(writer)?;
        }
    }
    if let Some(invite) = invite.as_ref().filter(|i| current_peer(&i.from)) {
        to_peer(
            services,
            &invite.from,
            &[packet(
                0,
                148,
                app::invite_result(joined.is_some(), &recipient.name).map_err(db)?,
            )],
            None,
        )?;
    }
    if let Some(result) = joined {
        let id = result.directory.id().map_err(db)?;
        login_self(writer, session, services, &all, now)?;
        refresh_views(services, &all, id, now)?;
        if let Some(leader) = all.iter().find(|p| {
            p.binding.character == result.directory.leader.id
                && p.binding.account == result.directory.leader.account_id
        }) {
            applications_peer(services, leader)?;
        }
    }
    Ok(())
}

fn membership_run(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    action: app::MembershipAction,
    now: i64,
) -> io::Result<()> {
    let row = session
        .selected
        .as_ref()
        .expect("current guild member")
        .clone();
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
        .map_err(db)?;
    let result = match app::membership(&services.store, &snapshot, &row, &roster, action, now)
        .map_err(db)?
    {
        Ok(result) => result,
        Err(message) => {
            if opcode != 17 {
                send(writer, 1, opcode, &[0, 106, 0])?;
            }
            return publish(writer, &feedback(&message, true).map_err(db)?);
        }
    };
    let reply = app::exit_packet(&result.name, &result.target.name).map_err(db)?;
    adopt(session, result.saved);
    if opcode != 17 {
        send(writer, 1, opcode, &reply)?;
    }
    let all = peers(services)?;
    if result.self_exit {
        session.guild_creation.clear();
        session.scene_guild = 0;
        session.scene_circle = 0;
        send(writer, 0, 127, &[0])?;
        send(writer, 0, 151, &[])?;
    } else {
        let Some(binding) = session.endpoint.binding().map_err(db)? else {
            return Ok(());
        };
        if let Some((snapshot, row, roster)) = snapshot_for(services, &binding)?
            && let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)?
        {
            let runtime = online_runtime(&all, session.guild_circles.clone());
            publish(
                writer,
                &crate::guild_packets::application_show(&row, &view, now, &runtime).map_err(db)?,
            )?;
            session.guild_circles = view.group["Extension"]["Circles"].clone();
        }
        if let Some(target) = all.iter().find(|p| {
            p.binding.character == result.target.id && p.binding.account == result.target.account_id
        }) && let Some((snapshot, target_row, _)) = snapshot_for(services, &target.binding)?
        {
            let update = GuildPeerUpdate {
                row: target_row,
                snapshot,
                guild: 0,
                circle: 0,
                circles: Value::Null,
            };
            to_peer(
                services,
                target,
                &[packet(0, 127, vec![0]), packet(0, 151, Vec::new())],
                Some(update),
            )?;
        }
    }
    refresh_views(services, &all, result.guild, now)?;
    publish(writer, &feedback(&result.message, true).map_err(db)?)
}
fn membership_town_binding(
    session: &Session,
    services: &Services,
) -> io::Result<Option<OwnerBinding>> {
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        return Ok(None);
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        return Ok(None);
    };
    if !session
        .selected
        .as_ref()
        .is_some_and(|row| row.id == binding.character && row.account_id == binding.account)
        || !services
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town membership lock"))?
            .current_town_binding(&binding)
    {
        return Ok(None);
    }
    Ok(Some(binding))
}

pub(super) fn membership_native(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if membership_town_binding(session, services)?.is_none() {
        session.guild_creation.clear();
        return send(writer, 1, 153, &[0, 106, 0]);
    }
    let own = &session
        .selected
        .as_ref()
        .expect("current guild member")
        .name;
    let Some(action) = app::parse_membership(body, own).map_err(db)? else {
        return send(writer, 1, 153, &[0, 106, 0]);
    };
    membership_run(writer, session, services, 153, action, (now / 1000) as i64)
}
pub(super) fn membership_chat(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    command: app::MembershipChat,
    now: u64,
) -> io::Result<()> {
    let Some(binding) = membership_town_binding(session, services)? else {
        return Ok(());
    };
    let tick = services.clock.monotonic_millis()?;
    let now = (now / 1000) as i64;
    let detail = |writer: &mut SharedWriter, message: &str| {
        publish(writer, &feedback(message, false).map_err(db)?)
    };
    match command {
        app::MembershipChat::PrepareLeave => {
            session.guild_creation.clear();
            let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
                return detail(writer, "请核对所在公会的名称。");
            };
            let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
                return detail(writer, "请核对所在公会的名称。");
            };
            if guild::n(&view.group, "Leader").map_err(db)? == i64::from(row.id) {
                return detail(writer, "会长需先转让或解散公会。普通会员请使用“退出公会”。");
            }
            let name = guild::s(&view.group, "Name").map_err(db)?.to_owned();
            session.guild_creation.prepare(
                binding,
                name.clone(),
                guild::create::Action::LeaveChat,
                tick,
            );
            detail(
                writer,
                &format!("次日 6 点前无法重新加入。60 秒内输入“确认退会 {name}”继续。"),
            )
        }
        app::MembershipChat::ConfirmLeave(name) => {
            let intent =
                session
                    .guild_creation
                    .take(&binding, guild::create::Action::LeaveChat, tick);
            if intent.as_deref() != Some(name.as_str()) {
                return detail(writer, "确认已失效，请重新核对公会名。");
            }
            let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
                return detail(writer, "确认已失效，请重新核对公会名。");
            };
            if !app::view_for(&snapshot, &row, &roster, now)
                .map_err(db)?
                .is_some_and(|view| guild::s(&view.group, "Name") == Ok(name.as_str()))
            {
                return detail(writer, "确认已失效，请重新核对公会名。");
            }
            membership_run(
                writer,
                session,
                services,
                17,
                app::MembershipAction::Leave,
                now,
            )
        }
        app::MembershipChat::Expel(name) => membership_run(
            writer,
            session,
            services,
            17,
            app::MembershipAction::Expel(name),
            now,
        ),
    }
}

fn management_run(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    action: app::ManagementAction,
    now: i64,
) -> io::Result<()> {
    let row = session
        .selected
        .as_ref()
        .expect("current guild member")
        .clone();
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
        .map_err(db)?;
    let result = match app::management(&services.store, &snapshot, &row, &roster, action, now)
        .map_err(db)?
    {
        Ok(result) => result,
        Err(message) => {
            if opcode != 17 {
                send(writer, 1, opcode, &[0, 106, 0])?;
            }
            return publish(writer, &feedback(&message, true).map_err(db)?);
        }
    };
    adopt(session, result.saved);
    if opcode != 17 {
        send(writer, 1, opcode, &[1])?;
    }
    let all = peers(services)?;
    if matches!(&result.action, app::ManagementAction::Disband) {
        session.guild_creation.clear();
        session.scene_guild = 0;
        session.scene_circle = 0;
        session.guild_circles = Value::Null;
        send(writer, 0, 127, &[0])?;
        send(writer, 0, 151, &[])?;
        for peer in &all {
            pending_peer(services, peer)?;
        }
    } else {
        let Some(binding) = session.endpoint.binding().map_err(db)? else {
            return Ok(());
        };
        if let Some((snapshot, row, roster)) = snapshot_for(services, &binding)?
            && let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)?
        {
            let runtime = online_runtime(&all, session.guild_circles.clone());
            publish(
                writer,
                &crate::guild_packets::management_show(
                    &row,
                    &view,
                    now,
                    &runtime,
                    matches!(&result.action, app::ManagementAction::Delegate(_)),
                )
                .map_err(db)?,
            )?;
            session.guild_circles = view.group["Extension"]["Circles"].clone();
        }
        if let Some((code, body)) = app::management_notice(&result.action, &row.name).map_err(db)? {
            for peer in &all {
                if let Some((snap, member, roster)) = snapshot_for(services, &peer.binding)?
                    && let Some(view) = app::view_for(&snap, &member, &roster, now).map_err(db)?
                    && guild::n(&view.group, "Id").map_err(db)? == result.guild
                {
                    to_peer(services, peer, &[packet(0, code, body.clone())], None)?;
                }
            }
        }
        if let Some(target) = result.target
            && let Some(peer) = all.iter().find(|p| {
                p.binding.character == target.id && p.binding.account == target.account_id
            })
        {
            to_peer(services, peer, &[packet(0, 127, vec![1])], None)?;
        }
        if matches!(
            &result.action,
            app::ManagementAction::Announce(_) | app::ManagementAction::Delegate(_)
        ) {
            refresh_views(services, &all, result.guild, now)?;
        }
    }
    publish(writer, &feedback(&result.message, true).map_err(db)?)
}
pub(super) fn management_native(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        session.guild_creation.clear();
        return send(writer, 1, opcode, &[0, 106, 0]);
    }
    let Some(action) = app::parse_management(opcode, body).map_err(db)? else {
        return send(writer, 1, opcode, &[0, 106, 0]);
    };
    management_run(
        writer,
        session,
        services,
        opcode,
        action,
        (now / 1000) as i64,
    )
}
pub(super) fn management_chat(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    command: app::ManagementChat,
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)? {
        return Ok(());
    }
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return Ok(());
    };
    let tick = services.clock.monotonic_millis()?;
    let now = (now / 1000) as i64;
    let detail = |writer: &mut SharedWriter, message: &str| {
        publish(writer, &feedback(message, false).map_err(db)?)
    };
    match command {
        app::ManagementChat::Direct(action) => {
            management_run(writer, session, services, 17, action, now)
        }
        app::ManagementChat::PrepareDisband(name) => {
            session.guild_creation.clear();
            let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
                return detail(writer, "请核对所在公会的名称。");
            };
            let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
                return detail(writer, "请核对所在公会的名称。");
            };
            if guild::s(&view.group, "Name").map_err(db)? != name {
                return detail(writer, "请核对所在公会的名称。");
            }
            if guild::n(&view.group, "Leader").map_err(db)? != i64::from(row.id) {
                return detail(writer, "会长需先转让或解散公会。普通会员请使用“退出公会”。");
            }
            session.guild_creation.prepare(
                binding,
                name.clone(),
                guild::create::Action::DisbandChat,
                tick,
            );
            detail(
                writer,
                &format!("次日 6 点前无法重新加入。60 秒内输入“确认解散 {name}”继续。"),
            )
        }
        app::ManagementChat::ConfirmDisband(name) => {
            let intent =
                session
                    .guild_creation
                    .take(&binding, guild::create::Action::DisbandChat, tick);
            if intent.as_deref() != Some(name.as_str()) {
                return detail(writer, "确认已失效，请重新核对公会名。");
            }
            let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
                return detail(writer, "确认已失效，请重新核对公会名。");
            };
            if !app::view_for(&snapshot, &row, &roster, now)
                .map_err(db)?
                .is_some_and(|view| guild::s(&view.group, "Name") == Ok(name.as_str()))
            {
                return detail(writer, "确认已失效，请重新核对公会名。");
            }
            management_run(
                writer,
                session,
                services,
                17,
                app::ManagementAction::Disband,
                now,
            )
        }
    }
}

pub(super) fn account_join_chat(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    name: &str,
    now: u64,
) -> io::Result<()> {
    let Some(binding) = membership_town_binding(session, services)? else {
        return Ok(());
    };
    let Some((snapshot, _, roster)) = snapshot_for(services, &binding)? else {
        return Ok(());
    };
    let Some(row) = session.selected.clone() else {
        return Ok(());
    };
    let now = (now / 1000) as i64;
    let result = match app::account_join(&services.store, &snapshot, &row, &roster, name, now)
        .map_err(db)?
    {
        Ok(result) => result,
        Err(message) => return publish(writer, &feedback(message, true).map_err(db)?),
    };
    let id = result.guild;
    let message = format!("已加入 {}。", result.name);
    adopt(session, result.saved);
    let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
        return Ok(());
    };
    let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
        return Ok(());
    };
    if guild::n(&view.group, "Id").map_err(db)? != id {
        return Ok(());
    }
    let identity = app::scene_identity(&view).map_err(db)?;
    session.scene_guild = identity.0;
    session.scene_circle = identity.1;
    let all = peers(services)?;
    let runtime = online_runtime(&all, session.guild_circles.clone());
    publish(
        writer,
        &crate::guild_packets::account_join_show(&row, &view, now, &runtime).map_err(db)?,
    )?;
    session.guild_circles = view.group["Extension"]["Circles"].clone();
    // Source refreshes only currently present Town members of this guild.
    // The runtime projection still sees all legitimate online bindings.
    for peer in &all {
        if !town_peer(services, peer)? {
            continue;
        }
        let Some((snapshot, row, roster)) = snapshot_for(services, &peer.binding)? else {
            continue;
        };
        let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
            continue;
        };
        if guild::n(&view.group, "Id").map_err(db)? != id {
            continue;
        }
        let runtime = online_runtime(&all, view.group["Extension"]["Circles"].clone());
        let packets =
            crate::guild_packets::application_show(&row, &view, now, &runtime).map_err(db)?;
        to_peer(services, peer, &packets, None)?;
    }
    publish(writer, &feedback(&message, true).map_err(db)?)
}

/// Exact ordinary own-founder donation; no generic funds or membership
/// changes. Source C17 emits no command ACK, only wallet, view and feedback.
pub(super) fn first_contract_donation(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    amount: i32,
    now: u64,
) -> io::Result<()> {
    let Some(binding) = membership_town_binding(session, services)? else {
        return Ok(());
    };
    let Some(row) = session
        .selected
        .as_ref()
        .filter(|r| r.id == binding.character && r.account_id == binding.account)
        .cloned()
    else {
        return Ok(());
    };
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&binding.account)
        .map_err(db)?;
    let now = (now / 1000) as i64;
    if app::view_for(&snapshot, &row, &roster, now)
        .map_err(db)?
        .is_none()
    {
        return publish(writer, &feedback("请先加入公会。", true).map_err(db)?);
    }
    let scope = guild::facility::Scope {
        expected: &snapshot,
        row: &row,
        account: &binding.account,
        current_owner: true,
        phase: &session.room_runtime.phase,
        now,
    };
    let result = match guild::facility::donate_first_contract(&services.store, &scope, amount)
        .map_err(db)?
    {
        Ok(result) => result,
        Err(message) => return publish(writer, &feedback(message, true).map_err(db)?),
    };
    let Some(saved) = result.saved else {
        return Ok(());
    };
    adopt(session, saved);
    let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
        return Ok(());
    };
    let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
        return Ok(());
    };
    let runtime = online_runtime(&peers(services)?, session.guild_circles.clone());
    // Same source wallet14 and GuildShow bodies as creation, excluding the
    // creation-only notification71 and rank127. The latter is unchanged.
    let packets = crate::guild_packets::created(&row, &view, now, &runtime)
        .map_err(db)?
        .into_iter()
        .filter(|p| !matches!(p.opcode, 71 | 127))
        .collect::<Vec<_>>();
    publish(writer, &packets)?;
    session.guild_circles = view.group["Extension"]["Circles"].clone();
    publish(writer, &feedback(&result.message, true).map_err(db)?)
}

/// Source C1762 action2 restricted to the already proven own sole founder,
/// fixed trainer Level1 contract, first day, paid from the exact donation.
/// The request header is never an account/guild authority.
pub(super) fn first_contract(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let fail = |writer: &mut SharedWriter| send(writer, 1, 1762, &[0, 34, 0]);
    let Some(binding) = membership_town_binding(session, services)? else {
        return fail(writer);
    };
    if body.len() < 25 || body[25..].iter().any(|&b| b != 0) {
        return fail(writer);
    }
    let action = u32::from_le_bytes(body[13..17].try_into().unwrap());
    let npc = u32::from_le_bytes(body[17..21].try_into().unwrap());
    let arg = u32::from_le_bytes(body[21..25].try_into().unwrap());
    if !matches!(
        (action, npc, arg),
        (2, 400001064, 0) | (4 | 5, 400001060, 1004)
    ) {
        return fail(writer);
    }
    let Some(row) = session
        .selected
        .as_ref()
        .filter(|r| r.id == binding.character && r.account_id == binding.account)
        .cloned()
    else {
        return fail(writer);
    };
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&binding.account)
        .map_err(db)?;
    let now = (now / 1000) as i64;
    let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
        return fail(writer);
    };
    let receipt = session.guild_grade_receipts.key(row.id, 1762);
    let input = GradeReceipts::input(body);
    let scope = guild::facility::Scope {
        expected: &snapshot,
        row: &row,
        account: &binding.account,
        current_owner: true,
        phase: &session.room_runtime.phase,
        now,
    };
    let planned = if action == 2 {
        guild::facility::open_first_contract(&services.store, &scope, &receipt, &input)
    } else {
        guild::facility::first_crystal_work(&services.store, &scope, &receipt, &input, action)
    };
    let result = match planned.map_err(db)? {
        Ok(result) => result,
        Err(message) => {
            // Original GuildExtensionPackets.Action(action,14), followed by
            // feedback; malformed requests instead use Fail(34) above.
            send(writer, 1, 1762, &circle_action(action, 14))?;
            return publish(writer, &feedback(message, true).map_err(db)?);
        }
    };
    if let Some(saved) = result.saved {
        adopt(session, saved);
    }
    send(writer, 1, 1762, &circle_action(action, 0))?;
    // The source RefreshGuildExtensionAsync rebuilds only the current
    // guild's real online view; no other role or rank is changed.
    let committed = app::GradeOutcome {
        saved: None,
        guild: guild::n(&view.group, "Id").map_err(db)?,
        previous_circles: view.group["Extension"]["Circles"].clone(),
    };
    refresh_grade_views(writer, session, services, &committed, now)
}

pub(super) fn hall_readonly(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let fail = |writer: &mut SharedWriter| send(writer, 1, 1761, &[0, 34, 0]);
    if body.iter().any(|&byte| byte != 0) {
        return fail(writer);
    }
    let Some(binding) = membership_town_binding(session, services)? else {
        return fail(writer);
    };
    let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
        return fail(writer);
    };
    let now = (now / 1000) as i64;
    let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
        return fail(writer);
    };
    // The source requires craft delivery when eligible work is already due.
    // Until that separate transaction exists, do not acknowledge or mutate it.
    if !app::hall_readonly_allowed(&view, now).unwrap_or(false) {
        return fail(writer);
    }
    let all = peers(services)?;
    let runtime = online_runtime(&all, session.guild_circles.clone());
    let packets =
        crate::guild_packets::hall_readonly_show(&row, &view, now, &runtime).map_err(db)?;
    send(writer, 1, 1761, &[1])?;
    publish(writer, &packets)?;
    session.guild_circles = view.group["Extension"]["Circles"].clone();
    Ok(())
}

pub(super) fn readonly_chat(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    command: app::ReadOnlyChat,
    now: u64,
) -> io::Result<()> {
    let Some(binding) = membership_town_binding(session, services)? else {
        return Ok(());
    };
    let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
        return Ok(());
    };
    let now = (now / 1000) as i64;
    let Some(panel) = app::member_panel(&snapshot, &row, &roster, now).map_err(db)? else {
        return publish(
            writer,
            &feedback(
                "请先加入公会。",
                matches!(command, app::ReadOnlyChat::Status),
            )
            .map_err(db)?,
        );
    };
    match command {
        app::ReadOnlyChat::Members => {
            // Source only returns the member text to the current requester.
            for line in app::member_chat_lines(&panel).map_err(db)? {
                publish(writer, &feedback(&line, false).map_err(db)?)?;
            }
        }
        app::ReadOnlyChat::Status => {
            let message = match app::guild_status_chat(&panel.view, &row, now).map_err(db)? {
                Ok(message) => message,
                Err(message) => return publish(writer, &feedback(message, true).map_err(db)?),
            };
            let all = peers(services)?;
            let runtime = online_runtime(&all, session.guild_circles.clone());
            publish(
                writer,
                &crate::guild_packets::application_show(&row, &panel.view, now, &runtime)
                    .map_err(db)?,
            )?;
            session.guild_circles = panel.view.group["Extension"]["Circles"].clone();
            publish(writer, &feedback(&message, true).map_err(db)?)?;
        }
    }
    Ok(())
}

pub(super) fn member_panel(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let fail = |writer: &mut SharedWriter| send(writer, 1, opcode, &[0, 106, 0]);
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        session.guild_creation.clear();
        return fail(writer);
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        session.guild_creation.clear();
        return fail(writer);
    };
    if !services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town membership lock"))?
        .current_town_binding(&binding)
    {
        session.guild_creation.clear();
        return fail(writer);
    }
    let Some(row) = session
        .selected
        .as_ref()
        .filter(|r| r.id == binding.character && r.account_id == binding.account)
    else {
        session.guild_creation.clear();
        return fail(writer);
    };
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
        .map_err(db)?;
    let now = (now / 1000) as i64;
    let Some(panel) = app::member_panel(&snapshot, row, &roster, now).map_err(db)? else {
        return fail(writer);
    };
    let all = peers(services)?;
    let runtime = online_runtime(&all, session.guild_circles.clone());
    match opcode {
        74 | 339 => {
            if !body.is_empty()
                && (body.len() != 4
                    || i64::from(i32::from_le_bytes(
                        body.try_into().expect("validated length"),
                    )) != guild::n(&panel.view.group, "Id").map_err(db)?)
            {
                return fail(writer);
            }
            if opcode == 339 {
                send(writer, 1, opcode, &[1])?;
            }
            publish(
                writer,
                &crate::guild_packets::application_show(row, &panel.view, now, &runtime)
                    .map_err(db)?,
            )?;
            session.guild_circles = panel.view.group["Extension"]["Circles"].clone();
            Ok(())
        }
        140 => {
            if body.len() < 4 || !app::padding(body, 4) {
                return fail(writer);
            }
            let reference = u32::from_le_bytes(body[..4].try_into().expect("validated length"));
            publish(
                writer,
                &crate::guild_packets::application_show(row, &panel.view, now, &runtime)
                    .map_err(db)?,
            )?;
            session.guild_circles = panel.view.group["Extension"]["Circles"].clone();
            publish(
                writer,
                &crate::guild_packets::member_pages(&panel, reference, &runtime).map_err(db)?,
            )
        }
        67 | 139 | 141 | 1447 | 1448 => {
            if body.len() > 8 {
                return fail(writer);
            }
            send(
                writer,
                1,
                opcode,
                &crate::guild_packets::members_legacy(&panel, opcode, &runtime).map_err(db)?,
            )
        }
        _ => fail(writer),
    }
}

pub(super) struct GradeReceipts {
    prefix: String,
    circle_secret: [u8; 32],
    previous: u16,
    epoch: u64,
}
impl GradeReceipts {
    pub(super) fn new() -> io::Result<Self> {
        use std::fmt::Write as _;
        let mut random = [0u8; 16];
        getrandom::fill(&mut random)
            .map_err(|_| io::Error::other("guild receipt entropy unavailable"))?;
        let mut circle_secret = [0u8; 32];
        getrandom::fill(&mut circle_secret)
            .map_err(|_| io::Error::other("guild receipt entropy unavailable"))?;
        let mut prefix = String::with_capacity(32);
        for byte in random {
            write!(&mut prefix, "{byte:02x}").expect("writing to string cannot fail");
        }
        Ok(Self {
            prefix,
            circle_secret,
            previous: 0,
            epoch: 0,
        })
    }
    pub(super) fn observe(&mut self, sequence: u16) -> io::Result<()> {
        if self.previous > 60000 && sequence < 1000 {
            self.epoch = self
                .epoch
                .checked_add(1)
                .ok_or_else(|| io::Error::other("guild sequence epoch exhausted"))?;
        }
        self.previous = sequence;
        Ok(())
    }
    fn key(&self, actor: u16, opcode: u16) -> String {
        format!(
            "{actor}:{}:{}:{}:{opcode}",
            self.prefix, self.epoch, self.previous
        )
    }
    fn circle_fingerprint(&self, body: &[u8]) -> String {
        use base64::{Engine, engine::general_purpose::STANDARD};
        use sha2::{Digest, Sha256};
        // The fixed-size circle request may contain a private code. Never
        // persist it as raw text/hex or expose its verification fingerprint.
        let mut hash = Sha256::new();
        hash.update(b"native-guild-circle-receipt-v1");
        hash.update(self.circle_secret);
        hash.update(body);
        format!("circle-v1${}", STANDARD.encode(hash.finalize()))
    }
    fn input(body: &[u8]) -> String {
        use std::fmt::Write as _;
        let mut input = String::with_capacity(body.len() * 2);
        for byte in body {
            write!(&mut input, "{byte:02X}").expect("writing to string cannot fail");
        }
        input
    }
}

fn refresh_grade_views(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    result: &app::GradeOutcome,
    now: i64,
) -> io::Result<()> {
    let all = peers(services)?;
    for peer in &all {
        if !town_peer(services, peer)? {
            continue;
        }
        let Some((snapshot, row, roster)) = snapshot_for(services, &peer.binding)? else {
            continue;
        };
        let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
            continue;
        };
        if guild::n(&view.group, "Id").map_err(db)? != result.guild {
            continue;
        }
        let identity = app::scene_identity(&view).map_err(db)?;
        let own = same_session(peer, session);
        let runtime = online_runtime(
            &all,
            if own {
                session.guild_circles.clone()
            } else {
                result.previous_circles.clone()
            },
        );
        let Some(summary) = services
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town membership lock"))?
            .guild_actor_summary(
                &services.store,
                &peer.binding,
                identity,
                now,
                services.clock.monotonic_millis()?,
            )
            .map_err(db)?
        else {
            continue;
        };
        let mut packets = vec![
            packet(0, 127, vec![app::grade_display(&view).map_err(db)?]),
            packet(0, 2, summary),
        ];
        packets.extend(
            crate::guild_packets::application_show(&row, &view, now, &runtime).map_err(db)?,
        );
        if let Some(body) = app::list(&snapshot, &row, &roster).map_err(db)? {
            packets.push(packet(1, 352, body));
        }
        let update = GuildPeerUpdate {
            row,
            snapshot,
            guild: identity.0,
            circle: identity.1,
            circles: view.group["Extension"]["Circles"].clone(),
        };
        if own {
            adopt_update(session, update);
            publish(writer, &packets)?;
        } else {
            to_peer(services, peer, &packets, Some(update))?;
        }
    }
    Ok(())
}
pub(super) fn grade(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let fail = |writer: &mut SharedWriter| send(writer, 1, opcode, &[0, 34, 0]);
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        return fail(writer);
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        return fail(writer);
    };
    if !services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town membership lock"))?
        .current_town_binding(&binding)
    {
        return fail(writer);
    }
    let Some(action) = app::parse_grade(opcode, body).map_err(db)? else {
        return fail(writer);
    };
    let Some(row) = session
        .selected
        .as_ref()
        .filter(|r| r.id == binding.character && r.account_id == binding.account)
        .cloned()
    else {
        return fail(writer);
    };
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
        .map_err(db)?;
    let now = (now / 1000) as i64;
    let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
        return fail(writer);
    };
    if let app::GradeAction::Assign { name, .. } = &action
        && !view.members.iter().any(|member| member.name == *name)
    {
        return fail(writer);
    }
    let receipt = session.guild_grade_receipts.key(row.id, opcode);
    let input = GradeReceipts::input(body);
    let request = app::GradeRequest {
        action,
        receipt: &receipt,
        input: &input,
        now,
    };
    let mut result =
        match app::grade_change(&services.store, &snapshot, &row, &roster, request).map_err(db)? {
            Ok(result) => result,
            Err(message) => {
                fail(writer)?;
                return publish(writer, &feedback(&message, true).map_err(db)?);
            }
        };
    if let Some(saved) = result.saved.take() {
        adopt(session, saved);
    }
    let mut response = vec![1];
    if opcode == 126 {
        response.push(0);
        response.extend(body);
    }
    send(writer, 1, opcode, &response)?;
    refresh_grade_views(writer, session, services, &result, now)
}

// Exact #525 source current ordinary Seria owner, first envelope only.
fn envelope_warm(session: &Session) -> bool {
    let r = &session.room_runtime;
    r.town == 38
        && r.area == 1
        && r.dungeon_id == 0
        && r.map_id == 0
        && !r.channel_entry_area_pending
        && r.active_dungeon_route.is_none()
        && r.pending_story_walk.is_none()
        && r.wisdom.is_none()
        && crate::ordinary_kept_potion::legal_room(r, session.entry_quest_pending)
}
pub(super) fn first_envelope_purchase(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    use crate::guild::envelope_send as envelope;
    if !envelope::paid_request(body) {
        return Ok(false);
    }
    if !envelope_warm(session) || membership_town_binding(session, services)?.is_none() {
        publish(writer, &envelope::reject_paid(20, 0))?;
        return Ok(true);
    }
    let (Some(row), Some(expected)) = (session.selected.as_ref(), session.owner_snapshot.as_ref())
    else {
        publish(writer, &envelope::reject_paid(20, 0))?;
        return Ok(true);
    };
    if !story3147_current_town_owner(session, services)? {
        publish(writer, &envelope::reject_paid(20, 0))?;
        return Ok(true);
    }
    let result = envelope::buy(
        &services.store,
        envelope::Scope {
            row,
            expected,
            now: (now / 1000) as i64,
        },
    )
    .map_err(db)?;
    match result {
        Ok(paid) => {
            session.guild_paid_envelope = Some(paid.authority);
            adopt(session, paid.saved);
            publish(writer, &paid.packets)?;
        }
        Err(packets) => publish(writer, &packets)?,
    }
    Ok(true)
}
pub(super) fn first_envelope_send(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    use crate::guild::envelope_send as envelope;
    let fail = |writer: &mut SharedWriter| send(writer, 1, 1297, &[0, 34, 0, 0, 0, 0, 0]);
    if !envelope_warm(session)
        || envelope::give_body(body).is_none()
        || membership_town_binding(session, services)?.is_none()
        || !story3147_current_town_owner(session, services)?
    {
        return fail(writer);
    }
    let (Some(row), Some(expected)) = (session.selected.as_ref(), session.owner_snapshot.as_ref())
    else {
        return fail(writer);
    };
    let receipt = session.guild_grade_receipts.key(row.id, 1297);
    let input = GradeReceipts::input(body);
    let result = envelope::give(
        &services.store,
        envelope::Scope {
            row,
            expected,
            now: (now / 1000) as i64,
        },
        session.guild_paid_envelope.as_ref(),
        body,
        &receipt,
        &input,
    )
    .map_err(db)?;
    let result = match result {
        Ok(v) => v,
        Err(message) => {
            fail(writer)?;
            return publish(writer, &feedback(message, true).map_err(db)?);
        }
    };
    session.guild_paid_envelope = None;
    adopt(session, result.saved);
    publish(writer, &result.packets)?;
    let updated = app::GradeOutcome {
        saved: None,
        guild: result.guild,
        previous_circles: result.previous_circles,
    };
    refresh_grade_views(writer, session, services, &updated, (now / 1000) as i64)
}

/// F080 exact first ordinary distinct current member recipient. This route
/// does not reuse a client-selected actor, payer wallet or grant amount.
pub(super) fn first_envelope_claim(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    use crate::guild::envelope_send as envelope;
    let fail = |writer: &mut SharedWriter| send(writer, 1, 1298, &[0, 34, 0, 0, 0, 0, 0]);
    if !envelope_warm(session)
        || envelope::claim_body(body).is_none()
        || membership_town_binding(session, services)?.is_none()
        || !story3147_current_town_owner(session, services)?
    {
        return fail(writer);
    }
    let (Some(row), Some(expected)) = (session.selected.as_ref(), session.owner_snapshot.as_ref())
    else {
        return fail(writer);
    };
    if expected.globals["Guilds"]["People"][row.id.to_string()]["Guild"]
        .as_i64()
        .is_none_or(|id| id <= 0)
    {
        return fail(writer);
    }
    let receipt = session.guild_grade_receipts.key(row.id, 1298);
    let input = GradeReceipts::input(body);
    let result = envelope::claim(
        &services.store,
        envelope::Scope {
            row,
            expected,
            now: (now / 1000) as i64,
        },
        body,
        &receipt,
        &input,
    )
    .map_err(db)?;
    let result = match result {
        Ok(v) => v,
        Err(message) => {
            fail(writer)?;
            return publish(writer, &feedback(message, true).map_err(db)?);
        }
    };
    adopt(session, result.saved);
    // Original C1298 ACK followed by its normal guild refresh; Cera is
    // persisted, not an immediate inventory/gold notification.
    publish(writer, &result.packets)?;
    let updated = app::GradeOutcome {
        saved: None,
        guild: result.guild,
        previous_circles: result.previous_circles,
    };
    refresh_grade_views(writer, session, services, &updated, (now / 1000) as i64)
}

pub(super) fn extension_readonly(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let fail = |writer: &mut SharedWriter| {
        send(
            writer,
            1,
            opcode,
            if matches!(opcode, 1294 | 1296) {
                &[0, 34, 0, 0, 0, 0, 0]
            } else {
                &[0, 34, 0]
            },
        )
    };
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        return fail(writer);
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        return fail(writer);
    };
    if !services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town membership lock"))?
        .current_town_binding(&binding)
    {
        return fail(writer);
    }
    let Some(row) = session
        .selected
        .as_ref()
        .filter(|r| r.id == binding.character && r.account_id == binding.account)
    else {
        return fail(writer);
    };
    let (snapshot, roster) = services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
        .map_err(db)?;
    let now = (now / 1000) as i64;
    if opcode == 1294 {
        if body.iter().any(|&byte| byte != 0) {
            return fail(writer);
        }
        let Some(panel) = app::envelope_view(&snapshot, row, &roster, now).map_err(db)? else {
            return fail(writer);
        };
        return send(
            writer,
            1,
            opcode,
            &crate::guild_packets::envelope_list(&panel, now).map_err(db)?,
        );
    }
    if body.len() < 17 || body[17..].iter().any(|&byte| byte != 0) {
        return fail(writer);
    }
    let id = u32::from_le_bytes(body[13..17].try_into().expect("validated length"));
    let Some(view) = app::view_for(&snapshot, row, &roster, now).map_err(db)? else {
        return fail(writer);
    };
    match opcode {
        1775 => send(
            writer,
            1,
            opcode,
            &crate::guild_packets::circle_info(&view, id).map_err(db)?,
        ),
        1296 => send(
            writer,
            1,
            opcode,
            &crate::guild_packets::envelope_history(&view, id).map_err(db)?,
        ),
        _ => fail(writer),
    }
}

pub(super) fn speech(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    request: &crate::private_chat::PublicChat,
    now: u64,
) -> io::Result<()> {
    if request.mode != 6
        || !current_town_owner(session, services)?
        || !matches!(session.room_runtime.phase.as_str(), "Town" | "Dungeon")
    {
        return Ok(());
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        return Ok(());
    };
    let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
        return Ok(());
    };
    if crate::social_state::standing(&snapshot.globals, &row.account_id, i32::from(row.id))
        .map_err(db)?
        >= 300
    {
        return Ok(());
    }
    let now = (now / 1000) as i64;
    let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
        return publish(writer, &feedback("请先加入公会。", false).map_err(db)?);
    };
    let group = crate::entry_static::channel1_body(99, 14, now).map_err(db)?[7];
    let Some(message) =
        crate::private_chat::public_packet(request, row.id, group, &row.name).map_err(db)?
    else {
        return Ok(());
    };
    send(writer, message.class, message.opcode, &message.body)?;
    let all = peers(services)?;
    for peer in &all {
        if peer.binding == binding
            || !view.members.iter().any(|member| {
                member.id == peer.binding.character && member.account_id == peer.binding.account
            })
            || peer.endpoint.chat_binding().map_err(db)?.as_ref() != Some(&peer.binding)
            || !crate::social_state::private_message_allowed(
                &snapshot.globals,
                &row.account_id,
                &peer.binding.account,
            )
            .map_err(db)?
        {
            continue;
        }
        if let Err(error) = peer
            .endpoint
            .publish_public_chat(&peer.binding, &message.body)
        {
            if !peer.endpoint.writer.retired() {
                return Err(error);
            }
            services
                .peer_delivery_failures
                .fetch_add(1, Ordering::AcqRel);
            peer.endpoint.retire();
        }
    }
    // A successful actual guild chat is the event. A repeated day, failed
    // durable save, stale actor or lost sender transport cannot grant points.
    if !current_town_owner(session, services)?
        || session.endpoint.chat_binding().map_err(db)?.as_ref() != Some(&binding)
    {
        return Ok(());
    }
    if let Some(saved) = app::first_chat_contribution(
        &services.store,
        &snapshot,
        &row,
        &roster,
        &request.text,
        now,
    )
    .map_err(db)?
    {
        adopt(session, saved);
        if let Some((snapshot, row, roster)) = snapshot_for(services, &binding)?
            && let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)?
        {
            let runtime = online_runtime(&all, session.guild_circles.clone());
            publish(
                writer,
                &crate::guild_packets::application_show(&row, &view, now, &runtime).map_err(db)?,
            )?;
            session.guild_circles = view.group["Extension"]["Circles"].clone();
        }
        publish(
            writer,
            &feedback("今日首次公会发言，贡献度 +50。", false).map_err(db)?,
        )?;
    }
    Ok(())
}

#[derive(Default)]
pub(super) struct CircleAttempts {
    accounts: BTreeMap<String, Vec<i64>>,
}
impl CircleAttempts {
    fn permit(&mut self, account: &str, tick: i64) -> bool {
        let cutoff = tick.saturating_sub(60_000);
        self.accounts.retain(|_, attempts| {
            attempts.retain(|&previous| previous > cutoff);
            !attempts.is_empty()
        });
        let attempts = self.accounts.entry(account.to_owned()).or_default();
        if attempts.len() >= 5 || attempts.last().is_some_and(|previous| *previous > tick) {
            return false;
        }
        attempts.push(tick);
        true
    }
}
fn circle_action(action: u32, error: u32) -> Vec<u8> {
    let mut body = vec![1];
    body.extend(action.to_le_bytes());
    body.extend(error.to_le_bytes());
    body
}
pub(super) fn circle(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    let fail = |writer: &mut SharedWriter| send(writer, 1, 1774, &[0, 34, 0]);
    if session.room_runtime.phase != "Town" || !current_town_owner(session, services)? {
        return fail(writer);
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        return fail(writer);
    };
    if !session
        .selected
        .as_ref()
        .is_some_and(|r| r.id == binding.character && r.account_id == binding.account)
        || !services
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town membership lock"))?
            .current_town_binding(&binding)
    {
        return fail(writer);
    }
    let Some(command) = app::parse_circle(body).map_err(db)? else {
        return fail(writer);
    };
    let Some((snapshot, row, roster)) = snapshot_for(services, &binding)? else {
        return fail(writer);
    };
    let now = (now / 1000) as i64;
    let Some(view) = app::view_for(&snapshot, &row, &roster, now).map_err(db)? else {
        return fail(writer);
    };
    let action = command.action;
    if action == 11 {
        send(writer, 1, 1774, &circle_action(action, 0))?;
        let runtime = online_runtime(&peers(services)?, session.guild_circles.clone());
        let packets = crate::guild_packets::application_show(&row, &view, now, &runtime)
            .map_err(db)?
            .into_iter()
            .filter(|packet| packet.opcode != 70)
            .collect::<Vec<_>>();
        publish(writer, &packets)?;
        session.guild_circles = view.group["Extension"]["Circles"].clone();
        return Ok(());
    }
    let receipt = session.guild_grade_receipts.key(row.id, 1774);
    let fingerprint = session.guild_grade_receipts.circle_fingerprint(body);
    let request = app::CircleRequest {
        command,
        receipt: &receipt,
        fingerprint: &fingerprint,
        now,
    };
    let tick = services.clock.monotonic_millis()?;
    let mut result =
        match app::circle_change(&services.store, &snapshot, &row, &roster, request, || {
            Ok(services
                .guild_circle_attempts
                .lock()
                .map_err(|_| StoreError::Unavailable)?
                .permit(&binding.account, tick))
        })
        .map_err(db)?
        {
            Ok(result) => result,
            Err(message) => {
                send(writer, 1, 1774, &circle_action(action, 1))?;
                return publish(writer, &feedback(&message, true).map_err(db)?);
            }
        };
    if let Some(saved) = result.saved.take() {
        adopt(session, saved);
    }
    send(writer, 1, 1774, &circle_action(action, 0))?;
    refresh_grade_views(writer, session, services, &result, now)
}
