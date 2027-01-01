//! Original slot-ticket dispatch and its public post-dispatch completion.
use super::*;
use crate::growth_equip_ticket;

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !(matches!(opcode, 44 | 507) || opcode == 160 && crate::campaign86::k_profile()) {
        return Ok(false);
    };
    let selected = command_selected_view(session).map_err(db)?;
    let events =
        crate::skin_slot_unlock::visible_configured_events(services.activity_file.as_deref())
            .map_err(db)?;
    let phase = session.room_runtime.phase.clone();
    let now = i64::try_from(services.clock.unix_millis()?)
        .map_err(|_| io::Error::other("slot-ticket clock range"))?;
    let context = growth_equip_ticket::Context {
        current_owner: current_town_owner(session, services)?,
        phase: &phase,
        now_millis: now,
        last_use_millis: session.last_ticket_use_millis,
        fixed_revision: selected
            .as_ref()
            .and_then(|row| session.roster_authority.get(&row.id))
            .and_then(|row| row.fixed_revision),
        battle_pass_open: events.contains(&2520),
    };
    let Some(outcome) =
        growth_equip_ticket::execute(&services.store, selected.as_ref(), opcode, body, &context)
            .map_err(db)?
    else {
        return Ok(false);
    };
    if let Some(saved) = outcome.prepared.as_ref() {
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
        session.room_runtime.accepted_quests = crate::quests::accepted_ids(
            &outcome
                .selected
                .as_ref()
                .ok_or_else(|| db(StoreError::InvalidRecord))?
                .state()
                .map_err(db)?,
        )
        .map_err(db)?;
    }
    if outcome.used {
        session.last_ticket_use_millis = Some(
            i64::try_from(services.clock.unix_millis()?)
                .map_err(|_| io::Error::other("slot-ticket clock range"))?,
        );
    }
    let adventure_name = session.adventure_group.clone();
    let guild = (session.scene_guild, session.scene_circle);
    let mut failure = None;
    let projected = growth_equip_ticket::publish(
        outcome,
        |snapshot, row, now| {
            let profile = NativeAdventureProfile::from_snapshot(snapshot, now)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
            Ok(crate::entry_actor::ActorContext {
                region: 99,
                channel: 14,
                adventure_name: &adventure_name,
                adventure_level: profile.level,
                has_room: true,
                black_diamond: false,
                skill_contract: premium.skill_contract(now),
                speech_standing: crate::social_state::standing(
                    &snapshot.globals,
                    &row.account_id,
                    i32::from(row.id),
                )?,
                guild_id: guild.0,
                guild_group: guild.1,
            })
        },
        &crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        },
        || {
            services
                .clock
                .unix_millis()
                .map(|now| (now / 1000) as i64)
                .map_err(|_| StoreError::Unavailable)
        },
        |packet| {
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
                .map_err(|error| {
                    failure = Some(error);
                    StoreError::Unavailable
                })
        },
    );
    let projected = projected.map_err(|error| failure.unwrap_or_else(|| db(error)))?;
    if projected {
        session.completion_projection_character = session.selected.as_ref().map(|row| row.id);
    }
    session.growth_ticket_post = selected.map(|row| (row, opcode));
    Ok(true)
}

/// Hook after the shared ordinary adventure/appearance post-dispatch stages.
pub(super) fn post(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    let Some((before, opcode)) = session.growth_ticket_post.take() else {
        return Ok(());
    };
    let Some(after) = command_selected_view(session).map_err(db)? else {
        return Ok(());
    };
    if before.id != after.id
        || before.account_id != after.account_id
        || !current_town_owner(session, services)?
    {
        return Ok(());
    };
    let now = (services.clock.unix_millis()? / 1000) as i64;
    if before.state_json != after.state_json
        && crate::completion_projection::grow(&before).map_err(db)?
            != crate::completion_projection::grow(&after).map_err(db)?
    {
        let snapshot = services
            .store
            .account_snapshot(&after.account_id)
            .map_err(db)?;
        for packet in crate::awakening_ticket::adventure_change(&snapshot, &before, &after, now)
            .map_err(db)?
        {
            writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )?;
        }
    }
    if session.room_runtime.phase == "Town"
        && before.state_json != after.state_json
        && before.state_json.contains("\"skill_switch_cn\"")
    {
        let snapshot = services
            .store
            .account_snapshot(&after.account_id)
            .map_err(db)?;
        let contract =
            crate::premium_state::PremiumView::read(&snapshot.globals, &after.account_id)
                .map_err(db)?
                .skill_contract(now);
        for packet in
            growth_equip_ticket::post::switch_changes(&before, &after, now, contract).map_err(db)?
        {
            writer.write_c1_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )?;
        }
    }
    if !matches!(opcode, 160 | 507) {
        return Ok(());
    };
    let events =
        crate::skin_slot_unlock::visible_configured_events(services.activity_file.as_deref())
            .map_err(db)?;
    if !events.contains(&2520) {
        return Ok(());
    };
    let fixed = session
        .roster_authority
        .get(&after.id)
        .and_then(|row| row.fixed_revision);
    let result = growth_equip_ticket::post::prepare_pass_view(
        &services.store,
        &after,
        fixed,
        session.battle_pass_view.as_ref(),
        &session.room_runtime.phase,
        true,
        now,
    )
    .map_err(db)?;
    if let Some(saved) = result.prepared.as_ref() {
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
        session.room_runtime.accepted_quests = crate::quests::accepted_ids(
            &result
                .selected
                .as_ref()
                .ok_or_else(|| db(StoreError::InvalidRecord))?
                .state()
                .map_err(db)?,
        )
        .map_err(db)?;
    }
    let Some(view) = result.view else {
        return Ok(());
    };
    for index in 0..3 {
        let packet = view.packet(index).map_err(db)?;
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    session.battle_pass_view = Some(view.marker.clone());
    for hint in view.first_hints(events.contains(&2631)).map_err(db)? {
        send(
            writer,
            0,
            488,
            &crate::town_entry::activity_body(&hint, false).map_err(db)?,
        )?;
    }
    Ok(())
}
