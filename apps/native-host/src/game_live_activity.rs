//! Runtime activity observation at the existing native command/heartbeat
//! boundaries. The current owner retains the original activity windows.
use super::{Services, Session};
use crate::{live_activity_schedule::visibility_body, online_delivery::SharedWriter};
use dof100_wire::MessageKey;
use std::io;

pub(super) fn refresh(session: &mut Session, services: &Services) -> io::Result<()> {
    let view = services.journey_schedule.refresh()?;
    if session.live_activity.observe(&view) {
        // Source FestivalSample is revision-scoped; never join intervals
        // across an operator switch, rollback or invalid profile.
        session.journey_sample = None;
        session.honey.reset();
    }
    if !view.schedule.enabled {
        session.journey_shown = None;
    }
    Ok(())
}

pub(super) fn publish_changed(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    let body = visibility_body(&services.journey_schedule.current())?;
    if session.live_activity.display_changed(&body) {
        writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 108,
            },
            &body,
            true,
        )?;
        session.live_activity.display_published(body);
    }
    Ok(())
}
