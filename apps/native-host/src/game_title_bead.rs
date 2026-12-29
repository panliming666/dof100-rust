//! C1 direct title requests precede the existing pet branch. Session adopts
//! only the saved current role before any lazy response publication.
use super::*;
use crate::store::PreparedSessionCommand;

pub(super) fn selected_view(session: &Session) -> Result<Option<CharacterRecord>, StoreError> {
    let Some(selected) = session.selected.as_ref() else {
        return Ok(None);
    };
    // This is the already retained owner view, never a fresh SQL pool. A stale
    // raw Selected stays stale; execute checks its retained hidden token too.
    let logical = if let Some(previous) = session.owner_snapshot.as_ref()
        && previous.characters.iter().any(|row| row == selected)
    {
        crate::selection_switch::source_selected_runtime(previous, selected)?
    } else {
        selected.clone()
    };
    Ok(Some(logical))
}

pub(super) fn adopt_saved(
    session: &mut Session,
    saved: &PreparedSessionCommand,
) -> Result<(), StoreError> {
    let physical = &saved.character;
    session.selected = Some(physical.clone());
    session.owner_snapshot = Some(saved.snapshot.clone());
    session.roster_authority.insert(
        physical.id,
        crate::selection_session::RequestedRoster::from_physical(&saved.snapshot, physical)?,
    );
    if let Some(rostered) = session
        .roster
        .iter_mut()
        .find(|row| row.id == physical.id && row.account_id == physical.account_id)
    {
        *rostered = physical.clone();
    }
    let logical = crate::selection_switch::source_selected_runtime(&saved.snapshot, physical)?;
    session.room_runtime.accepted_quests = crate::quests::accepted_ids(&logical.state()?)?;
    cache_selected_resume_view(session, &saved.snapshot);
    Ok(())
}

pub(super) fn detailed_actor(
    saved: &PreparedSessionCommand,
    now: i64,
    guild: (u32, u32),
) -> Result<Vec<u8>, StoreError> {
    let row = crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    let profile = NativeAdventureProfile::from_snapshot(&saved.snapshot, now)?;
    let premium =
        crate::premium_state::PremiumView::read(&saved.snapshot.globals, &row.account_id)?;
    let context = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &saved.snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: guild.0,
        guild_group: guild.1,
    };
    crate::entry_actor::detailed_actor(&row, &context, true, now)
}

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
    if crate::title_bead::table(item).map_err(db)?.is_none() {
        return Ok(false);
    }
    // The 32 actual C1 materials all have Event 0. Do not turn this branch
    // into authorization for the other original or configured direct beads.
    if crate::title_bead::event(item).map_err(db)? != Some(0) {
        return Err(db(StoreError::InvalidRecord));
    }
    let timer = i32::try_from(item)
        .ok()
        .and_then(i32::checked_neg)
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let phase = session.room_runtime.phase.clone();
    let context = crate::title_bead::Context {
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
    let outcome = crate::title_bead::execute(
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
    crate::title_bead::publish(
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
    let context = crate::title_bead::Context {
        current_owner: current_town_owner(session, services)?,
        phase: &phase,
        now: (now_ms / 1000) as i64,
        tick: 0,
        ready_at: None,
        supply_available: true,
    };
    let Some(outcome) =
        crate::title_bead::open_dialog(selected.as_ref(), body, &context).map_err(db)?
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
    crate::title_bead::publish_open(outcome, |packet| {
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
