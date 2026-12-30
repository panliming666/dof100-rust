//! Isolated current-owner Panda bridge. Only explicitly validated 2637 and
//! source-backed singleton ordinary warm role. No generic activity admission.
use super::{Services, Session, db};
use crate::{
    live_activity_schedule::LiveActivityView,
    online_delivery::SharedWriter,
    panda_match::{self, PandaPlan, PandaScope, PandaToken},
    store::{JourneyDocument, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::MessageKey;
use std::io;

#[derive(Default)]
pub(super) struct State {
    token: Option<PandaToken>,
    shown: Option<(u16, i64, i32)>,
}
pub(super) fn shown(session: &Session) -> bool {
    session.panda.shown.is_some()
}
pub(super) fn observe_profile(
    session: &mut Session,
    schedule: &crate::journey_schedule::JourneySchedule,
) {
    if !schedule.panda_first_chance {
        session.panda.shown = None;
    }
}
pub(super) fn clear_selection(session: &mut Session) {
    session.panda.shown = None;
}
pub(super) fn current_owner(session: &Session, services: &Services) -> io::Result<bool> {
    if session.entry_quest_pending
        || !session.room_runtime.backpack_init_sent
        || session.room_runtime.phase != "Town"
        || session.room_runtime.dungeon_id != 0
        || session.room_runtime.map_id != 0
        || session.room_runtime.active_dungeon_route.is_some()
        || session.room_runtime.pending_story_walk.is_some()
        || session.room_runtime.wisdom.is_some()
        || session.room_runtime.player_dead
    {
        return Ok(false);
    }
    super::story3147_current_town_owner(session, services)
}
fn packets(writer: &mut SharedWriter, list: Vec<EntryPacket>) -> io::Result<()> {
    for p in list {
        writer.write_packet(
            MessageKey {
                class: p.class,
                opcode: p.opcode,
            },
            &p.body,
            p.compressed,
        )?;
    }
    Ok(())
}
fn trusted_now(services: &Services) -> io::Result<i64> {
    i64::try_from(services.clock.unix_millis()?).map_err(|_| db(StoreError::InvalidRecord))
}
fn same_profile(expected: &LiveActivityView, current: &LiveActivityView) -> bool {
    !expected.rejected && expected.schedule.panda_first_chance && current == expected
}
fn shown_current(shown: Option<(u16, i64, i32)>, role: u16, day: i32) -> bool {
    shown.is_some_and(|(id, _, observed_day)| id == role && observed_day == day)
}
fn current_profile(
    session: &Session,
    services: &Services,
    expected: &LiveActivityView,
) -> io::Result<bool> {
    let current = services.journey_schedule.refresh()?;
    Ok(same_profile(expected, &current) && current_owner(session, services)?)
}
fn compatible_cache(
    saved: &JourneyDocument,
    shared: &Option<JourneyDocument>,
) -> Result<bool, StoreError> {
    if let Some(cache) = shared {
        if cache.revision != saved.revision {
            return Ok(false);
        }
        if cache.document != saved.document {
            if saved.revision != 0 || saved.document.is_some() {
                return Ok(false);
            }
            let original = crate::journey::NativeJourneyCatalog::pinned()?.document(None)?;
            if cache.document.as_ref() != Some(&original) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
pub(super) fn publish_or_action(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
    body: Option<&[u8]>,
) -> io::Result<()> {
    let profile = services.journey_schedule.refresh()?;
    let schedule = &profile.schedule;
    let refuse = |writer: &mut SharedWriter, body: Option<&[u8]>| {
        if let Some(b) = body {
            packets(writer, panda_match::inactive(b).packets)
        } else {
            Ok(())
        }
    };
    if profile.rejected || !schedule.panda_first_chance || !current_owner(session, services)? {
        session.panda.shown = None;
        return refuse(writer, body);
    }
    let Some(row) = session.selected.clone() else {
        return refuse(writer, body);
    };
    let command_now = i64::try_from(now).map_err(|_| db(StoreError::InvalidRecord))?;
    let observed_now = trusted_now(services)?;
    if observed_now < command_now {
        return refuse(writer, body);
    }
    let old_shown = session.panda.shown;
    let same_view = old_shown.is_some_and(|(id, _, _)| id == row.id);
    // The actual ready owner's dedicated source panel is required before
    // mutation. No fabricated initial chance or alternate activity path.
    if body.is_some() && !same_view {
        return refuse(writer, body);
    }
    let mut shared = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let pending = services
        .pending_mail_headers
        .lock()
        .map_err(|_| io::Error::other("mail header cache"))?;
    let Ok(saved) = services.store.load_journey_document() else {
        return refuse(writer, body);
    };
    if !pending.is_empty()
        || !compatible_cache(&saved, &shared).map_err(db)?
        || !current_profile(session, services, &profile)?
    {
        if body.is_none() {
            session.panda.shown = None;
        }
        return refuse(writer, body);
    }
    let Ok((snapshot, roster)) = services
        .store
        .account_snapshot_with_all_characters(&row.account_id)
    else {
        return refuse(writer, body);
    };
    if session.panda.token.is_none() {
        session.panda.token = Some(PandaToken::new().map_err(db)?);
    }
    // C# samples the real UTC action time under the auction lock. A queued
    // packet's earlier command timestamp is not its current round clock.
    if !current_profile(session, services, &profile)? {
        session.panda.shown = None;
        return refuse(writer, body);
    }
    let now = trusted_now(services)?;
    if now < observed_now {
        return refuse(writer, body);
    }
    let Some(scope) = PandaScope::checked(
        &snapshot,
        &row,
        &roster,
        session
            .panda
            .token
            .as_ref()
            .ok_or_else(|| db(StoreError::InvalidRecord))?,
        now,
        true,
    )
    .map_err(db)?
    else {
        session.panda.shown = None;
        return refuse(writer, body);
    };
    let shown = (
        row.id,
        schedule.revision,
        panda_match::event_day(now).map_err(db)?,
    );
    if body.is_some() && !shown_current(old_shown, shown.0, shown.2) {
        // A stale prior-day view cannot drive this verified same-day
        // lifecycle. A real current-day panel must be observed first.
        return refuse(writer, body);
    }
    if body.is_none() && shown_current(old_shown, shown.0, shown.2) {
        // Same still-active event after an operator revision-only update: no
        // source Added event, therefore no new panel/entry write. Check the
        // real physical scope and clock under the same locks before retaining
        // the prior panel marker.
        if current_profile(session, services, &profile)?
            && scope.clock_current(trusted_now(services)?)
        {
            session.panda.shown = Some(shown);
        } else {
            session.panda.shown = None;
        }
        return Ok(());
    }
    if body.is_none() {
        session.panda.shown = None;
    }
    let planned = if let Some(b) = body {
        panda_match::action(&scope, &saved, b)
    } else if same_view {
        panda_match::pulse(&scope, &saved)
    } else {
        panda_match::enter(&scope, &saved)
    };
    let Ok(PandaPlan {
        write,
        packets: responses,
    }) = planned
    else {
        return refuse(writer, body);
    };
    if let Some(write) = write {
        if !current_profile(session, services, &profile)?
            || !panda_match::mutation_clock_current(&scope, &saved, body, trusted_now(services)?)
                .map_err(db)?
        {
            return refuse(writer, body);
        }
        match services.store.commit_panda_current(write) {
            Ok(committed) => *shared = Some(committed),
            Err(StoreError::CommitOutcomeUnknown) => {
                return Err(db(StoreError::CommitOutcomeUnknown));
            }
            Err(_) => {
                let Some(b) = body else { return Ok(()) };
                let Ok(fresh) = services.store.load_journey_document() else {
                    return refuse(writer, body);
                };
                let Ok((latest, latest_roster)) = services
                    .store
                    .account_snapshot_with_all_characters(&row.account_id)
                else {
                    return refuse(writer, body);
                };
                if fresh != saved
                    || latest.revision != snapshot.revision
                    || latest.globals != snapshot.globals
                    || latest.characters != snapshot.characters
                    || latest_roster != roster
                    || serde_json::to_value(&latest.account)
                        .map_err(|_| db(StoreError::InvalidRecord))?
                        != serde_json::to_value(&snapshot.account)
                            .map_err(|_| db(StoreError::InvalidRecord))?
                    || !current_profile(session, services, &profile)?
                    || !scope.clock_current(trusted_now(services)?)
                {
                    return refuse(writer, body);
                }
                return packets(
                    writer,
                    panda_match::failed_after_rollback(&scope, &saved, b)
                        .map_err(db)?
                        .packets,
                );
            }
        }
    }
    drop(pending);
    drop(shared);
    if !current_profile(session, services, &profile)?
        || !scope.clock_current(trusted_now(services)?)
    {
        session.panda.shown = None;
        return Ok(());
    }
    if body.is_none() {
        let visible = schedule.panda_visibility()?;
        if session.live_activity.display_changed(&visible) {
            writer.write_packet(
                MessageKey {
                    class: 0,
                    opcode: 108,
                },
                &visible,
                true,
            )?;
            session.live_activity.display_published(visible);
        }
        session.panda.shown = Some(shown);
    }
    packets(writer, responses)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panda_same_command_profile_and_panel_day_are_current() {
        let valid = LiveActivityView {
            schedule: crate::journey_schedule::JourneySchedule {
                panda_first_chance: true,
                revision: 1,
                ..Default::default()
            },
            generation: 1,
            rejected: false,
        };
        assert!(same_profile(&valid, &valid));
        let mut restored = valid.clone();
        restored.generation += 2;
        // Invalid then restored to exactly the same schedule is still a
        // distinct interval; a queued command cannot span it.
        assert!(!same_profile(&valid, &restored));
        restored = valid.clone();
        restored.rejected = true;
        assert!(!same_profile(&valid, &restored));
        let mut revision = valid.clone();
        revision.schedule.revision += 1;
        assert!(!same_profile(&valid, &revision));
        // A separately sampled valid command may use an existing same-day
        // panel after an active revision-only update without re-entry.
        assert!(shown_current(Some((1, 1, 7)), 1, 7));
        assert!(!shown_current(Some((1, 1, 7)), 1, 8));
        assert!(!shown_current(Some((1, 1, 7)), 2, 7));
        assert!(!shown_current(None, 1, 7));
    }
}
