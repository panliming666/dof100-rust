//! C1 fixed title requests precede the existing pet branch. Session adopts
//! only the saved current role before any lazy response publication.
use super::title_bead_delivery::{adopt_saved, detailed_actor, selected_view};
use super::*;

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    if body.len() != 10 || body[0] != 0 {
        return Ok(false);
    }
    let selected = selected_view(session).map_err(db)?;
    let Some(row) = selected.as_ref() else {
        return Ok(false);
    };
    let now = (now_ms / 1000) as i64;
    let source = i32::from(u16::from_le_bytes([body[1], body[2]]));
    let state = row.state().map_err(db)?;
    let item = crate::period_inventory::effective_inventory(&state, now)
        .iter()
        .find(|row| row.0 == source)
        .map_or(0, |row| row.1);
    if crate::forest_title_bead::card(item).map_err(db)?.is_none() {
        return Ok(false);
    }
    // The 65 actual C1 materials all have Event 0. Do not turn this branch
    // into authorization for the other original or configured direct beads.
    if crate::forest_title_bead::event(item).map_err(db)? != Some(0) {
        return Err(db(StoreError::InvalidRecord));
    }
    let timer = i32::try_from(item)
        .ok()
        .and_then(i32::checked_neg)
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let phase = session.room_runtime.phase.clone();
    let context = crate::forest_title_bead::Context {
        current_owner: current_town_owner(session, services)?,
        phase: &phase,
        now,
        tick: services.clock.monotonic_millis()?,
        ready_at: session.room_runtime.potion_ready_at.get(&timer).copied(),
        supply_available: true,
    };
    let fixed_revision = session
        .roster_authority
        .get(&row.id)
        .and_then(|view| view.fixed_revision);
    let outcome = crate::forest_title_bead::execute(
        &services.store,
        selected.as_ref(),
        body,
        &context,
        fixed_revision,
    )
    .map_err(db)?
    .ok_or_else(|| db(StoreError::InvalidRecord))?;
    if let Some((key, value)) = outcome.ready_at {
        session.room_runtime.potion_ready_at.insert(key, value);
    }
    if let Some(saved) = outcome.prepared.as_ref() {
        adopt_saved(session, saved).map_err(db)?;
    }
    let guild = (session.scene_guild, session.scene_circle);
    crate::forest_title_bead::publish(
        outcome,
        now,
        |saved| detailed_actor(saved, now, guild),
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
                .map_err(|_| StoreError::Unavailable)
        },
    )
    .map_err(db)?;
    Ok(true)
}

pub(super) fn open(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    let selected = selected_view(session).map_err(db)?;
    let phase = session.room_runtime.phase.clone();
    let context = crate::forest_title_bead::Context {
        current_owner: current_town_owner(session, services)?,
        phase: &phase,
        now: (now_ms / 1000) as i64,
        tick: 0,
        ready_at: None,
        supply_available: true,
    };
    let Some(outcome) =
        crate::forest_title_bead::open_dialog(selected.as_ref(), body, &context).map_err(db)?
    else {
        return Ok(false);
    };
    if outcome.apply_selected {
        // ApplyTicketRow(s, existing): retain physical Selected and all hidden
        // tokens; only its already retained current roster row is reapplied.
        let physical = session
            .selected
            .as_ref()
            .ok_or_else(|| db(StoreError::InvalidRecord))?;
        if let Some(rostered) = session
            .roster
            .iter_mut()
            .find(|row| row.id == physical.id && row.account_id == physical.account_id)
        {
            *rostered = physical.clone();
        }
        session.room_runtime.accepted_quests = crate::quests::accepted_ids(
            &selected
                .as_ref()
                .ok_or_else(|| db(StoreError::InvalidRecord))?
                .state()
                .map_err(db)?,
        )
        .map_err(db)?;
    }
    crate::forest_title_bead::publish_open(outcome, |packet| {
        writer
            .write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )
            .map_err(|_| StoreError::Unavailable)
    })
    .map_err(db)?;
    Ok(true)
}
