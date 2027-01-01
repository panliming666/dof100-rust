//! fd72 first HoneyTime daily slot, proven by the actual original >=30min
//! current-owner natural online run (#600). No external clock or client
//! elapsed, no persisted positive fixture, no offline/second tier/period
//! reward or generic mail writer. Still detached from live dispatch.
use crate::{
    activity_control::ActivitySnapshot,
    auth_http::HostClock,
    journey::NativeJourneyCatalog,
    mailbox,
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const EVENT: u32 = 313;
const STEP: i64 = 1_800_000;
const ITEM: u32 = 490021322;
const ITEM_NAME: &str = "[期限]时间引导石礼盒 (20~100个)";
const SENDER: &str = "累积在线得好礼";
const TITLE: &str = "在线 30 分钟";
const EXPIRE: i64 = 30 * 86_400;
const DAY_MS: i64 = 86_400_000;
const MAX_MS: i64 = 253_402_300_799_999;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn day(ms: i64) -> Result<i32, StoreError> {
    if !(1..=MAX_MS).contains(&ms) {
        return Err(invalid());
    }
    crate::journey::service_day(ms / 1000)
}

/// Dedicated typed source event profile for this exact natural-first route.
/// Future JourneySchedule integration must carry this marker without
/// changing generic activity visibility or other enablement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HoneyProfileKind {
    #[default]
    Unsupported,
    Closed,
    Active,
}
impl HoneyProfileKind {
    pub(crate) fn from_snapshot(raw: &ActivitySnapshot) -> Self {
        let Some(entry) = raw.events.iter().find(|e| e.id == EVENT as u16) else {
            return Self::Unsupported;
        };
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != EVENT as u16)
        {
            return Self::Unsupported;
        }
        match (raw.master_enabled, entry.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::Active,
            _ => Self::Unsupported,
        }
    }
}

/// Validated exclusive source config plus actual host observation generation.
/// It is not a generic activity enablement or a persisted reward credential.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct HoneyProfile {
    raw: ActivitySnapshot,
    generation: u64,
}
impl HoneyProfile {
    pub(crate) fn checked(
        raw: &ActivitySnapshot,
        generation: u64,
    ) -> Result<Option<Self>, StoreError> {
        let text = serde_json::to_string(raw).map_err(|_| invalid())?;
        if ActivitySnapshot::parse(&text).ok().as_ref() != Some(raw)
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
        Ok(Some(Self {
            raw: raw.clone(),
            generation,
        }))
    }
}

/// Actual current own ready ordinary Town role; the live wrapper must
/// independently establish current endpoint/owner/profile before invoking.
pub(crate) struct HoneyScope<'a> {
    snapshot: &'a NativeAccountSnapshot,
    row: &'a CharacterRecord,
}
impl<'a> HoneyScope<'a> {
    pub(crate) fn checked(
        snapshot: &'a NativeAccountSnapshot,
        row: &'a CharacterRecord,
        all_roles: &[CharacterRecord],
        actual_ready_current_owner_town: bool,
    ) -> Result<Option<Self>, StoreError> {
        if !actual_ready_current_owner_town
            || snapshot.revision < 0
            || snapshot.account.id.is_empty()
            || snapshot.account.id != row.account_id
            || snapshot.characters.len() != 1
            || all_roles != snapshot.characters.as_slice()
            || snapshot.characters[0].id != row.id
            || row.id == 0
            || row.slot != 0
            || row.job != 2
            || row.level != 1
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Ok(None);
        }
        let physical = &snapshot.characters[0];
        if physical != row
            && crate::selection_switch::source_selected_runtime(snapshot, physical)? != *row
        {
            return Ok(None);
        }
        Ok(Some(Self { snapshot, row }))
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Book {
    through: i64,
    day: i32,
    elapsed: i64,
    daily_taken: i32,
    days: i32,
    period_taken: i32,
    daily_recipients: Option<[u16; 4]>,
    period_recipients: Option<[u16; 4]>,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            through: 0,
            day: -1,
            elapsed: 0,
            daily_taken: 0,
            days: 0,
            period_taken: 0,
            daily_recipients: None,
            period_recipients: None,
        }
    }
}
impl Book {
    fn read(raw: &Value, role: u16, now: i64) -> Result<Self, StoreError> {
        let current_day = day(now)?;
        let book: Self = serde_json::from_value(raw.clone()).map_err(|_| invalid())?;
        if book == Self::default() {
            return Ok(book);
        }
        // Source resets at China 06:00 (UTC 22:00). The verified scope
        // intentionally ends before the next day or second daily threshold.
        let elapsed_since_boundary = book
            .through
            .checked_add(7_200_000)
            .ok_or_else(invalid)?
            .rem_euclid(DAY_MS);
        if book.day != current_day
            || book.through <= 0
            || book.through > now
            || day(book.through)? != book.day
            || !(1..2 * STEP).contains(&book.elapsed)
            || book.elapsed > elapsed_since_boundary
            || book.days != 0
            || book.period_taken != 0
            || book.period_recipients.is_some()
            || !(book.daily_taken == 0 && book.daily_recipients.is_none()
                || book.daily_taken == 1
                    && book.elapsed >= STEP
                    && book.daily_recipients == Some([role, 0, 0, 0]))
        {
            return Err(invalid());
        }
        Ok(book)
    }
    fn panel(&self) -> Vec<u8> {
        let mut bytes = vec![0; 52];
        bytes[..4].copy_from_slice(&((self.elapsed / 1000) as i32).to_le_bytes());
        bytes[5..9].copy_from_slice(&self.daily_taken.to_le_bytes());
        bytes[9..13].copy_from_slice(&self.days.to_le_bytes());
        bytes[14..18].copy_from_slice(&self.period_taken.to_le_bytes());
        bytes
    }
}

fn gift_mail(row: &CharacterRecord, created: i64) -> Result<Value, StoreError> {
    let expires = created.checked_add(EXPIRE).ok_or_else(invalid)?;
    let mut raw = [0; 153];
    raw[2..6].copy_from_slice(&ITEM.to_le_bytes());
    raw[6..10].copy_from_slice(&1u32.to_le_bytes());
    raw[11..13].copy_from_slice(&45u16.to_le_bytes());
    Ok(json!({
        "Id":1,"ToCharId":row.id,"ToAccount":row.account_id,
        "Sender":SENDER,"Title":TITLE,
        "Body":format!("{TITLE}奖励已寄出，附件为{ITEM_NAME} ×1。"),
        "Gold":0,"Cera":0,
        "Items":[{"RawItem":STANDARD.encode(raw),"Transfer":null,"ItemId":ITEM,"Count":1,"Claimed":false}],
        "OnlineProof":{"Event":EVENT,"MailId":1,"Created":created,"Character":row.id,"Account":row.account_id,"Item":ITEM,"Quantity":1},
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false
    }))
}

struct Image {
    doc: Value,
    festival: Value,
    book: Book,
}
fn image(
    scope: &HoneyScope<'_>,
    expected: &JourneyDocument,
    now: i64,
) -> Result<Image, StoreError> {
    if expected.revision < 0 || (expected.revision == 0) != expected.document.is_none() {
        return Err(invalid());
    }
    let catalog = NativeJourneyCatalog::pinned()?;
    let default = catalog.document(None)?;
    let doc = catalog.document(expected.document.as_ref())?;
    if expected.document.as_ref().is_some_and(|raw| *raw != doc) {
        return Err(invalid());
    }
    let festival = catalog.festival(&doc, &scope.row.account_id)?;
    let saved = doc["Festivals"].get(&scope.row.account_id);
    if saved.is_some_and(|raw| *raw != festival) {
        return Err(invalid());
    }
    let book = Book::read(
        festival.get("HoneyTime").ok_or_else(invalid)?,
        scope.row.id,
        now,
    )?;
    let mut exact_festival = catalog.festival(&default, &scope.row.account_id)?;
    exact_festival["HoneyTime"] = serde_json::to_value(&book).map_err(|_| invalid())?;
    if festival != exact_festival {
        return Err(invalid());
    }
    // Only the actual source default auction shape and this exact own
    // account's canonical book + first source mail are admitted.
    let mut exact = default;
    if saved.is_some() {
        exact["Festivals"][&scope.row.account_id] = festival.clone();
    }
    if book.daily_taken == 1 {
        let mails = doc["Mails"].as_array().ok_or_else(invalid)?;
        let [mail] = mails.as_slice() else {
            return Err(invalid());
        };
        let created = mail
            .get("CreatedAt")
            .and_then(Value::as_i64)
            .ok_or_else(invalid)?;
        let ms = created.checked_mul(1000).ok_or_else(invalid)?;
        if created <= 0 || created > now / 1000 || day(ms)? != book.day {
            return Err(invalid());
        }
        exact["NextId"] = json!(2);
        exact["Mails"] = json!([gift_mail(scope.row, created)?]);
    }
    if doc != exact {
        return Err(invalid());
    }
    Ok(Image {
        doc,
        festival,
        book,
    })
}

#[derive(Clone, PartialEq, Eq)]
struct Observation {
    role: u16,
    owner: String,
    profile: HoneyProfile,
    day: i32,
    at: i64,
    tick: i64,
}
impl Observation {
    fn actual(
        scope: &HoneyScope<'_>,
        profile: &HoneyProfile,
        clock: &dyn HostClock,
    ) -> Result<Self, StoreError> {
        // Source reads wall and monotonic; only the actual host-owned clock
        // feeds this constructor. No request includes any elapsed/timestamp.
        let at =
            i64::try_from(clock.unix_millis().map_err(|_| invalid())?).map_err(|_| invalid())?;
        let tick = clock.monotonic_millis().map_err(|_| invalid())?;
        if tick < 0 {
            return Err(invalid());
        }
        Ok(Self {
            role: scope.row.id,
            owner: scope.row.account_id.clone(),
            profile: profile.clone(),
            day: day(at)?,
            at,
            tick,
        })
    }
    fn same_segment(&self, next: &Self) -> bool {
        self.role == next.role
            && self.owner == next.owner
            && self.profile == next.profile
            && self.day == next.day
            && next.at >= self.at
            && next.tick >= self.tick
    }
    fn credited_from(&self, next: &Self, through: i64) -> Result<i64, StoreError> {
        if !self.same_segment(next) {
            return Err(invalid());
        }
        let ticks = next.tick.checked_sub(self.tick).ok_or_else(invalid)?;
        Ok(through.max(self.at.max(next.at.checked_sub(ticks).ok_or_else(invalid)?)))
    }
}

#[derive(Clone, PartialEq, Eq)]
struct EarnedProof {
    revision: i64,
    elapsed: i64,
    through: i64,
}
impl EarnedProof {
    fn matches(&self, expected: &JourneyDocument, book: &Book) -> bool {
        self.revision == expected.revision
            && self.elapsed == book.elapsed
            && self.through == book.through
    }
}
#[derive(Clone, PartialEq, Eq)]
struct Sample {
    observation: Observation,
    // Only minted from an actually empty original own book and advanced
    // by successful durable real-time credits in this uninterrupted current
    // owner/profile/day segment. A previously persisted positive timer can
    // never be treated as fresh earned proof by a reauth.
    proof: Option<EarnedProof>,
    // A retained partial segment can only carry timing, never claim proof.
    resume: Option<ResumeProof>,
}
#[derive(Clone, PartialEq, Eq)]
struct ResumeProof(EarnedProof);
#[derive(Default)]
pub(crate) struct HoneyClock {
    prior: Option<Sample>,
}
impl HoneyClock {
    pub(crate) fn clear(&mut self) {
        self.prior = None;
    }
    pub(crate) fn begin_partial_resume(
        &mut self,
        scope: &HoneyScope<'_>,
        profile: &HoneyProfile,
        clock: &dyn HostClock,
        expected: &JourneyDocument,
    ) -> Result<bool, StoreError> {
        let observed = Observation::actual(scope, profile, clock)?;
        self.begin_partial_observed(scope, observed, expected)
    }
    fn begin_partial_observed(
        &mut self,
        scope: &HoneyScope<'_>,
        observed: Observation,
        expected: &JourneyDocument,
    ) -> Result<bool, StoreError> {
        self.clear();
        let book = image(scope, expected, observed.at)?.book;
        if expected.revision <= 0
            || book.daily_taken != 0
            || !(1..STEP).contains(&book.elapsed)
            || !within_first_window(&book, observed.at)?
        {
            return Ok(false);
        }
        self.prior = Some(Sample {
            observation: observed,
            proof: None,
            resume: Some(ResumeProof(EarnedProof {
                revision: expected.revision,
                elapsed: book.elapsed,
                through: book.through,
            })),
        });
        Ok(true)
    }
    fn partial_matches(
        &self,
        expected: &JourneyDocument,
        book: &Book,
        observed: &Observation,
    ) -> bool {
        book.daily_taken == 0
            && (1..STEP).contains(&book.elapsed)
            && self.prior.as_ref().is_some_and(|sample| {
                sample.proof.is_none()
                    && sample.observation.same_segment(observed)
                    && sample
                        .resume
                        .as_ref()
                        .is_some_and(|p| p.0.matches(expected, book))
            })
    }
    pub(crate) fn prepare_partial_credit(
        &mut self,
        scope: &HoneyScope<'_>,
        profile: &HoneyProfile,
        clock: &dyn HostClock,
        expected: &JourneyDocument,
        leaving: bool,
        flush: bool,
    ) -> Result<Option<HoneyCredit>, StoreError> {
        let observed = Observation::actual(scope, profile, clock)?;
        let book = image(scope, expected, observed.at)?.book;
        if !self.partial_matches(expected, &book, &observed)
            || !within_first_window(&book, observed.at)?
        {
            self.clear();
            return Ok(None);
        }
        self.prepare_observed(scope, observed, expected, leaving, flush)
    }
    pub(crate) fn prepare_credit(
        &mut self,
        scope: &HoneyScope<'_>,
        profile: &HoneyProfile,
        clock: &dyn HostClock,
        expected: &JourneyDocument,
        leaving: bool,
        flush: bool,
    ) -> Result<Option<HoneyCredit>, StoreError> {
        if self
            .prior
            .as_ref()
            .is_some_and(|sample| sample.resume.is_some())
        {
            self.clear();
            return Ok(None);
        }
        self.prepare_observed(
            scope,
            Observation::actual(scope, profile, clock)?,
            expected,
            leaving,
            flush,
        )
    }
    fn prepare_observed(
        &mut self,
        scope: &HoneyScope<'_>,
        next: Observation,
        expected: &JourneyDocument,
        leaving: bool,
        flush: bool,
    ) -> Result<Option<HoneyCredit>, StoreError> {
        let mut image = image(scope, expected, next.at)?;
        if image.book.daily_taken == 1 {
            // This source-proven scope stops earning at the first actual
            // receipt even if a future caller forgets its claimed-only mode.
            self.clear();
            return Ok(None);
        }
        let Some(prior) = self
            .prior
            .clone()
            .filter(|p| p.observation.same_segment(&next))
        else {
            let proof = (image.book == Book::default()).then_some(EarnedProof {
                revision: expected.revision,
                elapsed: 0,
                through: 0,
            });
            self.prior = (!leaving).then_some(Sample {
                observation: next,
                proof,
                resume: None,
            });
            return Ok(None);
        };
        let delta_tick = next.tick - prior.observation.tick;
        if next.at == prior.observation.at
            || delta_tick == 0
            || (!leaving && !flush && delta_tick < 60_000)
        {
            if leaving {
                self.clear();
            }
            return Ok(None);
        }
        let proof = prior
            .proof
            .as_ref()
            .filter(|p| p.matches(expected, &image.book));
        // This exact first daily claim only earns from the actual empty own
        // source book for the same uninterrupted current session. An older
        // partial unclaimed book can be read, not converted into a new grant.
        let resume = prior
            .resume
            .as_ref()
            .filter(|p| p.0.matches(expected, &image.book));
        if image.book.daily_taken == 0 && proof.is_none() && resume.is_none() {
            self.clear();
            return Ok(None);
        }
        let first = prior.observation.credited_from(&next, image.book.through)?;
        if first >= next.at {
            if leaving {
                self.clear();
            }
            return Ok(None);
        }
        if day(first)? != next.day {
            self.clear();
            return Ok(None);
        }
        let elapsed = image
            .book
            .elapsed
            .checked_add(next.at - first)
            .ok_or_else(invalid)?;
        if elapsed >= 2 * STEP || resume.is_some() && elapsed >= STEP {
            // Next daily tier, full-day/period and crossing day are held.
            self.clear();
            return Ok(None);
        }
        image.book.day = next.day;
        image.book.through = next.at;
        image.book.elapsed = elapsed;
        image.festival["HoneyTime"] = serde_json::to_value(&image.book).map_err(|_| invalid())?;
        image.doc["Festivals"][&scope.row.account_id] = image.festival;
        let next_revision = expected.revision.checked_add(1).ok_or_else(invalid)?;
        let next_proof = proof.map(|_| EarnedProof {
            revision: next_revision,
            elapsed,
            through: next.at,
        });
        let next_resume = resume.map(|_| {
            ResumeProof(EarnedProof {
                revision: next_revision,
                elapsed,
                through: next.at,
            })
        });
        let advance = HoneyAdvance {
            prior,
            next: (!leaving).then_some(Sample {
                observation: next,
                proof: next_proof,
                resume: next_resume,
            }),
        };
        Ok(Some(HoneyCredit {
            write: HoneyWrite {
                snapshot: scope.snapshot.clone(),
                expected: expected.clone(),
                next: image.doc,
            },
            advance,
        }))
    }
    /// Advance only after the store's actual opaque document commit. A
    /// definite failed save retains the old sample per Source; an uncertain
    /// commit must terminate the caller/clear rather than guess success.
    pub(crate) fn accept(
        &mut self,
        committed: HoneyCommittedCredit,
    ) -> Result<JourneyDocument, StoreError> {
        if self.prior.as_ref() != Some(&committed.advance.prior) {
            self.clear();
            return Err(StoreError::RevisionConflict);
        }
        if committed.advance.next.as_ref().is_some_and(|s| {
            s.proof
                .as_ref()
                .is_some_and(|p| p.revision != committed.document.revision)
                || s.resume
                    .as_ref()
                    .is_some_and(|p| p.0.revision != committed.document.revision)
        }) {
            self.clear();
            return Err(StoreError::RevisionConflict);
        }
        self.prior = committed.advance.next;
        Ok(committed.document)
    }
    fn earned(
        &self,
        scope: &HoneyScope<'_>,
        profile: &HoneyProfile,
        current: &Observation,
        expected: &JourneyDocument,
        book: &Book,
    ) -> bool {
        self.prior.as_ref().is_some_and(|s| {
            s.observation.owner == scope.row.account_id
                && s.observation.role == scope.row.id
                && s.observation.profile == *profile
                && s.observation.same_segment(current)
                && s.proof
                    .as_ref()
                    .is_some_and(|p| p.matches(expected, book) && p.elapsed >= STEP)
        })
    }
}
pub(crate) struct HoneyAdvance {
    prior: Sample,
    next: Option<Sample>,
}
pub(crate) struct HoneyCredit {
    write: HoneyWrite,
    advance: HoneyAdvance,
}
impl HoneyCredit {
    pub(crate) fn into_parts(self) -> (HoneyWrite, HoneyAdvance) {
        (self.write, self.advance)
    }
}
pub(crate) struct HoneyCommittedCredit {
    document: JourneyDocument,
    advance: HoneyAdvance,
}
impl HoneyCommittedCredit {
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.document
    }
    pub(crate) fn committed(document: JourneyDocument, advance: HoneyAdvance) -> Self {
        Self { document, advance }
    }
}

pub(crate) struct HoneyWrite {
    snapshot: NativeAccountSnapshot,
    expected: JourneyDocument,
    next: Value,
}
pub(crate) struct HoneyParts {
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) expected: JourneyDocument,
    pub(crate) next: Value,
}
impl HoneyWrite {
    pub(crate) fn preview_document(&self) -> Result<JourneyDocument, StoreError> {
        let revision = self
            .expected
            .revision
            .checked_add(1)
            .filter(|n| *n > 0)
            .ok_or_else(invalid)?;
        Ok(JourneyDocument {
            revision,
            document: Some(self.next.clone()),
        })
    }
    pub(crate) fn into_parts(self) -> HoneyParts {
        HoneyParts {
            snapshot: self.snapshot,
            expected: self.expected,
            next: self.next,
        }
    }
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(text: &str) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(vec![
        packet(0, 488, activity_body(text, false)?),
        packet(0, 488, activity_body(text, true)?),
    ])
}
fn ack(success: bool) -> EntryPacket {
    let mut body = vec![0; if success { 45 } else { 7 }];
    body[0] = u8::from(success);
    let at = if success {
        1
    } else {
        body[1..3].copy_from_slice(&19u16.to_le_bytes());
        3
    };
    body[at..at + 4].copy_from_slice(&EVENT.to_le_bytes());
    packet(1, 680, body)
}
fn failure(book: &Book, why: &str) -> Result<Vec<EntryPacket>, StoreError> {
    let mut out = vec![ack(false)];
    out.extend(feedback(why)?);
    out.push(packet(0, 1294, book.panel()));
    Ok(out)
}

/// Exact source-tested direct C680 forms only; no period, higher positive
/// tier or arbitrary request becomes a new activity route.
pub(crate) fn exact_request(body: &[u8]) -> bool {
    body.get(..4) == Some(&EVENT.to_le_bytes())
        && ((body.len() == 8 && body[4..] == [0; 4])
            || (body.len() == 12
                && body[4..8] == 1u32.to_le_bytes()
                && matches!(body[8..], [0, 0, 0, 0] | [1, 0, 0, 0])))
}

/// Already claimed canonical current own book+mail, read-only. It never
/// creates earned-time proof; a fresh active selection can only use this
/// explicitly verified existing receipt for read/duplicate refusal.
fn within_first_window(book: &Book, now: i64) -> Result<bool, StoreError> {
    if *book == Book::default() {
        return Ok(true);
    }
    // An upper bound on possible subsequent real elapsed, independent of
    // offline time or another role. If the second threshold may be reached,
    // our deliberately first-only projection must stop, not deny it falsely.
    let since = now
        .checked_sub(book.through)
        .filter(|n| *n >= 0)
        .ok_or_else(invalid)?;
    Ok(book.elapsed.checked_add(since).ok_or_else(invalid)? < 2 * STEP)
}

pub(crate) fn already_claimed(
    scope: &HoneyScope<'_>,
    expected: &JourneyDocument,
    clock: &dyn HostClock,
) -> Result<bool, StoreError> {
    let now = i64::try_from(clock.unix_millis().map_err(|_| invalid())?).map_err(|_| invalid())?;
    let book = image(scope, expected, now)?.book;
    Ok(book.daily_taken == 1 && within_first_window(&book, now)?)
}

/// Current uninterrupted actual unclaimed source sample (even before
/// 30 minutes) only. No display/early denial is derived from a stale,
/// nondefault imported timer, or the closed/exhausted second-tier window.
pub(crate) fn verified_current_window(
    scope: &HoneyScope<'_>,
    profile: &HoneyProfile,
    clock: &dyn HostClock,
    expected: &JourneyDocument,
    history: &HoneyClock,
) -> Result<bool, StoreError> {
    let observed = Observation::actual(scope, profile, clock)?;
    let book = image(scope, expected, observed.at)?.book;
    Ok(book.daily_taken == 0
        && within_first_window(&book, observed.at)?
        && history.prior.as_ref().is_some_and(|s| {
            s.observation.same_segment(&observed)
                && s.proof.as_ref().is_some_and(|p| p.matches(expected, &book))
        }))
}

/// Read-only partial window from the real newly observed online segment.
/// The separate resume proof is never consulted by `earned` or a claim.
pub(crate) fn verified_partial_window(
    scope: &HoneyScope<'_>,
    profile: &HoneyProfile,
    clock: &dyn HostClock,
    expected: &JourneyDocument,
    history: &HoneyClock,
) -> Result<bool, StoreError> {
    let observed = Observation::actual(scope, profile, clock)?;
    let book = image(scope, expected, observed.at)?.book;
    Ok(history.partial_matches(expected, &book, &observed)
        && within_first_window(&book, observed.at)?)
}

pub(crate) struct HoneyClaimPlan {
    pub(crate) write: Option<HoneyWrite>,
    pub(crate) packets: Vec<EntryPacket>,
}
/// Called after the actual source-like flush credit stage for this current
/// owner. A positive response is unusable until this opaque write commits.
pub(crate) fn claim(
    scope: &HoneyScope<'_>,
    profile: &HoneyProfile,
    clock: &dyn HostClock,
    history: &HoneyClock,
    expected: &JourneyDocument,
    body: &[u8],
) -> Result<Option<HoneyClaimPlan>, StoreError> {
    let observed = Observation::actual(scope, profile, clock)?;
    claim_observed(scope, profile, &observed, history, expected, body)
}
fn claim_observed(
    scope: &HoneyScope<'_>,
    profile: &HoneyProfile,
    observed: &Observation,
    history: &HoneyClock,
    expected: &JourneyDocument,
    body: &[u8],
) -> Result<Option<HoneyClaimPlan>, StoreError> {
    if body.get(..4) != Some(&EVENT.to_le_bytes()) {
        return Ok(None);
    }
    let mut image = image(scope, expected, observed.at)?;
    if !within_first_window(&image.book, observed.at)? {
        return Ok(None);
    }
    if body.len() == 8 && body[4..] == [0; 4] {
        return Ok(Some(HoneyClaimPlan {
            write: None,
            packets: vec![ack(true), packet(0, 1294, image.book.panel())],
        }));
    }
    // First daily slot and proven higher-slot denial only. Period and
    // future multi-tier positive semantics remain intentionally held.
    if body.len() != 12 || body[4..8] != 1u32.to_le_bytes() {
        return Ok(None);
    }
    let slot = u32::from_le_bytes(body[8..12].try_into().map_err(|_| invalid())?);
    if slot > 1 {
        return Ok(None);
    }
    let no_write = |why: &str| -> Result<Option<HoneyClaimPlan>, StoreError> {
        Ok(Some(HoneyClaimPlan {
            write: None,
            packets: failure(&image.book, why)?,
        }))
    };
    if slot == 1 {
        return no_write("今日在线未满 60 分钟，请稍后再领。");
    }
    if image.book.daily_taken == 1 {
        return no_write(&format!(
            "这一档在线奖励已领取，请查看「{}」的邮箱。",
            scope.row.name
        ));
    }
    if image.book.elapsed < STEP {
        return no_write("今日在线未满 30 分钟，请稍后再领。");
    }
    if !history.earned(scope, profile, observed, expected, &image.book) {
        // A shaped positive book alone is not actual current earned proof.
        return Ok(None);
    }
    let created = observed.at / 1000;
    image.book.daily_taken = 1;
    image.book.daily_recipients = Some([scope.row.id, 0, 0, 0]);
    image.festival["HoneyTime"] = serde_json::to_value(&image.book).map_err(|_| invalid())?;
    image.doc["Festivals"][&scope.row.account_id] = image.festival;
    image.doc["NextId"] = json!(2);
    image.doc["Mails"] = json!([gift_mail(scope.row, created)?]);
    let unread = mailbox::unread(&image.doc, scope.row, created)?;
    if unread != 1 {
        return Err(invalid());
    }
    // Source FestivalOperation publishes own mail alarm+receipt, then
    // HandleHoney replies and publishes the updated exact timer panel.
    let mut packets = vec![packet(0, 99, unread.to_le_bytes().to_vec())];
    packets.extend(feedback(&format!(
        "{TITLE} · {ITEM_NAME} ×1 已寄到「{}」邮箱",
        scope.row.name
    ))?);
    packets.push(ack(true));
    packets.push(packet(0, 1294, image.book.panel()));
    Ok(Some(HoneyClaimPlan {
        write: Some(HoneyWrite {
            snapshot: scope.snapshot.clone(),
            expected: expected.clone(),
            next: image.doc,
        }),
        packets,
    }))
}
/// A definite unchanged SQL failure only, after future live wrapper checks
/// exact durable image + current physical owner/profile/day. No guessed
/// rollback or second grant on uncertain result.
pub(crate) fn rollback_reply(
    scope: &HoneyScope<'_>,
    expected: &JourneyDocument,
    clock: &dyn HostClock,
) -> Result<Vec<EntryPacket>, StoreError> {
    let now = i64::try_from(clock.unix_millis().map_err(|_| invalid())?).map_err(|_| invalid())?;
    failure(
        &image(scope, expected, now)?.book,
        "未能保存在线奖励，未标记领取，请重试。",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use std::collections::BTreeMap;
    // Pure static arithmetic vectors only. Never used by HostClock, live
    // dispatcher, DB fixture or the actual source/native natural timer test.
    const START: i64 = 1_798_598_400_000;
    fn snapshot() -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 5,
            globals: json!({}),
            account: AccountRecord {
                id: "synthetic-own".into(),
                created: START / 1000,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![CharacterRecord {
                id: 1,
                account_id: "synthetic-own".into(),
                slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 2,
                state_json: json!({"grow_type":1,"inventory":[]}).to_string(),
                favorite_slot: 0,
                other: BTreeMap::new(),
            }],
        }
    }
    fn profile() -> HoneyProfile {
        let raw = ActivitySnapshot::parse(
            &json!({"Revision":1,"MasterEnabled":true,"Events":[
                {"Id":313,"Name":"Honey","Enabled":true},{"Id":2403,"Name":"Dust","Enabled":false}
            ]})
            .to_string(),
        )
        .unwrap();
        HoneyProfile::checked(&raw, 2).unwrap().unwrap()
    }
    fn observation(s: &HoneyScope<'_>, p: &HoneyProfile, at: i64, tick: i64) -> Observation {
        Observation {
            owner: s.row.account_id.clone(),
            role: s.row.id,
            profile: p.clone(),
            day: day(at).unwrap(),
            at,
            tick,
        }
    }
    fn empty() -> JourneyDocument {
        JourneyDocument {
            revision: 0,
            document: None,
        }
    }
    fn first() -> Vec<u8> {
        vec![57, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]
    }
    #[test]
    fn source_interval_bounds_and_no_stale_or_offline_proof() {
        let active = profile();
        assert_eq!(
            HoneyProfileKind::from_snapshot(&active.raw),
            HoneyProfileKind::Active
        );
        let mut closed = active.raw.clone();
        closed.master_enabled = false;
        for event in &mut closed.events {
            event.enabled = false;
        }
        assert_eq!(
            HoneyProfileKind::from_snapshot(&closed),
            HoneyProfileKind::Closed
        );
        let mut mixed = active.raw.clone();
        mixed
            .events
            .iter_mut()
            .find(|e| e.id == 2403)
            .unwrap()
            .enabled = true;
        assert_eq!(
            HoneyProfileKind::from_snapshot(&mixed),
            HoneyProfileKind::Unsupported
        );
        assert!(exact_request(&first()));
        assert!(exact_request(&[57, 1, 0, 0, 0, 0, 0, 0]));
        let mut unsupported = first();
        unsupported[8] = 2;
        assert!(!exact_request(&unsupported));
        unsupported[4] = 2;
        assert!(!exact_request(&unsupported));
        let snap = snapshot();
        let scope = HoneyScope::checked(&snap, &snap.characters[0], &snap.characters, true)
            .unwrap()
            .unwrap();
        let p = profile();
        let prior = observation(&scope, &p, START, 1000);
        let next = observation(&scope, &p, START + 16_000, 6000);
        assert_eq!(prior.credited_from(&next, 0).unwrap(), START + 11_000);
        assert_eq!(
            prior.credited_from(&next, START + 15_000).unwrap(),
            START + 15_000
        );
        let mut changed = p.clone();
        changed.generation += 1;
        assert!(
            prior
                .credited_from(&observation(&scope, &changed, START + 16_000, 6000), 0)
                .is_err()
        );
        let mut c = HoneyClock::default();
        assert!(
            c.prepare_observed(&scope, prior.clone(), &empty(), false, true)
                .unwrap()
                .is_none()
        );
        c.clear();
        assert!(
            c.prepare_observed(&scope, next.clone(), &empty(), false, true)
                .unwrap()
                .is_none()
        );
        // A canonical shaped prior positive timer is readable, not an
        // actual runtime earned proof. No grant can be minted by importing it.
        let catalog = NativeJourneyCatalog::pinned().unwrap();
        let mut doc = catalog.document(None).unwrap();
        let mut f = catalog.festival(&doc, &scope.row.account_id).unwrap();
        let through = START + STEP;
        let book = Book {
            through,
            day: day(through).unwrap(),
            elapsed: STEP,
            ..Book::default()
        };
        assert!(within_first_window(&book, through + STEP - 1).unwrap());
        assert!(!within_first_window(&book, through + STEP).unwrap());
        f["HoneyTime"] = serde_json::to_value(book).unwrap();
        doc["Festivals"][&scope.row.account_id] = f;
        let shaped = JourneyDocument {
            revision: 1,
            document: Some(doc),
        };
        let positive = observation(&scope, &p, through, STEP + 1000);
        assert!(
            claim_observed(&scope, &p, &positive, &c, &shaped, &first())
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn partial_resume_keeps_only_fresh_segment_and_never_claims() {
        let snap = snapshot();
        let scope = HoneyScope::checked(&snap, &snap.characters[0], &snap.characters, true)
            .unwrap()
            .unwrap();
        let p = profile();
        let catalog = NativeJourneyCatalog::pinned().unwrap();
        let mut doc = catalog.document(None).unwrap();
        let mut f = catalog.festival(&doc, &scope.row.account_id).unwrap();
        let through = START + 65_000;
        let book = Book {
            through,
            day: day(through).unwrap(),
            elapsed: 65_000,
            ..Book::default()
        };
        f["HoneyTime"] = serde_json::to_value(&book).unwrap();
        doc["Festivals"][&scope.row.account_id] = f;
        let before = JourneyDocument {
            revision: 1,
            document: Some(doc),
        };
        let resumed = observation(&scope, &p, through + 20_000, 1000);
        let mut c = HoneyClock::default();
        assert!(c.begin_partial_observed(&scope, resumed, &before).unwrap());
        let current = observation(&scope, &p, through + 25_000, 6000);
        assert!(c.partial_matches(&before, &book, &current));
        assert!(!c.earned(&scope, &p, &current, &before, &book));
        let credit = c
            .prepare_observed(&scope, current.clone(), &before, false, true)
            .unwrap()
            .unwrap();
        let (write, advance) = credit.into_parts();
        let parts = write.into_parts();
        assert_eq!(parts.expected, before);
        let next = JourneyDocument {
            revision: 2,
            document: Some(parts.next),
        };
        let saved = c
            .accept(HoneyCommittedCredit::committed(next, advance))
            .unwrap();
        let after = image(&scope, &saved, current.at).unwrap().book;
        assert_eq!(after.elapsed, 70_000);
        assert_eq!(after.through, current.at);
        assert!(c.partial_matches(&saved, &after, &current));
        assert!(!c.earned(&scope, &p, &current, &saved, &after));
        assert!(
            claim_observed(&scope, &p, &current, &c, &saved, &first())
                .unwrap()
                .unwrap()
                .write
                .is_none()
        );
        let mut expected = before.document.unwrap();
        expected["Festivals"][&scope.row.account_id]["HoneyTime"] =
            serde_json::to_value(&after).unwrap();
        assert_eq!(saved.document.as_ref(), Some(&expected));
        let limit = observation(&scope, &p, current.at + STEP, current.tick + STEP);
        assert!(
            c.prepare_observed(&scope, limit, &saved, false, true)
                .unwrap()
                .is_none()
        );
        assert!(c.prior.is_none());
    }
    #[test]
    fn source_panel_truncates_subsecond_display_without_rounding_a_tier() {
        // Detached elapsed scalars only: no clock observation, timer owner,
        // historical document, reward or claim is created by this test.
        for (elapsed, displayed_seconds) in [
            (0, 0i32),
            (1, 0),
            (999, 0),
            (1000, 1),
            (1001, 1),
            (STEP - 1, 1799),
            (STEP, 1800),
            (STEP + 999, 1800),
            (STEP + 1000, 1801),
        ] {
            let book = Book {
                elapsed,
                ..Book::default()
            };
            let mut expected = vec![0; 52];
            expected[..4].copy_from_slice(&displayed_seconds.to_le_bytes());
            assert_eq!(book.panel(), expected);
        }
    }

    #[test]
    fn pure_first_slot_transition_exact_panel_and_duplicate_from_static_vectors() {
        let snap = snapshot();
        let scope = HoneyScope::checked(&snap, &snap.characters[0], &snap.characters, true)
            .unwrap()
            .unwrap();
        let p = profile();
        let mut c = HoneyClock::default();
        let prior = observation(&scope, &p, START, 1000);
        assert!(
            c.prepare_observed(&scope, prior, &empty(), false, true)
                .unwrap()
                .is_none()
        );
        let at = START + STEP;
        let current = observation(&scope, &p, at, STEP + 1000);
        let credit = c
            .prepare_observed(&scope, current.clone(), &empty(), false, true)
            .unwrap()
            .unwrap();
        let (w, advance) = credit.into_parts();
        let parts = w.into_parts();
        assert_eq!(parts.expected, empty());
        assert_eq!(parts.snapshot.characters, snap.characters);
        // Pure simulated commit result solely to verify planner bookkeeping;
        // this never creates a DB record or substitutes for actual 30min CI.
        let persisted = c
            .accept(HoneyCommittedCredit::committed(
                JourneyDocument {
                    revision: 1,
                    document: Some(parts.next),
                },
                advance,
            ))
            .unwrap();
        let plan = claim_observed(&scope, &p, &current, &c, &persisted, &first())
            .unwrap()
            .unwrap();
        let parts = plan.write.unwrap().into_parts();
        assert_eq!(parts.next["Mails"].as_array().unwrap().len(), 1);
        assert_eq!(
            parts.next["Mails"][0],
            gift_mail(scope.row, at / 1000).unwrap()
        );
        assert_eq!(
            parts.next["Festivals"][&scope.row.account_id]["HoneyTime"]["DailyTaken"],
            1
        );
        assert_eq!(
            plan.packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            [(0, 99), (0, 488), (0, 488), (1, 680), (0, 1294)]
        );
        let b = &plan.packets.last().unwrap().body;
        assert_eq!(b.len(), 52);
        assert_eq!(i32::from_le_bytes(b[..4].try_into().unwrap()), 1800);
        assert_eq!(b[5..9], 1i32.to_le_bytes());
        let claimed = JourneyDocument {
            revision: 2,
            document: Some(parts.next),
        };
        let mut fresh = HoneyClock::default();
        assert!(
            fresh
                .prepare_observed(&scope, current.clone(), &claimed, false, true)
                .unwrap()
                .is_none()
        );
        assert!(fresh.prior.is_none());
        let repeated = claim_observed(&scope, &p, &current, &fresh, &claimed, &first())
            .unwrap()
            .unwrap();
        assert!(repeated.write.is_none());
        assert_eq!(repeated.packets[0].body[0], 0);
        assert!(repeated.packets.iter().all(|p| p.opcode != 99));
        let mut higher = first();
        higher[8] = 1;
        let refused = claim_observed(&scope, &p, &current, &fresh, &claimed, &higher)
            .unwrap()
            .unwrap();
        assert!(refused.write.is_none());
        let mut bad = claimed.document.as_ref().unwrap().clone();
        bad["Mails"][0]["OnlineProof"]["Account"] = json!("synthetic-other");
        assert!(
            claim_observed(
                &scope,
                &p,
                &current,
                &fresh,
                &JourneyDocument {
                    revision: 2,
                    document: Some(bad)
                },
                &first()
            )
            .is_err()
        );
        let mut wrong = claimed.document.as_ref().unwrap().clone();
        wrong["Festivals"][&scope.row.account_id]["HoneyTime"]["DailyRecipients"] =
            json!([2, 0, 0, 0]);
        assert!(
            claim_observed(
                &scope,
                &p,
                &current,
                &fresh,
                &JourneyDocument {
                    revision: 2,
                    document: Some(wrong)
                },
                &first()
            )
            .is_err()
        );
        let rollover = observation(&scope, &p, at + 86_400_000, STEP + 86_401_000);
        assert!(claim_observed(&scope, &p, &rollover, &fresh, &claimed, &first()).is_err());
    }
}
