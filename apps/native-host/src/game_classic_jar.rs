//! C1956 invokes the original three separate persistence stages. Publication
//! adopts only the successful current role; sibling roster tokens stay old.
use super::*;
use crate::classic_jar::session::{self as classic, Callbacks, Context, Stage, State};
use crate::{activity_control::ActivitySnapshot, journey_schedule::JourneySchedule};
use std::{cell::RefCell, path::Path};

/// N108 must advertise the same jar that C1956 accepts. Keep a configured
/// file live (including an absent or invalid file), and respect overrides.
pub(super) fn startup_schedule(
    k_profile: bool,
    file: Option<&Path>,
    configured: Option<JourneySchedule>,
) -> Option<JourneySchedule> {
    configured.or_else(|| {
        (k_profile && file.is_none()).then(|| JourneySchedule {
            classic_enabled: true,
            ..JourneySchedule::default()
        })
    })
}

/// Only the jar command gets this local default. The normal initial snapshot
/// also contains other dormant switches that must not become active.
fn jar_defaults(k_profile: bool, visible: bool) -> ActivitySnapshot {
    let mut snapshot = ActivitySnapshot::initial();
    if k_profile && visible {
        snapshot.master_enabled = true;
        for event in &mut snapshot.events {
            event.enabled = event.id == crate::classic_jar::EVENT;
        }
    }
    snapshot
}

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    socket: &TcpStream,
    body: &[u8],
) -> io::Result<()> {
    let Some(selected) = command_selected_view(session).map_err(db)? else {
        return send(writer, 1, 1956, &[0, 20, 0]);
    };
    let snapshot = services
        .store
        .account_snapshot(&selected.account_id)
        .map_err(db)?;
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let phase = session.room_runtime.phase.clone();
    let context = Context {
        current_owner: current_town_owner(session, services)?,
        phase: &phase,
        special_kind: if session.room_runtime.siroco_chain_quest == 0 {
            0
        } else {
            11
        },
        special_party: 0,
        raid_channel: false,
        fixed_revision: session
            .roster_authority
            .get(&selected.id)
            .and_then(|v| v.fixed_revision),
    };
    let state = State {
        snapshot,
        selected: Some(selected),
        auction: auction.clone(),
        reminder: session.classic_clock.reminder,
        queued_bytes: session.classic_clock.queued_bytes,
        before_reply: session.classic_clock.before_reply,
        clock_character: session.classic_clock.character,
    };
    let io_error = RefCell::new(None);
    let outcome = classic::execute(
        &services.store,
        state,
        body,
        &context,
        Callbacks {
            clock: || {
                services
                    .clock
                    .unix_millis()
                    .map(|n| (n / 1000) as i64)
                    .map_err(|e| {
                        *io_error.borrow_mut() = Some(e);
                        StoreError::Unavailable
                    })
            },
            configuration: || match services.activity_file.as_ref() {
                Some(path) => crate::activity_control::ActivityControl::new(path)
                    .read()
                    .map_err(|e| {
                        *io_error.borrow_mut() = Some(e);
                        StoreError::Unavailable
                    }),
                None => Ok(jar_defaults(
                    crate::campaign86::k_profile(),
                    services.journey_schedule.current().classic_enabled,
                )),
            },
            mark_reply: || {
                crate::classic_jar::transport::available(socket).map_err(|e| {
                    *io_error.borrow_mut() = Some(e);
                    StoreError::Unavailable
                })
            },
            publish: |out: &classic::Outcome, stage, packets: &[crate::town_entry::EntryPacket]| {
                *auction = out.state.auction.clone();
                adopt_clock(session, &out.state);
                if stage == Stage::Adopted
                    && let Some(saved) = out.prepared.as_ref()
                {
                    title_bead_delivery::adopt_saved(session, saved)?;
                }
                for packet in packets {
                    if let Err(error) = writer.write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    ) {
                        *io_error.borrow_mut() = Some(error);
                        return Err(StoreError::Unavailable);
                    }
                }
                Ok(())
            },
        },
    );
    *auction = outcome.state.auction.clone();
    adopt_clock(session, &outcome.state);
    if let Some((stage, error)) = outcome.failure {
        eprintln!("CLASSIC_NATIVE_FAILURE stage={stage:?} category={error:?}");
        return Err(io_error.into_inner().unwrap_or_else(|| db(error)));
    }
    Ok(())
}
fn adopt_clock(session: &mut Session, state: &State) {
    session.classic_clock.character = state.clock_character;
    session.classic_clock.queued_bytes = state.queued_bytes;
    session.classic_clock.before_reply = state.before_reply;
    session.classic_clock.reminder = state.reminder;
}
pub(super) fn remind(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
) -> io::Result<()> {
    if !current_town_owner(session, services)?
        || session.room_runtime.phase != "Town"
        || session.room_runtime.siroco_chain_quest != 0
    {
        return Ok(());
    }
    let configuration = match services.activity_file.as_ref() {
        Some(path) => crate::activity_control::ActivityControl::new(path).read()?,
        None => crate::activity_control::ActivitySnapshot::initial(),
    };
    if !configuration.enabled(crate::classic_jar::EVENT) {
        return Ok(());
    }
    let Some(row) = command_selected_view(session).map_err(db)? else {
        return Ok(());
    };
    session.classic_clock.for_character(row.id);
    let mut auction = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    let snapshot = session
        .owner_snapshot
        .as_ref()
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let _caught =
        classic::initialize_auction_cache(&services.store, snapshot, &mut auction).map_err(db)?;
    let document = auction
        .as_ref()
        .and_then(|a| a.document.as_ref())
        .ok_or_else(|| db(StoreError::InvalidRecord))?;
    let now = (services.clock.unix_millis()? / 1000) as i64;
    let Some((revision, packet)) = crate::classic_jar::publication::reminder(
        document,
        &row,
        session.classic_clock.reminder,
        now,
    )
    .map_err(db)?
    else {
        return Ok(());
    };
    session.classic_clock.reminder = revision;
    drop(auction);
    let configuration = match services.activity_file.as_ref() {
        Some(path) => crate::activity_control::ActivityControl::new(path).read()?,
        None => crate::activity_control::ActivitySnapshot::initial(),
    };
    if current_town_owner(session, services)? && configuration.enabled(crate::classic_jar::EVENT) {
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{jar_defaults, startup_schedule};
    use crate::{
        classic_jar::{self, EVENT, JAR},
        journey_schedule::JourneySchedule,
        ordinary3_combat::{DrawKind, LootRandom},
        store::{CharacterRecord, StoreError},
    };
    use flate2::read::ZlibDecoder;
    use std::{io::Read, path::Path};

    #[test]
    fn starter86_k_jar_visibility_and_command_match_without_global_activation() {
        assert!(startup_schedule(false, None, None).is_none());
        assert!(startup_schedule(true, Some(Path::new("activities.json")), None).is_none());
        let closed = JourneySchedule::default();
        assert_eq!(
            startup_schedule(true, None, Some(closed.clone())),
            Some(closed)
        );
        for (k, visible) in [(true, false), (false, false), (false, true)] {
            assert!(!jar_defaults(k, visible).enabled(EVENT));
        }
        let schedule = startup_schedule(true, None, None).unwrap();
        let body = crate::live_activity_schedule::visibility_body(&schedule).unwrap();
        let mut raw = Vec::new();
        ZlibDecoder::new(body.as_slice())
            .read_to_end(&mut raw)
            .unwrap();
        let events: Vec<_> = raw[2..raw.len() - 1]
            .chunks_exact(15)
            .map(|row| u16::from_le_bytes([row[0], row[1]]))
            .collect();
        assert_eq!(events, [414, 462, 482, 2449, EVENT]);
        let snapshot = jar_defaults(true, schedule.classic_enabled);
        assert!(snapshot.enabled(EVENT));
        assert!(snapshot.events.iter().all(|e| !e.enabled || e.id == EVENT));
        assert!(!crate::activity_control::ActivitySnapshot::initial().enabled(EVENT));
    }

    #[test]
    fn starter86_k_jar_sixty_consumables_single_and_ten() {
        struct First;
        impl LootRandom for First {
            fn draw(&mut self, _: DrawKind, _: i64, _: i64) -> Result<i64, StoreError> {
                Ok(0)
            }
        }
        let row = CharacterRecord {
            id: 1,
            account_id: "jar".into(),
            slot: 0,
            favorite_slot: 0,
            name: "jar".into(),
            level: 1,
            job: 0,
            state_json: serde_json::json!({"inventory":[[65,JAR,60]]}).to_string(),
            other: Default::default(),
        };
        let mut body = [0u8; 20];
        body[14..16].copy_from_slice(&65u16.to_le_bytes());
        body[16..20].copy_from_slice(&(JAR as u32).to_le_bytes());
        for (mode, count) in [(0, 1), (1, 10)] {
            body[13] = mode;
            let request = classic_jar::read(&body).unwrap();
            assert_eq!(request.count(), count);
            let paid = classic_jar::debit(&row, request, 1).unwrap().unwrap();
            let draws = classic_jar::roll_with_random(count, &mut First).unwrap();
            let rewards = classic_jar::distribute(&paid, &draws, 1).unwrap();
            assert_eq!(rewards.bag_rewards, count * 2);
            let state = rewards.character.state().unwrap();
            let bag = crate::period_inventory::effective_inventory(&state, 1);
            assert!(bag.contains(&(65, JAR, 60 - count as i64)));
            assert!(bag.iter().all(|i| matches!(i.1, JAR | 490711018 | 44)));
            assert_eq!(classic_jar::reply(mode, &draws).unwrap().len(), 176);
        }
        body[14..16].copy_from_slice(&121u16.to_le_bytes());
        assert!(
            classic_jar::debit(&row, classic_jar::read(&body).unwrap(), 1)
                .unwrap()
                .is_none()
        );
    }
}
