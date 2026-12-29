//! C44's original monthly action, including its inner adventure publication.
//! The surrounding socket retains its existing title/rest/readiness hooks.
use super::*;
use crate::{golden_growth_capsule as capsule, ordinary3_session::OrdinarySessionState};

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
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
    let prefix = capsule::publish_before_adventure::<StoreError>(&outcome, clock, |packet| {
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
