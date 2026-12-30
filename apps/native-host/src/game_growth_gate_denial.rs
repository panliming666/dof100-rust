//! A154 source refusal feedback only, on the actual authenticated current
//! ordinary owner. No route, event eligibility, reward or write.
use super::{Services, Session};
use crate::{
    growth_gate_denial::{self, DenialContext, DenialObservation, DenialOwnerView, RefusalProfile},
    online_delivery::{OwnerBinding, SharedWriter},
};
use dof100_wire::MessageKey;
use std::{
    fs::File,
    io::{self, Read},
};

const CONFIG_LIMIT: u64 = 1_048_576;

fn observation(services: &Services) -> Option<DenialObservation> {
    let view = services.journey_schedule.refresh().ok()?;
    let typed = view.schedule.growth_refusal_profile;
    if view.rejected || typed == RefusalProfile::Unsupported {
        return None;
    }
    let path = services.activity_file.as_ref()?;
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let file = File::open(path).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > CONFIG_LIMIT {
        return None;
    }
    let mut raw = String::new();
    file.take(CONFIG_LIMIT + 1).read_to_string(&mut raw).ok()?;
    if raw.len() as u64 > CONFIG_LIMIT {
        return None;
    }
    let observed = DenialObservation::checked(&raw, &view, typed)?;
    if services.journey_schedule.refresh().ok()? != view {
        return None;
    }
    Some(observed)
}

fn current_owner(
    session: &Session,
    services: &Services,
) -> Option<(OwnerBinding, DenialOwnerView)> {
    if session.verified_mac.is_none()
        || session.entry_quest_pending
        || !super::current_town_owner(session, services).ok()?
    {
        return None;
    }
    let row = session.selected.as_ref()?;
    let binding = super::sole_ordinary_hero_owner(session, services, None)?;
    if services
        .town_presence
        .lock()
        .ok()?
        .current_party(&binding)
        .is_some()
    {
        return None;
    }
    let view = services
        .store
        .growth_denial_owner_view(&row.account_id, row.id)
        .ok()?;
    if &view.row != row
        || view.account_id != binding.account
        || super::sole_ordinary_hero_owner(session, services, None)? != binding
    {
        return None;
    }
    Some((binding, view))
}

/// Only called in the unchanged nonordinary-denial branch after the
/// existing wisdom handler. Unsupported or unstable observations return
/// false so the original generic Fail20 is still emitted.
pub(super) fn try_denial(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    request: &[u8],
) -> io::Result<bool> {
    if !growth_gate_denial::requested(request) {
        return Ok(false);
    }
    let Some(initial) = observation(services) else {
        return Ok(false);
    };
    let Some((binding, snapshot)) = current_owner(session, services) else {
        return Ok(false);
    };
    let Some(row) = session.selected.as_ref() else {
        return Ok(false);
    };
    let Ok(Some(packets)) = growth_gate_denial::plan(
        request,
        &DenialContext {
            snapshot: &snapshot,
            row,
            runtime: &session.room_runtime,
            current_owner: true,
            ordinary_solitary: true,
            entry_pending: session.entry_quest_pending,
            observation: &initial,
        },
    ) else {
        return Ok(false);
    };
    let Some((fresh_binding, fresh)) = current_owner(session, services) else {
        return Ok(false);
    };
    let Some(latest) = observation(services) else {
        return Ok(false);
    };
    if fresh_binding != binding
        || fresh != snapshot
        || !initial.same_command(&latest)
        || super::sole_ordinary_hero_owner(session, services, None).as_ref() != Some(&binding)
        || services
            .town_presence
            .lock()
            .map_or(true, |p| p.current_party(&binding).is_some())
    {
        return Ok(false);
    }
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
    Ok(true)
}
