//! UniqueAvatar owns no wear/visual change. ApplyTicketRow adopts only the
//! saved current role before the original ACK/gauge/main/avatar/text prefix.
use super::*;

pub(super) fn execute(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    body: &[u8],
    now_ms: u64,
) -> io::Result<()> {
    let selected = command_selected_view(session).map_err(db)?;
    // Native admission currently serves only the original ordinary-channel
    // town lifecycle: special runs and raid-channel sessions are not admitted.
    let context = crate::unique_avatar::Context {
        current_owner: current_town_owner(session, services)?,
        phase: &session.room_runtime.phase,
        special_run_kind: 0,
        special_run_party: 0,
        raid_channel: false,
        now: (now_ms / 1000) as i64,
        fixed_revision: session
            .selected
            .as_ref()
            .and_then(|row| session.roster_authority.get(&row.id))
            .and_then(|view| view.fixed_revision),
    };
    let outcome = crate::unique_avatar::execute(&services.store, selected.as_ref(), body, &context)
        .map_err(db)?;
    if let Some(saved) = outcome.prepared.as_ref() {
        title_bead_delivery::adopt_saved(session, saved).map_err(db)?;
    }
    crate::unique_avatar::publish(outcome, (now_ms / 1000) as i64, |packet| {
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
    })
    .map_err(db)
}
