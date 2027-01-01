//! C44's original monthly action, including its inner adventure publication.
//! The surrounding socket retains its existing title/rest/readiness hooks.
use super::*;
use crate::{golden_growth_capsule as capsule, ordinary3_session::OrdinarySessionState};

const STARTER_ACTION: u32 = 193;

pub(super) fn starter_action(body: &[u8]) -> bool {
    body.get(7..11) == Some(STARTER_ACTION.to_le_bytes().as_slice())
}

// C507 contains an action, not an item id. Translate only the exact no-target
// request into the ordinary held-item reader, pinning the 86 starter item so
// a stale slot cannot activate the monthly level-95 capsule.
fn starter_request(body: &[u8]) -> Option<[u8; 10]> {
    if body.len() != 19 || !starter_action(body) || body[2..7] != [0; 5] || body[11..] != [0; 8] {
        return None;
    }
    let mut request = [0; 10];
    request[..2].copy_from_slice(&body[..2]);
    request[6..].copy_from_slice(&(crate::starter86::CAPSULE as u32).to_le_bytes());
    Some(request)
}

fn action_ack(slot: u16, success: bool) -> Vec<u8> {
    let mut ack = if success { vec![1] } else { vec![0, 19, 0] };
    ack.extend(slot.to_le_bytes());
    ack.push(0);
    ack.extend(STARTER_ACTION.to_le_bytes());
    ack
}

pub(super) fn apply_action(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
) -> io::Result<()> {
    let slot = body
        .first_chunk::<2>()
        .copied()
        .map(u16::from_le_bytes)
        .unwrap_or_default();
    if let Some(request) = starter_request(body)
        && !session.anton_channel
        && session.anton86.is_none()
        && session.hope86.is_none()
        && session.ordinary_run.is_none()
        && session.room_runtime.active_dungeon_route.is_none()
        && apply_inner(writer, session, services, &request, Some(slot))?
    {
        return Ok(());
    }
    send(writer, 1, 507, &action_ack(slot, false))
}

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
) -> io::Result<bool> {
    apply_inner(writer, session, services, body, None)
}

fn apply_inner(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    action_slot: Option<u16>,
) -> io::Result<bool> {
    let Some(selected) = command_selected_view(session).map_err(db)? else {
        return Ok(false);
    };
    let context = capsule::Context {
        current_owner: current_town_owner(session, services)?,
        phase: &session.room_runtime.phase,
        town: session.room_runtime.town,
        area: session.room_runtime.area,
        fixed_revision: session
            .roster_authority
            .get(&selected.id)
            .and_then(|r| r.fixed_revision),
    };
    let clock = || {
        services
            .clock
            .unix_millis()
            .map(|now| (now / 1000) as i64)
            .map_err(|_| StoreError::Unavailable)
    };
    let Some(outcome) =
        capsule::execute(&services.store, &selected, body, &context, clock).map_err(db)?
    else {
        return Ok(false);
    };
    if let Some(saved) = outcome.prepared.as_ref() {
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
    }
    let mut io_failure = None;
    let prefix = capsule::publish_before_adventure::<StoreError>(&outcome, clock, |mut packet| {
        // Send a single reply on the originating command. Reuse the same
        // post-commit inventory, growth, skills and quest notifications.
        if let Some(slot) = action_slot
            && packet.class == 1
            && packet.opcode == 44
        {
            packet.opcode = 507;
            packet.body = action_ack(slot, outcome.prepared.is_some());
        }
        writer
            .write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
            .map_err(|error| {
                io_failure = Some(error);
                StoreError::Unavailable
            })
    });
    let success = match prefix {
        Ok(success) => success,
        Err(error) => return Err(io_failure.unwrap_or_else(|| db(error))),
    };
    if !success {
        return Ok(true);
    }
    let saved = outcome
        .prepared
        .as_ref()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let Some(cache) = session.endpoint.adventure().map_err(db)? else {
        return Ok(true);
    };
    let mut state = OrdinarySessionState {
        snapshot: saved.snapshot.clone(),
        character: crate::selection_switch::source_selected_runtime(
            &saved.snapshot,
            &saved.character,
        )
        .map_err(db)?,
        runtime: session.room_runtime.clone(),
        adventure: cache.clone(),
        auction: None,
        journey_shown: session.journey_shown.clone(),
    };
    let guild = (session.scene_guild, session.scene_circle);
    let initialized = session.room_runtime.backpack_init_sent;
    let result = capsule::adventure::publish(
        &services.store,
        &mut state,
        guild,
        initialized,
        clock,
        |state, packet| {
            let previous = session.endpoint.adventure()?;
            adopt(session, state)?;
            if packet.is_none()
                && previous
                    .as_ref()
                    .is_some_and(|old| old.challenges != state.adventure.challenges)
            {
                share_adventure_day_stage(
                    session,
                    services,
                    crate::adventure_day::Stage::ShareChallenges,
                    &state.snapshot,
                    &state.adventure,
                    clock()?,
                )
                .map_err(|error| {
                    io_failure = Some(error);
                    StoreError::Unavailable
                })?;
            }
            if let Some(packet) = packet {
                if packet.class == 0 && packet.opcode == 1331 {
                    session.adventure_group = cached_adventure_group(&state.snapshot)?;
                }
                observe_full_rest_profile(session, services, &packet).map_err(|error| {
                    io_failure = Some(error);
                    StoreError::Unavailable
                })?;
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|error| {
                        io_failure = Some(error);
                        StoreError::Unavailable
                    })?;
            }
            Ok(())
        },
    );
    // Keep every successful SQL/cache adoption even if the next publication
    // fails. No sibling roster credential is refreshed by this action.
    adopt(session, &state).map_err(db)?;
    if result.is_ok() && state.adventure.progress != cache.progress {
        let after = &state.adventure.progress;
        let before = &cache.progress;
        if after.materials != before.materials
            || after.points != before.points
            || after.level != before.level
            || after.glory != before.glory
            || after.coins != before.coins
        {
            share_account_profile(session, services, &state.snapshot, clock().map_err(db)?)?;
        } else {
            share_progress(session, services, after)?;
        }
    }
    match result {
        Err(error) => Err(io_failure.unwrap_or_else(|| db(error))),
        Ok(_) => {
            if let Some(error) = io_failure {
                Err(error)
            } else {
                Ok(true)
            }
        }
    }
}
fn share_progress(
    session: &Session,
    services: &Services,
    progress: &crate::adventure_session::AdventureProgress,
) -> io::Result<()> {
    let Some(origin) = session.selected.as_ref() else {
        return Ok(());
    };
    let peers = {
        let online = services
            .online
            .lock()
            .map_err(|_| io::Error::other("online session lock"))?;
        let endpoints = services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?;
        online
            .iter()
            .filter_map(|(&id, &peer)| {
                if peer == session.peer {
                    return None;
                }
                Some((id, Arc::clone(endpoints.get(&peer)?)))
            })
            .collect::<Vec<_>>()
    };
    for (id, endpoint) in peers {
        let Some(binding) = endpoint.binding().map_err(db)? else {
            continue;
        };
        if binding.account != origin.account_id || binding.character != id {
            continue;
        }
        let Some(mut cache) = endpoint
            .adventure()
            .map_err(db)?
            .filter(|cache| cache.owner == id)
        else {
            continue;
        };
        if cache.progress == *progress {
            continue;
        }
        cache.progress = progress.clone();
        #[cfg(test)]
        crate::online_delivery::source_transport_fixture::observe_adventure_prefix(&cache);
        // Source updates this cache before its caught SendToSession write;
        // the challenge/mastery/login-day fields are not replaced here.
        endpoint.set_adventure(Some(cache)).map_err(db)?;
        if let Err(error) = endpoint.writer.clone().write_packet(
            MessageKey {
                class: 0,
                opcode: 1337,
            },
            &progress.update_body(id),
            false,
        ) {
            if endpoint.writer.retired() {
                services
                    .peer_delivery_failures
                    .fetch_add(1, Ordering::AcqRel);
                endpoint.retire();
            } else {
                return Err(error);
            }
        }
    }
    Ok(())
}
fn adopt(session: &mut Session, state: &OrdinarySessionState) -> Result<(), StoreError> {
    let previous = command_selected_view(session)?;
    if previous.as_ref() != Some(&state.character) {
        let physical = state
            .snapshot
            .characters
            .iter()
            .find(|row| {
                row.id == state.character.id && row.account_id == state.character.account_id
            })
            .ok_or(StoreError::InvalidRecord)?;
        let saved = crate::store::PreparedSessionCommand {
            snapshot: state.snapshot.clone(),
            character: physical.clone(),
            packets: vec![],
        };
        title_bead_delivery::adopt_saved(session, &saved)?;
    }
    session.owner_snapshot = Some(state.snapshot.clone());
    session.room_runtime.accepted_quests = state.runtime.accepted_quests.clone();
    session
        .endpoint
        .set_adventure(Some(state.adventure.clone()))
}

#[cfg(test)]
mod action_tests {
    use super::*;
    const REQUEST: [u8; 19] = [70, 0, 0, 0, 0, 0, 0, 193, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];

    #[test]
    fn starter86_capsule_action_193_native_wire() {
        let compact = starter_request(&REQUEST).unwrap();
        assert_eq!(&compact[..6], &[70, 0, 0, 0, 0, 0]);
        assert_eq!(&compact[6..], &498000006u32.to_le_bytes());
        assert_eq!(action_ack(70, true), [1, 70, 0, 0, 193, 0, 0, 0]);
        assert_eq!(action_ack(70, false), [0, 19, 0, 70, 0, 0, 193, 0, 0, 0]);
        for i in 2..REQUEST.len() {
            let mut altered = REQUEST;
            altered[i] ^= 1;
            assert!(starter_request(&altered).is_none());
        }
        for len in 0..REQUEST.len() {
            assert!(starter_request(&REQUEST[..len]).is_none());
        }
        assert!(starter_request(&[0; 20]).is_none());
    }

    #[test]
    #[ignore = "requires private 86 starter profile"]
    fn starter86_capsule_action_193_held_slot_and_single_use() {
        use serde_json::json;
        let now = 1798300000;
        let compact = starter_request(&REQUEST).unwrap();
        let mut row =
            crate::ordinary_hell::tests::fixture(json!([[70, 498000006, 1], [71, 51, 1]]))
                .characters
                .remove(0);
        let mut state = row.state().unwrap();
        let req = capsule::recognize(&row, &compact, now)
            .unwrap()
            .expect("held 86 capsule");
        assert!(capsule::consume(&row, &req, now).unwrap().is_none());
        row.level = 3;
        state["level"] = json!(3);
        state["exp"] =
            json!(dof100_domain::native_level_progression::experience_for_level(3).unwrap());
        row.state_json = state.to_string();
        let next = capsule::consume(&row, &req, now).unwrap().unwrap();
        assert_eq!(next.level, 86);
        assert_eq!(
            crate::period_inventory::effective_inventory(&next.state().unwrap(), now),
            [(71, 51, 1)]
        );
        assert!(capsule::recognize(&next, &compact, now).unwrap().is_none());
        state["inventory_locks"] = json!({"70":true});
        row.state_json = state.to_string();
        assert!(capsule::recognize(&row, &compact, now).unwrap().is_none());
        state["inventory_locks"] = json!({});
        state["inventory"] = json!([[70, 490710140, 1]]);
        row.state_json = state.to_string();
        assert!(capsule::recognize(&row, &compact, now).unwrap().is_none());
    }
}
