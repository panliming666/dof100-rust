//! Delivery for the local server's named chat only, sharing the single bound
//! writer and online authority already used by account notifications.
use super::{Services, Session, current_town_owner, db, send};
use crate::{
    online_delivery::SharedWriter,
    private_chat::{self, ADVENTURE_WHISPER},
    social_state,
};
use std::{
    io,
    sync::{Arc, atomic::Ordering},
};

fn unavailable(
    writer: &mut SharedWriter,
    request: &private_chat::NamedChat,
    group: u8,
) -> io::Result<()> {
    if let Some(packet) = private_chat::unavailable(request, group).map_err(db)? {
        send(writer, packet.class, packet.opcode, &packet.body)?;
    }
    Ok(())
}

pub(super) fn run(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)?
        || !matches!(session.room_runtime.phase.as_str(), "Town" | "Dungeon")
    {
        return Ok(());
    }
    let Some(request) = private_chat::request(body).map_err(db)? else {
        return Ok(());
    };
    if !private_chat::rate_allowed(
        &mut session.last_chat_tick,
        services.clock.monotonic_millis()?,
    ) {
        return Ok(());
    }
    let selected = session.selected.as_ref().expect("current owner");
    let (snapshot, all) = services
        .store
        .account_snapshot_with_all_characters(&selected.account_id)
        .map_err(db)?;
    let Some(sender) = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
    else {
        return Ok(());
    };
    let group = crate::entry_static::channel1_body(99, 14, (now / 1000) as i64).map_err(db)?[7];
    if social_state::standing(&snapshot.globals, &sender.account_id, i32::from(sender.id))
        .map_err(db)?
        >= 300
    {
        let mut packets = Vec::new();
        crate::mailbox_commands::activity(&mut packets, "当前角色的发言受到限制。", true)
            .map_err(db)?;
        for packet in packets {
            send(writer, packet.class, packet.opcode, &packet.body)?;
        }
        return Ok(());
    }
    if request.group != 0 && request.group != group {
        return unavailable(writer, &request, group);
    }
    // Candidate identities are resolved from the authoritative local roster
    // and existing online registry, not from sender-supplied account IDs.
    let candidates = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        let endpoints = services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?;
        let mut matches = Vec::new();
        for row in &all {
            if row.id == sender.id {
                continue;
            }
            let matched = if request.mode == ADVENTURE_WHISPER {
                private_chat::adventure_group(&snapshot.globals, &row.account_id).map_err(db)?
                    == request.target
            } else {
                row.name == request.target
            };
            if !matched {
                continue;
            }
            let Some(peer) = online.get(&row.id) else {
                continue;
            };
            if *peer == session.peer {
                continue;
            }
            let Some(endpoint) = endpoints.get(peer) else {
                continue;
            };
            let Some(binding) = endpoint.chat_binding().map_err(db)? else {
                continue;
            };
            if binding.account != row.account_id || binding.character != row.id {
                continue;
            }
            matches.push((row, Arc::clone(endpoint), binding));
            if matches.len() == 2 {
                break;
            }
        }
        matches
    };
    if candidates.len() != 1 {
        return unavailable(writer, &request, group);
    }
    let (target, endpoint, binding) = &candidates[0];
    // Check the recipient's own block list at the actual delivery boundary.
    // A rejected or ambiguous target is indistinguishable from an unavailable
    // recipient; do not expose their block status to the sender.
    if !social_state::private_message_allowed(
        &snapshot.globals,
        &sender.account_id,
        &target.account_id,
    )
    .map_err(db)?
    {
        return unavailable(writer, &request, group);
    }
    let adventure =
        private_chat::adventure_group(&snapshot.globals, &sender.account_id).map_err(db)?;
    let Some(message) =
        private_chat::recipient_packet(&request, group, &sender.name, adventure).map_err(db)?
    else {
        return Ok(());
    };
    let sent = match endpoint.publish_named_chat(binding, &message.body) {
        Ok(sent) => sent,
        Err(error) => {
            if !endpoint.writer.retired() {
                return Err(error);
            }
            services
                .peer_delivery_failures
                .fetch_add(1, Ordering::AcqRel);
            endpoint.retire();
            false
        }
    };
    if !sent || endpoint.chat_binding().map_err(db)?.as_ref() != Some(binding) {
        return unavailable(writer, &request, group);
    }
    if let Some(echo) = private_chat::sender_echo(
        &request,
        sender.id,
        group,
        &sender.name,
        adventure,
        &target.name,
    )
    .map_err(db)?
    {
        send(writer, echo.class, echo.opcode, &echo.body)?;
    }
    Ok(())
}

pub(super) fn public(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if !current_town_owner(session, services)?
        || !matches!(session.room_runtime.phase.as_str(), "Town" | "Dungeon")
    {
        return Ok(());
    }
    let Some(binding) = session.endpoint.chat_binding().map_err(db)? else {
        return Ok(());
    };
    let Some(mut request) = private_chat::public_request(body).map_err(db)? else {
        return Ok(());
    };
    let alias = if session.room_runtime.phase == "Town" {
        request.guild_message.take()
    } else {
        None
    };
    let guild_alias = alias.is_some();
    if let Some(text) = alias {
        if text.is_empty() {
            return Ok(());
        }
        request.mode = 6;
        request.text = text;
        request.reserved_command = false;
    }
    let tick = services.clock.monotonic_millis()?;
    if !guild_alias && !private_chat::rate_allowed(&mut session.last_chat_tick, tick) {
        return Ok(());
    }
    // The ordinary route does not interpret or forward unimplemented local
    // business commands; in a dungeon, the source does not parse guild commands.
    if request.reserved_command && (request.mode == 0 || session.room_runtime.phase == "Town") {
        let mut packets = Vec::new();
        crate::mailbox_commands::activity(&mut packets, "该聊天指令暂未开放。", true)
            .map_err(db)?;
        for packet in packets {
            send(writer, packet.class, packet.opcode, &packet.body)?;
        }
        return Ok(());
    }
    let (snapshot, all) = services
        .store
        .account_snapshot_with_all_characters(&binding.account)
        .map_err(db)?;
    let Some(sender) = snapshot
        .characters
        .iter()
        .find(|row| row.id == binding.character && row.account_id == binding.account)
    else {
        return Ok(());
    };
    let group = crate::entry_static::channel1_body(99, 14, (now / 1000) as i64).map_err(db)?[7];
    if social_state::standing(&snapshot.globals, &sender.account_id, i32::from(sender.id))
        .map_err(db)?
        >= 300
    {
        if guild_alias {
            return Ok(());
        }
        let mut packets = Vec::new();
        crate::mailbox_commands::activity(&mut packets, "当前角色的发言受到限制。", true)
            .map_err(db)?;
        for packet in packets {
            send(writer, packet.class, packet.opcode, &packet.body)?;
        }
        return Ok(());
    }
    if guild_alias && !private_chat::rate_allowed(&mut session.last_chat_tick, tick) {
        return Ok(());
    }
    if request.mode == 6 {
        return super::guild_application_delivery::speech(writer, session, services, &request, now);
    }
    let Some(message) =
        private_chat::public_packet(&request, sender.id, group, &sender.name).map_err(db)?
    else {
        return Ok(());
    };
    send(writer, message.class, message.opcode, &message.body)?;
    // Party speech uses the current server-owned ordinary membership, not
    // the sender's requested scene, zone, party number, or header fields.
    // Other public speech remains limited to the native public town view.
    let neighbors = {
        let town = services
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town membership lock"))?;
        if request.mode == 2 {
            town.party_chat_bindings(&binding)
        } else if session.room_runtime.phase == "Town" {
            town.nearby_chat_bindings(&binding)
        } else {
            Vec::new()
        }
    };
    let candidates = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        let endpoints = services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?;
        let mut recipients = Vec::new();
        for expected in neighbors {
            let Some(row) = all
                .iter()
                .find(|row| row.id == expected.character && row.account_id == expected.account)
            else {
                continue;
            };
            let Some(peer) = online.get(&row.id) else {
                continue;
            };
            let Some(endpoint) = endpoints.get(peer) else {
                continue;
            };
            if endpoint.chat_binding().map_err(db)?.as_ref() == Some(&expected) {
                recipients.push((row, Arc::clone(endpoint), expected));
            }
        }
        recipients
    };
    for (target, endpoint, expected) in candidates {
        if !social_state::private_message_allowed(
            &snapshot.globals,
            &sender.account_id,
            &target.account_id,
        )
        .map_err(db)?
        {
            continue;
        }
        if let Err(error) = endpoint.publish_public_chat(&expected, &message.body) {
            if !endpoint.writer.retired() {
                return Err(error);
            }
            services
                .peer_delivery_failures
                .fetch_add(1, Ordering::AcqRel);
            endpoint.retire();
        }
    }
    Ok(())
}
