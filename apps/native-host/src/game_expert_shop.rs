//! Ordinary self-owned dismantler and enchanter displays only. The public profile is an
//! ephemeral TownPresence projection; no persistence, service purchase or
//! payment is available through these commands.
use super::{Services, Session, current_town_owner, db, send};
use crate::{
    expert_machine,
    online_delivery::{OwnerBinding, SharedWriter},
    store::CharacterRecord,
    town_presence::ExpertShop,
};
use std::io;

fn request(body: &[u8], town: u32, area: u32) -> Option<ExpertShop> {
    if body.len() != 16
        || !matches!(body[0], 0 | 3)
        || u32::from_le_bytes(body[1..5].try_into().ok()?) != 1
        || !(1..=11).contains(&body[5])
        || u32::from_le_bytes(body[6..10].try_into().ok()?) != 0
        || u16::from_le_bytes(body[14..16].try_into().ok()?) != u16::MAX
    {
        return None;
    }
    Some(ExpertShop {
        kind: body[0],
        grade: body[5],
        x: u16::from_le_bytes(body[10..12].try_into().ok()?),
        y: u16::from_le_bytes(body[12..14].try_into().ok()?),
        town,
        area,
    })
}

fn machine(row: &CharacterRecord, kind: u8) -> Option<(u8, u32, Vec<u8>)> {
    let state = row.state().ok()?;
    let job = state.get("expert_job")?.as_object()?;
    let profession = match kind {
        0 => 3,
        3 => 1,
        _ => return None,
    };
    if job.get("id")?.as_i64()? != profession {
        return None;
    }
    let grade = u8::try_from(job.get("machine_level")?.as_i64()?).ok()?;
    let rank = job.get("level")?.as_i64()?;
    let durability = u32::try_from(job.get("durability")?.as_i64()?).ok()?;
    // Only the machine grades already verified by the ordinary machine
    // implementation may be advertised. No repair or creation is implied.
    let cap = [300, 300, 300, 300, 300, 300, 300, 400, 500, 600, 700];
    if !(1..=11).contains(&grade)
        || i64::from(grade) > rank
        || durability == 0
        || durability > cap[usize::from(grade - 1)]
    {
        return None;
    }
    let details = expert_machine::details(&state).ok()?;
    Some((grade, durability, details))
}

fn owner(session: &Session, services: &Services) -> io::Result<Option<OwnerBinding>> {
    if session.room_runtime.phase != "Town"
        || session.room_runtime.pending_story_walk.is_some()
        || session.room_runtime.active_dungeon_route.is_some()
        || !current_town_owner(session, services)?
    {
        return Ok(None);
    }
    let Some(row) = session.selected.as_ref() else {
        return Ok(None);
    };
    Ok(session
        .endpoint
        .binding()
        .map_err(db)?
        .filter(|binding| binding.character == row.id && binding.account == row.account_id))
}

fn current_machine(
    session: &Session,
    services: &Services,
    binding: &OwnerBinding,
    kind: u8,
) -> Option<(u8, u32, Vec<u8>)> {
    let selected = session.selected.as_ref()?;
    let snapshot = services.store.account_snapshot(&binding.account).ok()?;
    let physical = snapshot
        .characters
        .iter()
        .find(|row| row.id == binding.character && row.account_id == binding.account)?;
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected).ok()?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &binding.account).ok()?
            != session
                .roster_authority
                .get(&selected.id)
                .and_then(|view| view.fixed_revision)
    {
        return None;
    }
    machine(&runtime, kind)
}

pub(super) fn handle(
    writer: &mut SharedWriter,
    session: &Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<()> {
    let deny = |writer: &mut SharedWriter| send(writer, 1, opcode, &[0, 20, 0]);
    let Some(binding) = owner(session, services)? else {
        return if opcode == 592 { Ok(()) } else { deny(writer) };
    };
    let runtime = &session.room_runtime;
    let mut presence = services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town-view lock"))?;
    if !presence.expert_owner_current(
        session.peer,
        &session.endpoint,
        &binding,
        runtime.town,
        runtime.area,
    ) {
        return if opcode == 592 { Ok(()) } else { deny(writer) };
    }
    match opcode {
        590 => {
            let Some(shop) = request(body, runtime.town, runtime.area) else {
                return deny(writer);
            };
            let Some((grade, _, details)) = current_machine(session, services, &binding, shop.kind)
            else {
                return deny(writer);
            };
            if grade != shop.grade
                || (i64::from(runtime.x) - i64::from(shop.x)).abs() > 512
                || (i64::from(runtime.y) - i64::from(shop.y)).abs() > 256
            {
                return deny(writer);
            }
            // The original order is own details, own public object, other
            // legitimate same-town public viewers, then the own ACK.
            send(writer, 0, 205, &details)?;
            send(writer, 0, 525, &shop.notice(binding.character))?;
            let failures = presence.expert_open(session.peer, &session.endpoint, &binding, shop)?;
            services
                .peer_delivery_failures
                .fetch_add(failures, std::sync::atomic::Ordering::AcqRel);
            send(writer, 1, 590, &[1])
        }
        591 => {
            if body != binding.character.to_le_bytes() {
                return deny(writer);
            }
            let Some(shop) =
                presence.expert_current_shop(session.peer, &session.endpoint, &binding)
            else {
                return deny(writer);
            };
            // The ordinary enchanter display is not an entry or service endpoint.
            if shop.kind != 0 {
                return deny(writer);
            }
            let Some((grade, durability, _)) = current_machine(session, services, &binding, 0)
            else {
                return deny(writer);
            };
            if grade != shop.grade {
                return deny(writer);
            }
            let mut reply = vec![1, 0, grade];
            reply.extend(0u32.to_le_bytes());
            reply.extend(durability.to_le_bytes());
            send(writer, 1, 591, &reply)
        }
        592 => {
            if body.iter().any(|&byte| byte != 0)
                || !presence.expert_remove(session.peer, &session.endpoint, &binding)
            {
                return Ok(());
            }
            let notice = binding.character.to_le_bytes();
            send(writer, 0, 526, &notice)?;
            let failures = presence.expert_broadcast(
                session.peer,
                &session.endpoint,
                &binding,
                526,
                &notice,
            )?;
            services
                .peer_delivery_failures
                .fetch_add(failures, std::sync::atomic::Ordering::AcqRel);
            Ok(())
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_zero_fee_request_only() {
        let body = [0, 1, 0, 0, 0, 3, 0, 0, 0, 0, 20, 0, 30, 0, 255, 255];
        let shop = request(&body, 361, 1).unwrap();
        assert_eq!((shop.grade, shop.x, shop.y), (3, 20, 30));
        assert_eq!(shop.notice(5).len(), 25);
        let mut enchanter = body;
        enchanter[0] = 3;
        let shop = request(&enchanter, 361, 1).unwrap();
        assert_eq!(shop.kind, 3);
        assert_eq!(shop.notice(5).len(), 26);
        assert_eq!(&shop.notice(5)[24..], &[0, 0]);
        for (at, value) in [(0, 2), (1, 2), (5, 12), (6, 1), (14, 0)] {
            let mut bad = body;
            bad[at] = value;
            assert!(request(&bad, 361, 1).is_none());
        }
        assert!(request(&body[..15], 361, 1).is_none());
    }
}
