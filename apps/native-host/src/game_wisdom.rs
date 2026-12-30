//! Wisdom uses one connection-local run created only by its paid C16 stage.
use super::*;
use crate::wisdom_pillar::{
    self,
    entry::CostSettings,
    rewards::RewardSettings,
    session::{self as entry_session, Context, State},
};

pub(super) fn enter(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    if body
        .get(..4)
        .map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")))
        != Some(wisdom_pillar::DUNGEON)
    {
        return Ok(false);
    }
    let Some(selected) = command_selected_view(session).map_err(db)? else {
        return Ok(false);
    };
    if session.room_runtime.phase != "Town" {
        if matches!(
            session.room_runtime.phase.as_str(),
            "Selected" | "TutorialPreview"
        ) && selected.state().map_err(db)?["tutorial_finished"] != true
        {
            send(writer, 1, 16, &[0, 20, 0])?;
        }
        return Ok(true);
    }
    let snapshot = services
        .store
        .account_snapshot(&selected.account_id)
        .map_err(db)?;
    let now = (now_ms / 1000) as i64;
    let profile = NativeAdventureProfile::from_snapshot(&snapshot, now).map_err(db)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &selected.account_id)
        .map_err(db)?;
    let actor = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &selected.account_id,
            i32::from(selected.id),
        )
        .map_err(db)?,
        guild_id: session.scene_guild,
        guild_group: session.scene_circle,
    };
    let mut costs = CostSettings::default();
    // The supported live profile can activate weekly stock. Other guide
    // events and paid service operations retain their separate closed lanes.
    if services.journey_schedule.current().weekly_enabled {
        costs.active_events.insert(2208);
    }
    let members = if let Some(binding) = session.endpoint.binding().map_err(db)? {
        if services
            .town_presence
            .lock()
            .map_err(|_| io::Error::other("town-view lock"))?
            .has_multiple_current(&binding)
        {
            2
        } else {
            1
        }
    } else {
        1
    };
    let context = Context {
        members,
        current_owner: current_town_owner(session, services)?,
        body,
        now,
        entered_ticks: crate::room_session::entered_at_ticks(now_ms).map_err(db)?,
        actor: &actor,
        costs: &costs,
        rewards: RewardSettings::default(),
        fatigue_multiplier: 1,
        loopback: true,
    };
    let state = State {
        snapshot,
        selected,
        runtime: session.room_runtime.clone(),
    };
    let admission = match entry_session::prepare(
        &state,
        &context,
        &mut crate::ordinary3_combat::TrustedLootRandom,
    )
    .map_err(db)?
    {
        entry_session::Decision::Rejected(packets) => {
            for packet in packets {
                writer.write_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )?;
            }
            return Ok(true);
        }
        entry_session::Decision::Allowed(token) => token,
    };
    // This source save is independent of the later admission debit. It may
    // refresh only the current role or fail without suppressing the command.
    remember_public_town(session, services, now_ms)?;
    let selected = command_selected_view(session)
        .map_err(db)?
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let state = State {
        snapshot: services
            .store
            .account_snapshot(&selected.account_id)
            .map_err(db)?,
        selected,
        runtime: session.room_runtime.clone(),
    };
    let mut adopted = false;
    let result = entry_session::execute_prepared(
        &services.store,
        state,
        &context,
        admission,
        |publication| {
            if publication.saved && !adopted {
                let physical = crate::selection_switch::source_selected_physical(
                    &publication.state.snapshot,
                    &publication.state.selected,
                )?;
                session.selected = Some(physical.clone());
                session.owner_snapshot = Some(publication.state.snapshot.clone());
                crate::gold_contract_purchase::adopt_current_cache(
                    &publication.state.snapshot,
                    &physical,
                    &mut session.roster,
                    &mut session.roster_authority,
                )?;
                cache_selected_resume_view(session, &publication.state.snapshot);
                adopted = true;
            }
            session.room_runtime = publication.state.runtime;
            if let Some(packet) = publication.packet {
                observe_full_rest_profile(session, services, &packet)
                    .map_err(|_| StoreError::Unavailable)?;
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
            }
            Ok(())
        },
    );
    session.room_runtime = result.state.runtime;
    if let Some((_, error)) = result.fault {
        return Err(db(error));
    }
    Ok(true)
}

pub(super) fn after_entry_core(
    session: &mut Session,
    services: &Services,
    before: Option<&CharacterRecord>,
) -> io::Result<()> {
    if session.room_runtime.dungeon_id != wisdom_pillar::DUNGEON {
        return Ok(());
    }
    if let Some((before, after)) = before.zip(command_selected_view(session).map_err(db)?.as_ref())
    {
        wisdom_pillar::entry::after_dispatch_fatigue(
            &mut session.room_runtime,
            before,
            after,
            (services.clock.unix_millis()? / 1000) as i64,
        )
        .map_err(db)?;
    }
    Ok(())
}

pub(super) fn room_command(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    if session.room_runtime.dungeon_id != wisdom_pillar::DUNGEON || !matches!(opcode, 37 | 45) {
        return Ok(false);
    }
    let current = current_town_owner(session, services)?;
    let selected = command_selected_view(session).map_err(db)?;
    let now = (now_ms / 1000) as i64;
    let mut runtime = session.room_runtime.clone();
    let premium =
        if opcode == 37 && current && matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
        {
            selected
                .as_ref()
                .zip(session.owner_snapshot.as_ref())
                .map(|(row, snapshot)| {
                    crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)
                })
                .transpose()
                .map_err(db)?
        } else {
            None
        };
    let mut io_error = None;
    let mut publish = |state: &crate::room_loading::RoomRuntime,
                       packet: crate::town_entry::EntryPacket| {
        session.room_runtime = state.clone();
        observe_full_rest_profile(session, services, &packet)
            .and_then(|()| {
                writer.write_c1_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
            })
            .map_err(|error| {
                io_error = Some(error);
                StoreError::Unavailable
            })
    };
    let result = if opcode == 45 {
        wisdom_pillar::movement::execute(
            &mut runtime,
            selected.as_ref(),
            current,
            body,
            now,
            true,
            &mut publish,
        )
    } else {
        wisdom_pillar::loading::execute(
            &mut runtime,
            selected.as_ref(),
            &crate::room_loading::RoomLoadingContext {
                current_owner: current,
                now,
                has_room: true,
                room_type: Some(128),
                skill_contract: premium.as_ref().is_some_and(|p| p.skill_contract(now)),
                privilege_enabled: false,
                privilege_until: 0,
            },
            premium.as_ref().is_some_and(|p| p.active(22, now)),
            &mut publish,
        )
    };
    session.room_runtime = runtime;
    if let Some(error) = io_error {
        return Err(error);
    }
    result.map_err(db)?;
    Ok(true)
}

fn adopt_combat(
    session: &mut Session,
    state: &crate::ordinary3_session::OrdinarySessionState,
    read_current: bool,
) -> Result<(), StoreError> {
    session.room_runtime = state.runtime.clone();
    if read_current {
        let current = state
            .snapshot
            .characters
            .iter()
            .find(|row| row.id == state.character.id)
            .ok_or(StoreError::InvalidRecord)?;
        let view = crate::selection_switch::source_selected_runtime(&state.snapshot, current)?;
        session.selected = Some(if state.character == view {
            current.clone()
        } else {
            state.character.clone()
        });
        session.owner_snapshot = Some(state.snapshot.clone());
        crate::gold_contract_purchase::adopt_current_cache(
            &state.snapshot,
            current,
            &mut session.roster,
            &mut session.roster_authority,
        )?;
        cache_selected_resume_view(session, &state.snapshot);
    }
    session
        .endpoint
        .set_adventure(Some(state.adventure.clone()))?;
    session.journey_shown = state.journey_shown.clone();
    Ok(())
}

pub(super) fn combat(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    ground_command(writer, session, services, 39, body, now_ms)
}
pub(super) fn pickup(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    ground_command(writer, session, services, 43, body, now_ms)
}
pub(super) fn life_command(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    if session.room_runtime.dungeon_id != wisdom_pillar::DUNGEON
        || session.room_runtime.wisdom.is_none()
        || session.selected.is_none()
    {
        return Ok(false);
    }
    let current = current_town_owner(session, services)?;
    let snapshot = session
        .owner_snapshot
        .clone()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let selected = command_selected_view(session)
        .map_err(db)?
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let before_revision = snapshot.revision;
    let before_selected = selected.clone();
    let now = (now_ms / 1000) as i64;
    let adventure = session
        .endpoint
        .adventure()
        .map_err(db)?
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let state = crate::ordinary3_session::OrdinarySessionState {
        snapshot,
        character: selected,
        runtime: session.room_runtime.clone(),
        adventure,
        auction: auction.clone(),
        journey_shown: session.journey_shown.clone(),
    };
    let context = crate::ordinary3_session::OrdinaryCommandContext::source_factory_default(
        opcode,
        body,
        current,
        &services.pickup_rules,
        (session.scene_guild, session.scene_circle),
        session.arad_refresh_at,
    );
    let mut io_error = None;
    let mut read_current = false;
    let result = wisdom_pillar::dispatch::execute_factory_life(
        &services.store,
        state,
        &context,
        || {
            services
                .clock
                .unix_millis()
                .map(|ms| (ms / 1000) as i64)
                .unwrap_or(now)
        },
        |publication| {
            if publication.state.snapshot.revision != before_revision
                || publication.state.character != before_selected
            {
                read_current = true;
            }
            adopt_combat(session, &publication.state, read_current)?;
            if let crate::ordinary3_session::OrdinaryStage::AdventureDay(stage) = publication.stage
            {
                share_adventure_day_stage(
                    session,
                    services,
                    stage,
                    &publication.state.snapshot,
                    &publication.state.adventure,
                    now,
                )
                .map_err(|_| StoreError::Unavailable)?;
            }
            *auction = publication.state.auction;
            for packet in publication.packets {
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
                        io_error = Some(error);
                        StoreError::Unavailable
                    })?;
            }
            Ok(())
        },
    );
    adopt_combat(session, &result.state, read_current).map_err(db)?;
    *auction = result.state.auction;
    if let Some(error) = io_error {
        return Err(error);
    }
    if result.close_transport {
        return Err(db(result
            .failure
            .map_or(StoreError::Unavailable, |f| f.error)));
    }
    Ok(true)
}
fn ground_command(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    if session.room_runtime.dungeon_id != wisdom_pillar::DUNGEON
        || !matches!(
            session.room_runtime.phase.as_str(),
            "DungeonSelect" | "Dungeon"
        )
        || session.selected.is_none()
    {
        return Ok(false);
    }
    let current = current_town_owner(session, services)?;
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let state = ordinary_card_state(session, services, auction.clone())?;
    let context = crate::ordinary3_session::OrdinaryCommandContext::source_factory_default(
        opcode,
        body,
        current,
        &services.pickup_rules,
        (session.scene_guild, session.scene_circle),
        session.arad_refresh_at,
    );
    let now = (now_ms / 1000) as i64;
    let mut read_current = false;
    let mut io_error = None;
    let before_revision = state.snapshot.revision;
    let before_selected = state.character.clone();
    let mut clock = || {
        services
            .clock
            .unix_millis()
            .map(|ms| (ms / 1000) as i64)
            .unwrap_or(now)
    };
    let mut publisher = |publication: crate::ordinary3_session::OrdinaryPublication| {
        if publication.stage == crate::ordinary3_session::OrdinaryStage::Experience37
            || opcode == 43
                && (publication.state.snapshot.revision != before_revision
                    || publication.state.character != before_selected)
        {
            read_current = true;
        }
        adopt_combat(session, &publication.state, read_current)?;
        if let crate::ordinary3_session::OrdinaryStage::AdventureDay(stage) = publication.stage {
            share_adventure_day_stage(
                session,
                services,
                stage,
                &publication.state.snapshot,
                &publication.state.adventure,
                now,
            )
            .map_err(|_| StoreError::Unavailable)?;
        }
        *auction = publication.state.auction;
        for packet in publication.packets {
            observe_full_rest_profile(session, services, &packet)
                .and_then(|()| {
                    writer.write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                })
                .map_err(|error| {
                    io_error = Some(error);
                    StoreError::Unavailable
                })?;
        }
        Ok(())
    };
    let result = if opcode == 39 {
        wisdom_pillar::dispatch::execute_factory39(
            &services.store,
            state,
            &context,
            &mut clock,
            crate::room_session::combat_entropy,
            &mut publisher,
        )
    } else {
        wisdom_pillar::dispatch::execute_factory43(
            &services.store,
            state,
            &context,
            &mut clock,
            &mut publisher,
        )
    };
    adopt_combat(session, &result.state, read_current).map_err(db)?;
    *auction = result.state.auction;
    if let Some(error) = io_error {
        return Err(error);
    }
    if result.close_transport {
        return Err(db(result
            .failure
            .map_or(StoreError::Unavailable, |failure| failure.error)));
    }
    Ok(true)
}

pub(super) fn settle(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    if session.room_runtime.dungeon_id != wisdom_pillar::DUNGEON || session.selected.is_none() {
        return Ok(false);
    }
    let current = current_town_owner(session, services)?;
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let state = ordinary_card_state(session, services, auction.clone())?;
    let context = crate::ordinary3_session::OrdinaryCommandContext::source_factory_default(
        46,
        body,
        current,
        &services.pickup_rules,
        (session.scene_guild, session.scene_circle),
        session.arad_refresh_at,
    );
    let now = (now_ms / 1000) as i64;
    let mut io_error = None;
    let result = wisdom_pillar::dispatch::execute_factory46(
        &services.store,
        state,
        &context,
        &mut crate::ordinary3_combat::TrustedLootRandom,
        || {
            let ms = services.clock.unix_millis().unwrap_or(now_ms);
            crate::ordinary3_settlement_session::SettlementClock {
                now: (ms / 1000) as i64,
                ticks: crate::room_session::entered_at_ticks(ms).unwrap_or_default(),
            }
        },
        |publication| {
            let publication_state = &publication.ordinary.state;
            adopt_combat(session, publication_state, publication.read_current)?;
            if let crate::ordinary3_session::OrdinaryStage::AdventureDay(stage) =
                publication.ordinary.stage
            {
                share_adventure_day_stage(
                    session,
                    services,
                    stage,
                    &publication_state.snapshot,
                    &publication_state.adventure,
                    now,
                )
                .map_err(|_| StoreError::Unavailable)?;
            }
            *auction = publication_state.auction.clone();
            for packet in publication.ordinary.packets {
                observe_full_rest_profile(session, services, &packet)
                    .and_then(|()| {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                    })
                    .map_err(|error| {
                        io_error = Some(error);
                        StoreError::Unavailable
                    })?;
            }
            Ok(())
        },
    );
    adopt_combat(session, &result.ordinary.state, result.read_current).map_err(db)?;
    *auction = result.ordinary.state.auction;
    if let Some(error) = io_error {
        return Err(error);
    }
    if result.ordinary.close_transport {
        return Err(db(result
            .ordinary
            .failure
            .map_or(StoreError::Unavailable, |f| f.error)));
    }
    Ok(true)
}

pub(super) fn return_to_town(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    if session.room_runtime.dungeon_id != wisdom_pillar::DUNGEON || session.selected.is_none() {
        return Ok(false);
    }
    let _ = body; // Source C42 accepts the body without interpreting it.
    let current = current_town_owner(session, services)?;
    let logical = command_selected_view(session)
        .map_err(db)?
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let mut state = State {
        snapshot: services
            .store
            .account_snapshot(&logical.account_id)
            .map_err(db)?,
        selected: logical,
        runtime: session.room_runtime.clone(),
    };
    let now = (now_ms / 1000) as i64;
    let profile = NativeAdventureProfile::from_snapshot(&state.snapshot, now).map_err(db)?;
    let premium = crate::premium_state::PremiumView::read(
        &state.snapshot.globals,
        &state.selected.account_id,
    )
    .map_err(db)?;
    let actor = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &state.snapshot.globals,
            &state.selected.account_id,
            i32::from(state.selected.id),
        )
        .map_err(db)?,
        guild_id: session.scene_guild,
        guild_group: session.scene_circle,
    };
    let authority = town_resume_authority(services);
    let mut io_error = None;
    let mut adopted = false;
    let result = wisdom_pillar::exit::execute_factory_core(
        &services.store,
        &mut state,
        &wisdom_pillar::exit::Context {
            current_owner: current,
            now,
            actor: &actor,
            resume_policy: authority.policy,
        },
        |publication| {
            session.room_runtime = publication.state.runtime.clone();
            if publication.read_current {
                let physical = crate::selection_switch::source_selected_physical(
                    &publication.state.snapshot,
                    &publication.state.selected,
                )?;
                session.selected = Some(physical.clone());
                session.owner_snapshot = Some(publication.state.snapshot.clone());
                crate::gold_contract_purchase::adopt_current_cache(
                    &publication.state.snapshot,
                    &physical,
                    &mut session.roster,
                    &mut session.roster_authority,
                )?;
                cache_selected_resume_view(session, &publication.state.snapshot);
                adopted = true;
            }
            if let Some(packet) = publication.packet {
                observe_full_rest_profile(session, services, &packet)
                    .and_then(|()| {
                        writer.write_packet(
                            MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                    })
                    .map_err(|error| {
                        io_error = Some(error);
                        StoreError::Unavailable
                    })?;
            }
            Ok(())
        },
    );
    session.room_runtime = state.runtime;
    if result.is_ok() && result.as_ref().is_ok_and(|saved| *saved) && !adopted {
        let physical =
            crate::selection_switch::source_selected_physical(&state.snapshot, &state.selected)
                .map_err(db)?;
        session.selected = Some(physical.clone());
        session.owner_snapshot = Some(state.snapshot.clone());
        crate::gold_contract_purchase::adopt_current_cache(
            &state.snapshot,
            &physical,
            &mut session.roster,
            &mut session.roster_authority,
        )
        .map_err(db)?;
        cache_selected_resume_view(session, &state.snapshot);
    }
    if let Some(error) = io_error {
        return Err(error);
    }
    result.map_err(db)?;
    Ok(true)
}
