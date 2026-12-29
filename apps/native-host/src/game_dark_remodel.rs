//! Only the original 35 remodel selection boxes; no Golden C44 route changes.
use super::*;
use crate::dark_remodel;

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !matches!(opcode, 44 | 160 | 510) {
        return Ok(false);
    }
    let selected = command_selected_view(session).map_err(db)?;
    let source = if body.len() >= 2
        && let Some(selected) = selected.as_ref()
    {
        let slot = i64::from(u16::from_le_bytes(body[..2].try_into().unwrap()));
        selected
            .state()
            .map_err(db)?
            .get("inventory")
            .and_then(serde_json::Value::as_array)
            .and_then(|rows| {
                rows.iter().find(|row| {
                    row.as_array()
                        .is_some_and(|row| row.len() >= 3 && row[0].as_i64() == Some(slot))
                })
            })
            .and_then(|row| row[1].as_i64())
    } else {
        None
    };
    if opcode == 44 {
        // Original UseStackableCore rejects this 14-byte choice submission
        // before looking up the held item. Claim only our proven family;
        // compact and ordinary C44 routes keep their own source paths.
        if body.len() != 14
            || source
                .map(dark_remodel::template)
                .transpose()
                .map_err(db)?
                .flatten()
                .is_none()
        {
            return Ok(false);
        }
        send(writer, 1, 44, &crate::pet_rename::item_use_rejection(body))?;
        return Ok(true);
    }
    let key = source
        .and_then(|item| i32::try_from(item).ok())
        .and_then(i32::checked_neg);
    let phase = session.room_runtime.phase.clone();
    let context = dark_remodel::Context {
        opcode,
        current_owner: current_town_owner(session, services)?,
        phase: &phase,
        now: (services.clock.unix_millis()? / 1000) as i64,
        tick: services.clock.monotonic_millis()?,
        ready_at: key.and_then(|key| session.room_runtime.potion_ready_at.get(&key).copied()),
        fixed_revision: selected
            .as_ref()
            .and_then(|selected| session.roster_authority.get(&selected.id))
            .and_then(|row| row.fixed_revision),
    };
    let Some(outcome) =
        dark_remodel::execute(&services.store, selected.as_ref(), body, &context).map_err(db)?
    else {
        return Ok(false);
    };
    if let Some(saved) = outcome.prepared.as_ref() {
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
    }
    let mut failure = None;
    let result = dark_remodel::publish::<StoreError>(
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
    match result {
        Ok(()) => Ok(true),
        Err(error) => Err(failure.unwrap_or_else(|| db(error))),
    }
}
