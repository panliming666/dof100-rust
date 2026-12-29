//! The dedicated fd72 contract branch follows the original stackable reader.
//! Adopt only a committed current-ID row before lazy ACK/craft/premium output.
use super::*;

enum PublicationError {
    Store(StoreError),
    Io(io::Error),
}
impl From<StoreError> for PublicationError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}
impl From<io::Error> for PublicationError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<bool> {
    let selected = command_selected_view(session).map_err(db)?;
    let phase = session.room_runtime.phase.clone();
    let perks = crate::gold_contract_purchase::Perks {
        room_type: Some(128),
        black_diamond: false,
        reward_grade: true,
        epic: true,
    };
    let context = crate::jar_contract::Context {
        current_owner: current_town_owner(session, services)?,
        phase: &phase,
        now: (now_ms / 1000) as i64,
        fixed_revision: selected
            .as_ref()
            .and_then(|row| session.roster_authority.get(&row.id))
            .and_then(|view| view.fixed_revision),
        perks,
    };
    let Some(outcome) =
        crate::jar_contract::execute(&services.store, selected.as_ref(), body, &context)
            .map_err(db)?
    else {
        return Ok(false);
    };
    if let Some(saved) = outcome.prepared.as_ref() {
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
    }
    crate::jar_contract::publish(
        outcome,
        perks,
        || {
            services
                .clock
                .unix_millis()
                .map(|now| (now / 1000) as i64)
                .map_err(PublicationError::from)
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
                .map_err(PublicationError::from)
        },
    )
    .map_err(|error| match error {
        PublicationError::Store(error) => db(error),
        PublicationError::Io(error) => error,
    })?;
    Ok(true)
}
