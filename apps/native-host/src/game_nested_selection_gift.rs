//! Original level-85 nested choices, sharing the ordinary gift save/publisher.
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
    let context = crate::nested_selection_gift::Context {
        opcode,
        current_owner: current_town_owner(session, services)?,
        now: (services.clock.unix_millis()? / 1000) as i64,
        fixed_revision: selected
            .as_ref()
            .and_then(|row| session.roster_authority.get(&row.id))
            .and_then(|requested| requested.fixed_revision),
    };
    let Some(outcome) =
        crate::nested_selection_gift::execute(&services.store, selected.as_ref(), body, &context)
            .map_err(db)?
    else {
        return Ok(false);
    };
    if let Some(saved) = outcome.prepared.as_ref() {
        // Original OpenGift replaces Selected and its matching roster row only.
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
    }
    let mut failure = None;
    let result = crate::nested_selection_gift::publish::<StoreError>(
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
