//! C1956 invokes the original three separate persistence stages. Publication
//! adopts only the successful current role; sibling roster tokens stay old.
use super::*;
use crate::classic_jar::session::{self as classic, Callbacks, Context, Stage, State};
use std::cell::RefCell;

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
                None => Ok(crate::activity_control::ActivitySnapshot::initial()),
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
