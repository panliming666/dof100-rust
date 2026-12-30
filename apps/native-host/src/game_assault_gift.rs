//! A027 current own first native daily gift. Deliberately separate from the
//! original A024 read-only status publisher and generic activity visibility.
//! This file is not registered until the shared production queue approves it.
#[path = "game_assault_gift/attachment.rs"]
mod attachment;
pub(super) use attachment::{AttachmentState, try_claim_attachment, try_open_attachment};

use super::{Services, Session, db};
use crate::{
    activity_control::{ActivityControl, ActivitySnapshot},
    assault_gift_claim::{self, AssaultGiftPlan, AssaultGiftScope},
    live_activity_schedule::LiveActivityView,
    online_delivery::SharedWriter,
    store::{JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
use std::io;

const EVENT: u32 = 320;
const CONFIG_LIMIT: u64 = 1_048_576;

#[derive(PartialEq, Eq)]
struct ExactProfile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
}

/// Claim activation remains its own explicit proof, not a power granted
/// by the existing N1340 read-only bit. Only the actual source-tested
/// default-date isolated operator profile is admitted here.
fn profile(services: &Services) -> io::Result<Option<ExactProfile>> {
    let Some(path) = services.activity_file.as_ref() else {
        return Ok(None);
    };
    let live = services.journey_schedule.refresh()?;
    if live.rejected || !live.schedule.assault_gift_read_only {
        return Ok(None);
    }
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= CONFIG_LIMIT) {
        return Ok(None);
    }
    let Ok(raw) = ActivityControl::new(path).read() else {
        return Ok(None);
    };
    if raw.revision != live.schedule.revision
        || !raw.master_enabled
        || !raw.enabled(EVENT as u16)
        || !raw.events.iter().any(|e| {
            e.id == EVENT as u16 && e.enabled && e.start_utc.is_none() && e.end_utc.is_none()
        })
        || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
        || raw.events.iter().any(|e| e.enabled && e.id != EVENT as u16)
    {
        return Ok(None);
    }
    Ok(Some(ExactProfile { raw, live }))
}

fn current_ready_seria_owner(session: &Session, services: &Services) -> io::Result<bool> {
    let room = &session.room_runtime;
    if session.entry_quest_pending
        || !room.backpack_init_sent
        || room.phase != "Town"
        || room.town != 38
        || room.area != 1
        || room.dungeon_id != 0
        || room.map_id != 0
        || room.active_dungeon_route.is_some()
        || room.pending_story_walk.is_some()
        || room.wisdom.is_some()
        || room.player_dead
    {
        return Ok(false);
    }
    super::story3147_current_town_owner(session, services)
}

fn trusted_seconds(services: &Services) -> io::Result<i64> {
    i64::try_from(services.clock.unix_millis()? / 1000).map_err(|_| db(StoreError::InvalidRecord))
}

fn current(
    session: &Session,
    services: &Services,
    initial: &ExactProfile,
    role: u16,
    owner: &str,
    day: i32,
) -> io::Result<bool> {
    if profile(services)?.as_ref() != Some(initial)
        || !session
            .selected
            .as_ref()
            .is_some_and(|row| row.id == role && row.account_id == owner)
        || !current_ready_seria_owner(session, services)?
    {
        return Ok(false);
    }
    Ok(crate::journey::service_day(trusted_seconds(services)?).map_err(db)? == day)
}

fn compatible_cache(saved: &JourneyDocument, shared: &Option<JourneyDocument>) -> bool {
    let Some(cache) = shared else {
        return true;
    };
    cache == saved
        || (saved.revision == 0
            && saved.document.is_none()
            && cache.revision == 0
            && cache.document.as_ref() == Some(&crate::mailbox::default_document()))
}

fn equal_owner(a: &NativeAccountSnapshot, b: &NativeAccountSnapshot) -> bool {
    a.revision == b.revision
        && a.globals == b.globals
        && a.characters == b.characters
        && a.account.id == b.account.id
        && a.account.created == b.account.created
        && a.account.password_hash == b.account.password_hash
        && a.account.other == b.account.other
}

fn publish(
    writer: &mut SharedWriter,
    session: &mut Session,
    packets: Vec<EntryPacket>,
    role: u16,
    day: i32,
) -> io::Result<()> {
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
    // The source action itself has already published the own N1340. This
    // bookkeeping prevents an unrelated duplicate same-day heartbeat panel.
    session.live_activity.assault_gift_published(role, day);
    Ok(())
}

/// Returns false only outside this active original event command scope; the
/// existing closed-event compatibility dispatcher remains responsible for
/// its exact old C1405/C680 refusal and unchanged ordinary routes.
/// The future shared dispatcher must call this before that old closed path.
pub(super) fn try_claim(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<bool> {
    if opcode != 1405 && !(opcode == 680 && body.get(..4) == Some(&EVENT.to_le_bytes())) {
        return Ok(false);
    }
    let Some(initial) = profile(services)? else {
        return Ok(false);
    };
    if !current_ready_seria_owner(session, services)? {
        return Ok(true);
    }
    let Some(row) = session.selected.clone() else {
        return Ok(true);
    };
    // Lock order matches the existing mailbox/auction shared service.
    // Unresolved header stages cannot enter this independent new document.
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    if !pending.is_empty() {
        return Ok(true);
    }
    let Ok(snapshot) = services.store.assault_gift_owner_snapshot(&row.account_id) else {
        return Ok(true);
    };
    // Dedicated exact count-two, indexed own physical roles. The snapshot's
    // owned rows are the entire admitted scope without foreign payload.
    let roster = snapshot.characters.clone();
    let Ok(saved) = services.store.load_journey_document() else {
        return Ok(true);
    };
    if !compatible_cache(&saved, &shared) {
        return Ok(true);
    }
    // Source takes its actual day within its auction lock; no time or
    // eligibility supplied by the client or copied from a prior panel.
    let now = trusted_seconds(services)?;
    let day = crate::journey::service_day(now).map_err(db)?;
    if !current(session, services, &initial, row.id, &row.account_id, day)? {
        return Ok(true);
    }
    let Some(scope) =
        AssaultGiftScope::checked(&snapshot, &row, &roster, now, true, true).map_err(db)?
    else {
        return Ok(true);
    };
    let Some(AssaultGiftPlan { write, mut packets }) =
        assault_gift_claim::plan(&scope, &saved, opcode, body).map_err(db)?
    else {
        return Ok(true);
    };
    let mut attachment_earned = None;
    if let Some(write) = write {
        // The source rechecks its owner under the auction lock. Keep the
        // exact immutable operator view and current actual Seria/day too.
        if !current(session, services, &initial, row.id, &row.account_id, day)? {
            return Ok(true);
        }
        match crate::assault_attachment_evidence::commit_existing_gift(
            &services.store,
            write,
            &snapshot,
        ) {
            Ok((committed, earned)) => {
                *shared = Some(committed);
                attachment_earned = earned;
            }
            Err(StoreError::CommitOutcomeUnknown) => {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            Err(_) => {
                // A definite failed save has the original active refusal
                // only when fresh exact durable/role/world state is unchanged.
                let Ok(fresh_doc) = services.store.load_journey_document() else {
                    return Ok(true);
                };
                let Ok(fresh_owner) = services.store.assault_gift_owner_snapshot(&row.account_id)
                else {
                    return Ok(true);
                };
                if fresh_doc != saved
                    || fresh_owner.characters != roster
                    || !equal_owner(&fresh_owner, &snapshot)
                    || !current(session, services, &initial, row.id, &row.account_id, day)?
                {
                    return Ok(true);
                }
                let Some(failed) =
                    assault_gift_claim::rollback_reply(&scope, &fresh_doc).map_err(db)?
                else {
                    return Ok(true);
                };
                packets = failed;
            }
        }
    }
    drop(pending);
    drop(shared);
    if !current(session, services, &initial, row.id, &row.account_id, day)? {
        // Do not publish a positive receipt to a displaced owner. An
        // already committed source document stays durable and the next
        // actual current owner will read its account-day receipt normally.
        return Ok(true);
    }
    publish(writer, session, packets, row.id, day)?;
    if let Some(earned) = attachment_earned
        && current(session, services, &initial, row.id, &row.account_id, day)?
    {
        session
            .assault_attachment
            .record(earned, initial, row.id, row.account_id.clone(), day);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_cache_accepts_only_exact_durable_or_existing_default_materialization() {
        let absent = JourneyDocument {
            revision: 0,
            document: None,
        };
        let default = JourneyDocument {
            revision: 0,
            document: Some(crate::mailbox::default_document()),
        };
        assert!(compatible_cache(&absent, &None));
        assert!(compatible_cache(&absent, &Some(default.clone())));
        let mut changed = default.clone();
        changed.document.as_mut().unwrap()["NextId"] = serde_json::json!(3);
        assert!(!compatible_cache(&absent, &Some(changed)));
        let mut committed = default;
        committed.revision = 1;
        assert!(compatible_cache(&committed, &Some(committed.clone())));
        assert!(!compatible_cache(&committed, &Some(absent)));
    }
}
