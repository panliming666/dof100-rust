//! Current owner route for exactly one ordinary paid server horn. All peer
//! publication remains within this local native server's authoritative
//! currently selected Town endpoints, with the existing recipient block rule.
use super::{Services, Session, command_selected_view, db, send, story3147_current_town_owner};
use crate::{online_delivery::SharedWriter, ordinary_horn, social_state};
use std::{
    io,
    sync::{Arc, atomic::Ordering},
};

fn original_town(session: &Session) -> bool {
    session.room_runtime.phase == "Town"
        && session.room_runtime.town == 38
        && session.room_runtime.area == 1
        && session.room_runtime.backpack_init_sent
        && !session.entry_quest_pending
        && session.room_runtime.active_dungeon_route.is_none()
        && session.room_runtime.pending_story_walk.is_none()
        && session.room_runtime.siroco_chain_quest == 0
        && session.room_runtime.dungeon_id == 0
        && !session.room_runtime.player_dead
}
fn feedback(writer: &mut SharedWriter, reason: &str) -> io::Result<()> {
    for packet in ordinary_horn::feedback(reason).map_err(db)? {
        send(writer, packet.class, packet.opcode, &packet.body)?;
    }
    Ok(())
}
pub(super) fn buy(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
) -> io::Result<()> {
    let logical = command_selected_view(session).map_err(db)?;
    let current = story3147_current_town_owner(session, services)?;
    let outcome = ordinary_horn::buy(
        &services.store,
        logical.as_ref(),
        session
            .selected
            .as_ref()
            .and_then(|r| session.roster_authority.get(&r.id)),
        current,
        original_town(session),
        (now / 1000) as i64,
    )
    .map_err(db)?;
    if let Some(saved) = outcome.saved {
        crate::gold_contract_purchase::adopt_current_cache(
            &saved.snapshot,
            &saved.character,
            &mut session.roster,
            &mut session.roster_authority,
        )
        .map_err(db)?;
        session.selected = Some(saved.character);
        session.owner_snapshot = Some(saved.snapshot);
    }
    for packet in outcome.packets {
        send(writer, packet.class, packet.opcode, &packet.body)?;
    }
    Ok(())
}
pub(super) fn wrong_use(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    if !story3147_current_town_owner(session, services)? || !original_town(session) {
        return Ok(false);
    };
    let Some(selected) = session.selected.as_ref() else {
        return Ok(false);
    };
    let Some(packets) =
        ordinary_horn::wrong_use(selected, body, (now / 1000) as i64).map_err(db)?
    else {
        return Ok(false);
    };
    for packet in packets {
        send(writer, packet.class, packet.opcode, &packet.body)?;
    }
    Ok(true)
}
pub(super) fn speech(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<()> {
    if !story3147_current_town_owner(session, services)? {
        return Ok(());
    }
    if !original_town(session) {
        return feedback(writer, ordinary_horn::WRONG_PHASE);
    }
    if opcode == 416 {
        return feedback(writer, ordinary_horn::LINK_DENIED);
    }
    let request = match ordinary_horn::speech(body).map_err(db)? {
        Ok(r) => r,
        Err(reason) => return feedback(writer, reason),
    };
    let tick = services.clock.monotonic_millis()?;
    let Some(selected) = command_selected_view(session).map_err(db)? else {
        return Ok(());
    };
    if session
        .last_ordinary_horn
        .as_ref()
        .is_some_and(|(id, slot, text, last)| {
            *id == selected.id
                && *slot == request.slot
                && text == &request.text
                && tick
                    .checked_sub(*last)
                    .is_some_and(|delta| (0..500).contains(&delta))
        })
    {
        return feedback(writer, ordinary_horn::DUPLICATE);
    }
    let channel = crate::entry_static::channel1_body(99, 14, (now / 1000) as i64).map_err(db)?;
    let result = ordinary_horn::spend(
        &services.store,
        &selected,
        session.roster_authority.get(&selected.id),
        &request,
        channel[7],
        channel[9],
        (now / 1000) as i64,
    )
    .map_err(db)?;
    let receipt = match result {
        Ok(s) => s,
        Err(reason) => return feedback(writer, reason),
    };
    let saved = receipt.saved;
    session.last_ordinary_horn = Some((saved.character.id, request.slot, request.text, tick));
    session.selected = Some(saved.character.clone());
    session.owner_snapshot = Some(saved.snapshot.clone());
    session.adopt_roster_snapshot(&saved.snapshot);
    // Source sends the actual sender echo before the inventory correction.
    // A send failure is not a rollback or permission for a second debit.
    send(writer, 0, 118, &receipt.echo)?;
    send(writer, 0, 14, &receipt.delta)?;
    if !story3147_current_town_owner(session, services)? {
        return Ok(());
    };
    let (snapshot, all) = services
        .store
        .account_snapshot_with_all_characters(&saved.character.account_id)
        .map_err(db)?;
    let candidates = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        let endpoints = services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?;
        let mut found = Vec::new();
        for row in &all {
            if row.id == saved.character.id
                || row.account_id == saved.character.account_id
                || row.name == saved.character.name
            {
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
            let Some(binding) = endpoint.ordinary_horn_binding().map_err(db)? else {
                continue;
            };
            if binding.account == row.account_id && binding.character == row.id {
                found.push((row, Arc::clone(endpoint), binding));
            }
        }
        found
    };
    for (recipient, endpoint, binding) in candidates {
        if !story3147_current_town_owner(session, services)? {
            break;
        }
        if !social_state::private_message_allowed(
            &snapshot.globals,
            &saved.character.account_id,
            &recipient.account_id,
        )
        .map_err(db)?
        {
            continue;
        }
        if let Err(error) = endpoint.publish_ordinary_horn(&binding, &receipt.echo) {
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
