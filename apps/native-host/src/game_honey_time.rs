//! Current-owner HoneyTime sampling and short progress window. No claims.
use super::{Services, Session, current_town_owner, db, send};
use crate::{honey_time::Book, journey::NativeJourneyCatalog, online_delivery::SharedWriter};
use std::io;

const EVENT: u32 = 313;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Sample {
    account: String,
    character: u16,
    revision: i64,
    tick: i64,
    at: i64,
}

#[derive(Default)]
pub(super) struct State {
    sample: Option<Sample>,
    shown_character: Option<u16>,
    shown_day: Option<i32>,
    due: Option<u64>,
}

impl State {
    pub(super) fn reset(&mut self) {
        self.sample = None;
        self.shown_character = None;
        self.shown_day = None;
        self.due = None;
    }
}

fn current(session: &Session, services: &Services) -> io::Result<bool> {
    if !services.journey_schedule.current().honey_enabled
        || !matches!(
            session.room_runtime.phase.as_str(),
            "Town" | "Dungeon" | "DungeonSelect"
        )
        || !current_town_owner(session, services)?
    {
        return Ok(false);
    }
    let row = session.selected.as_ref().expect("current owner");
    let binding = session.endpoint.binding().map_err(db)?;
    Ok(binding
        .is_some_and(|binding| binding.character == row.id && binding.account == row.account_id)
        && services
            .peer_endpoints
            .lock()
            .map_err(|_| io::Error::other("peer registry lock"))?
            .get(&session.peer)
            .is_some_and(|endpoint| std::sync::Arc::ptr_eq(endpoint, &session.endpoint)))
}

pub(super) fn record(
    session: &mut Session,
    services: &Services,
    now: u64,
    leaving: bool,
    flush: bool,
) -> io::Result<()> {
    if !current(session, services)? {
        session.honey.reset();
        return Ok(());
    }
    let row = session.selected.as_ref().expect("current owner");
    let schedule = services.journey_schedule.current();
    let next = Sample {
        account: row.account_id.clone(),
        character: row.id,
        revision: schedule.revision,
        tick: services.clock.monotonic_millis()?,
        at: i64::try_from(now).map_err(io::Error::other)?,
    };
    let Some(prior) = session.honey.sample.clone() else {
        session.honey.sample = (!leaving).then_some(next);
        return Ok(());
    };
    if prior.account != next.account
        || prior.character != next.character
        || prior.revision != next.revision
        || next.tick < prior.tick
        || next.at < prior.at
    {
        session.honey.sample = (!leaving).then_some(next);
        return Ok(());
    }
    if next.tick == prior.tick
        || next.at == prior.at
        || !leaving && !flush && next.tick - prior.tick < 60_000
    {
        if leaving {
            session.honey.sample = None;
        }
        return Ok(());
    }
    let from = prior.at.max(next.at - (next.tick - prior.tick));
    let snapshot = services.store.account_snapshot(&next.account).map_err(db)?;
    let mut cache = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    crate::ordinary3_session::initialize_shared_auction_cache(
        &services.store,
        &snapshot,
        &mut cache,
    )
    .map_err(db)?;
    let cached = cache
        .as_ref()
        .ok_or_else(|| io::Error::other("missing auction cache"))?;
    let catalog = NativeJourneyCatalog::pinned().map_err(db)?;
    let mut document = catalog.document(cached.document.as_ref()).map_err(db)?;
    if document
        .get("Pending")
        .is_some_and(|value| !value.is_null())
    {
        return Ok(());
    }
    let mut festival = catalog.festival(&document, &next.account).map_err(db)?;
    let book = Book::read(
        festival
            .get("HoneyTime")
            .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?,
    )
    .map_err(db)?;
    let credited = book.credit(from, next.at).map_err(db)?;
    festival["HoneyTime"] = serde_json::to_value(credited).map_err(io::Error::other)?;
    document["Festivals"][&next.account] = festival;
    if !current(session, services)?
        || services.journey_schedule.current().revision != next.revision
        || session.honey.sample.as_ref() != Some(&prior)
    {
        return Ok(());
    }
    if let Ok(saved) = services.store.commit_auction_document(cached, document) {
        *cache = Some(saved);
        session.honey.sample = (!leaving).then_some(next);
    }
    // Source does not advance the volatile sample when the shared document
    // save fails. Never manufacture elapsed or clear persisted evidence.
    Ok(())
}

fn read_book(session: &Session, services: &Services, now: u64) -> io::Result<Option<Book>> {
    if !current(session, services)? {
        return Ok(None);
    }
    let row = session.selected.as_ref().expect("current owner");
    let snapshot = services
        .store
        .account_snapshot(&row.account_id)
        .map_err(db)?;
    let mut cache = services
        .auction
        .lock()
        .map_err(|_| io::Error::other("shared auction cache"))?;
    crate::ordinary3_session::initialize_shared_auction_cache(
        &services.store,
        &snapshot,
        &mut cache,
    )
    .map_err(db)?;
    let cached = cache
        .as_ref()
        .ok_or_else(|| io::Error::other("missing auction cache"))?;
    let catalog = NativeJourneyCatalog::pinned().map_err(db)?;
    let document = catalog.document(cached.document.as_ref()).map_err(db)?;
    let festival = catalog.festival(&document, &row.account_id).map_err(db)?;
    let book = Book::read(
        festival
            .get("HoneyTime")
            .ok_or_else(|| db(crate::store::StoreError::InvalidRecord))?,
    )
    .map_err(db)?;
    Ok(Some(
        book.project(i64::try_from(now).map_err(io::Error::other)?)
            .map_err(db)?,
    ))
}

fn publish_book(
    writer: &mut SharedWriter,
    session: &mut Session,
    book: &Book,
    now: u64,
    ready: bool,
) -> io::Result<bool> {
    let Some(body) = book.short_body() else {
        // Real earned time is retained. The unverified high-tier window and
        // all claims stay closed; never display the old tier as zero.
        session.honey.shown_character = session.selected.as_ref().map(|row| row.id);
        session.honey.shown_day = Some(book.day);
        session.honey.due = None;
        return Ok(false);
    };
    let character = session.selected.as_ref().expect("current owner").id;
    let first = ready
        || session.honey.shown_character != Some(character)
        || session.honey.shown_day.is_some_and(|day| day < book.day);
    send(writer, 0, 1198, &body)?;
    if first {
        // Deliberate bounded difference from source reward-promising text.
        let text = crate::town_entry::activity_body(
            "累积在线得好礼 · 当前仅开放在线记录与短时进度窗口，奖励领取未开放。",
            false,
        )
        .map_err(db)?;
        send(writer, 0, 488, &text)?;
    }
    session.honey.shown_character = Some(character);
    session.honey.shown_day = Some(book.day);
    session.honey.due = book.next_due(now);
    Ok(true)
}

pub(super) fn publish(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    now: u64,
    ready: bool,
) -> io::Result<()> {
    if !current(session, services)? {
        return Ok(());
    }
    let ready = ready
        || (!session.entry_quest_pending
            && session.room_runtime.phase == "Town"
            && session.honey.shown_character != session.selected.as_ref().map(|row| row.id));
    if !ready && session.honey.due.is_none_or(|due| now < due) {
        return Ok(());
    }
    record(session, services, now, false, ready)?;
    if let Some(book) = read_book(session, services, now)? {
        publish_book(writer, session, &book, now, ready)?;
    }
    Ok(())
}

fn reply(writer: &mut SharedWriter, ok: bool) -> io::Result<()> {
    let mut body = vec![0; if ok { 45 } else { 47 }];
    if ok {
        body[0] = 1;
        body[1..5].copy_from_slice(&EVENT.to_le_bytes());
    } else {
        body[1..3].copy_from_slice(&19u16.to_le_bytes());
        body[3..7].copy_from_slice(&EVENT.to_le_bytes());
    }
    send(writer, 1, 680, &body)
}

pub(super) fn handle(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    if opcode != 680
        || body.get(..4).is_none_or(|raw| raw != EVENT.to_le_bytes())
        || !services.journey_schedule.current().honey_enabled
    {
        return Ok(false);
    }
    // Only the source read-window action. The known claim groups and any
    // other malformed or unsupported operation cannot change the ledger.
    if body.len() != 8 || body[4..].iter().any(|&byte| byte != 0) || !current(session, services)? {
        reply(writer, false)?;
        return Ok(true);
    }
    record(session, services, now, false, true)?;
    let book = read_book(session, services, now)?;
    if let Some(book) = book.filter(Book::short_window) {
        reply(writer, true)?;
        publish_book(writer, session, &book, now, false)?;
    } else {
        reply(writer, false)?;
    }
    Ok(true)
}
