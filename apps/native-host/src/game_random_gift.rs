//! Original ordinary random 8111 OpenGift, preserving common outer hooks.
use super::*;
pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !matches!(opcode, 160 | 510) {
        return Ok(false);
    }
    let selected = command_selected_view(session).map_err(db)?;
    if let Some(row) = selected.as_ref()
        && !crate::random_gift::recognizes(row, body, opcode).map_err(db)?
    {
        return Ok(false);
    }
    let now = (services.clock.unix_millis()? / 1000) as i64;
    if crate::starter86::enabled()
        && (session.room_runtime.phase != "Town"
            || session.anton_channel
            || session.anton86.is_some()
            || session.ordinary_run.is_some())
        && let Some(row) = selected.as_ref()
        && let [lo, hi, ..] = body
        && crate::tutorial_flags::inventory(&row.state().map_err(db)?, now)
            .iter()
            .any(|i| {
                i.0 == i32::from(u16::from_le_bytes([*lo, *hi])) && crate::starter86::is_box(i.1)
            })
    {
        send(writer, 1, opcode, &[0, 4, 0])?;
        return Ok(true);
    }
    let context = crate::random_gift::Context {
        opcode,
        current_owner: current_town_owner(session, services)?,
        now,
        fixed_revision: selected
            .as_ref()
            .and_then(|row| session.roster_authority.get(&row.id))
            .and_then(|row| row.fixed_revision),
    };
    let tickets = match (&services.gift_entropy, selected.as_ref()) {
        (Some(entropy), Some(row)) => entropy.observe(row, body, opcode).map_err(db)?,
        _ => None,
    };
    let outcome = match tickets {
        Some(tickets) => crate::random_gift::execute_observed(
            &services.store,
            selected.as_ref(),
            body,
            &context,
            &tickets,
        ),
        None => crate::random_gift::execute(&services.store, selected.as_ref(), body, &context),
    }
    .map_err(db)?;
    let Some(outcome) = outcome else {
        return Ok(false);
    };
    if let Some(saved) = outcome.prepared.as_ref() {
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
    }
    let mut failure = None;
    let result = crate::random_gift::publish::<StoreError>(
        outcome,
        || {
            services
                .clock
                .unix_millis()
                .map(|now| (now / 1000) as i64)
                .map_err(|_| StoreError::Unavailable)
        },
        |packet| {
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
    result
        .map(|()| true)
        .map_err(|error| failure.unwrap_or_else(|| db(error)))
}
