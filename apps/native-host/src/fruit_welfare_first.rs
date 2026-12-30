//! A046 detached actual-clock first natural fruit welfare source model.
//! Original actual #662 fixed fd72 confirmed real C1715 minute accounting,
//! first own unclaimed box and persisted source proof. No direct writer,
//! clock substitution, attachment claim, or generic reward authority.
//! The private bridge establishes genuine successful closed C4+ready,
//! early active observation and actual authenticated current endpoint,
//! exact isolated profile/current day, fresh indexed own physical proof,
//! world/document/own CAS, and confirmed publication only after known commit.
use crate::{
    activity_control::ActivitySnapshot,
    auth_http::HostClock,
    festival::NativeFestivalCatalog,
    journey::service_day,
    journey_schedule::JourneySchedule,
    live_activity_schedule::LiveActivityView,
    mailbox,
    online_delivery::OwnerBinding,
    store::{CharacterRecord, JourneyDocument, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

const EVENT: u16 = 2347;
const ITEM: u32 = 490_008_930;
const STEP: i64 = 1_800_000;
const MINUTE: i64 = 60_000;
const EXPIRE: i64 = 30 * 86_400;
const MAX_SECONDS: i64 = 253_402_271_999;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct FruitProfile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    active: bool,
}
impl FruitProfile {
    /// Complete validated actual parsed raw/live agreement. No separate
    /// 322 or golden dust; no new general activity visibility.
    pub(crate) fn checked(raw: ActivitySnapshot, live: LiveActivityView) -> Option<Self> {
        let text = serde_json::to_string(&raw).ok()?;
        if live.rejected
            || raw.revision != live.schedule.revision
            || JourneySchedule::from_shared_json(&text).ok()? != live.schedule
        {
            return None;
        }
        let event = raw.events.iter().find(|e| e.id == EVENT)?;
        if event.start_utc.is_some()
            || event.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != EVENT)
        {
            return None;
        }
        let active = match (raw.master_enabled, event.enabled) {
            (true, true) => true,
            (false, false) => false,
            _ => return None,
        };
        Some(Self { raw, live, active })
    }
    pub(crate) fn matches_view(&self, live: &LiveActivityView) -> bool {
        &self.live == live
    }
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }
}
fn clean_fruit_bag(row: &CharacterRecord, now: i64) -> Result<bool, StoreError> {
    let state = row.state()?;
    let raw = &state["inventory"];
    let bag = crate::tutorial_flags::inventory(&state, now);
    Ok(state.get("grow_type").and_then(Value::as_u64) == Some(1)
        && (if raw.is_null() {
            bag.is_empty()
        } else {
            raw == &json!(bag)
        })
        && bag.iter().all(|item| {
            !(490_008_888..=490_008_904).contains(&item.1)
                && !(490_008_930..=490_008_933).contains(&item.1)
        }))
}
fn own_row(row: &CharacterRecord, binding: &OwnerBinding, now: i64) -> Result<bool, StoreError> {
    Ok(row.id != 0
        && row.account_id == binding.account
        && row.id == binding.character
        && !row.account_id.is_empty()
        && row.slot == 0
        && row.level == 1
        && row.job == 2
        && clean_fruit_bag(row, now)?)
}
fn day_at_ms(at: i64) -> Result<i32, StoreError> {
    if at < 0 || at / 1000 > MAX_SECONDS {
        return Err(invalid());
    }
    service_day(at / 1000)
}
fn actual_wall(clock: &dyn HostClock) -> Result<i64, StoreError> {
    i64::try_from(clock.unix_millis().map_err(|_| StoreError::Unavailable)?).map_err(|_| invalid())
}
#[derive(Clone, PartialEq, Eq)]
struct Sample {
    owner: OwnerBinding,
    profile: FruitProfile,
    day: i32,
    tick: i64,
    at: i64,
}
impl Sample {
    /// Trusted real host clock only. No packet tick, historical source
    /// timestamp, injected elapsed counter, or persisted sample can enter.
    fn capture(
        binding: &OwnerBinding,
        profile: &FruitProfile,
        clock: &dyn HostClock,
    ) -> Result<Self, StoreError> {
        if !profile.active || binding.account.is_empty() || binding.character == 0 {
            return Err(invalid());
        }
        let at = actual_wall(clock)?;
        let tick = clock
            .monotonic_millis()
            .map_err(|_| StoreError::Unavailable)?;
        let day = day_at_ms(at)?;
        if tick < 0 || day <= 0 {
            return Err(invalid());
        }
        Ok(Self {
            owner: binding.clone(),
            profile: profile.clone(),
            day,
            tick,
            at,
        })
    }
    fn same_scope(&self, other: &Self) -> bool {
        self.owner == other.owner && self.profile == other.profile && self.day == other.day
    }
}
// Pure original same-day PlayTime interval; threshold is source-owned,
// not caller supplied. This helper cannot itself award or commit.
fn source_interval(
    prior_tick: i64,
    prior_at: i64,
    next_tick: i64,
    next_at: i64,
    through: i64,
) -> Option<i64> {
    if prior_tick < 0
        || prior_at < 0
        || through < 0
        || next_tick < prior_tick
        || next_at <= prior_at
    {
        return None;
    }
    let elapsed = next_tick.checked_sub(prior_tick)?;
    if elapsed < MINUTE {
        return None;
    }
    let from = prior_at.max(next_at.checked_sub(elapsed)?);
    let begin = through.max(from);
    next_at.checked_sub(begin).filter(|d| *d > 0)
}
fn default_book() -> Result<Value, StoreError> {
    let b = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    if b["WelfareTime"] != json!({"Through":0,"TotalMs":0,"Day":-1,"TodayMs":0})
        || b["FruitTime03"] != json!({"Day":-1,"Elapsed":0,"Sent":0,"Recipients":null})
    {
        return Err(invalid());
    }
    Ok(b)
}
pub(crate) fn initial_eligible(
    row: &CharacterRecord,
    binding: &OwnerBinding,
    document: &JourneyDocument,
    clock: &dyn HostClock,
) -> Result<bool, StoreError> {
    let at = actual_wall(clock)?;
    Ok(day_at_ms(at)? > 0 && own_row(row, binding, at / 1000)? && start_image(document, row)?)
}
fn start_image(doc: &JourneyDocument, row: &CharacterRecord) -> Result<bool, StoreError> {
    if doc.revision < 0 || (doc.revision == 0) != doc.document.is_none() {
        return Ok(false);
    }
    let base = mailbox::default_document();
    if base["NextId"] != 1 || base["Mails"] != json!([]) || base["Festivals"] != json!({}) {
        return Err(invalid());
    }
    let Some(raw) = doc.document.as_ref() else {
        return Ok(true);
    };
    let mut own = base.clone();
    own["Festivals"][row.account_id.as_str()] = default_book()?;
    Ok(raw == &base || raw == &own)
}
fn fruit_mail(
    row: &CharacterRecord,
    created: i64,
    expiry_base: i64,
    day: i32,
) -> Result<Value, StoreError> {
    if created < 0
        || expiry_base < created
        || service_day(created)? != day
        || service_day(expiry_base)? != day
    {
        return Err(invalid());
    }
    let expires = expiry_base
        .checked_add(EXPIRE)
        .filter(|v| *v <= MAX_SECONDS)
        .ok_or_else(invalid)?;
    let mut raw = [0u8; 153];
    raw[2..6].copy_from_slice(&ITEM.to_le_bytes());
    raw[6..10].copy_from_slice(&1u32.to_le_bytes());
    raw[11..13].copy_from_slice(&45u16.to_le_bytes());
    Ok(json!({
        "FruitBox":ITEM,"OnlineProof":{"Event":EVENT,"MailId":1,"Created":created,
            "Character":row.id,"Account":row.account_id,"Item":ITEM,"Quantity":1},
        "Id":1,"ToCharId":row.id,"ToAccount":row.account_id,"Sender":"卡妮娜","Title":"在线福利 · 30分钟",
        "Body":"消暑果汁机 · 今天已累计在线 30 分钟，附件为突变草莓礼盒 ×1。请收取后在消耗品栏打开。",
        "Gold":0,"Cera":0,"Items":[{"RawItem":STANDARD.encode(raw),"Transfer":null,"ItemId":ITEM,"Count":1,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false
    }))
}
fn exact_progress(
    row: &CharacterRecord,
    day: i32,
    through: i64,
    total: i64,
    mail: Option<Value>,
) -> Result<Value, StoreError> {
    if day <= 0
        || through <= 0
        || day_at_ms(through)? != day
        || total <= 0
        || total >= 2 * STEP
        || ((total >= STEP) != mail.is_some())
    {
        return Err(invalid());
    }
    let mut doc = mailbox::default_document();
    let mut book = default_book()?;
    let sent = total / STEP;
    book["WelfareTime"] = json!({"Through":through,"TotalMs":total,"Day":day,"TodayMs":total});
    book["FruitTime03"] = json!({"Day":day,"Elapsed":total,"Sent":sent,
        "Recipients":if sent==1{json!([row.id,0,0,0])}else{Value::Null}});
    doc["Festivals"][row.account_id.as_str()] = book;
    if let Some(mail) = mail {
        doc["NextId"] = json!(2);
        doc["Mails"] = json!([mail]);
    }
    Ok(doc)
}
#[derive(Default)]
pub(crate) struct FruitTimer {
    first: Option<Sample>,
    prior: Option<Sample>,
    expected: Option<JourneyDocument>,
    total: i64,
}
impl FruitTimer {
    pub(crate) fn retire(&mut self) {
        *self = Self::default();
    }
    pub(crate) fn has_sample(&self) -> bool {
        self.prior.is_some()
    }
    pub(crate) fn is_initial(&self) -> bool {
        self.prior.is_some() && self.total == 0
    }
    pub(crate) fn earned_complete(&self) -> bool {
        self.total >= STEP
    }
    /// Only future real current owner with actual closed-ready -> active
    /// normal C1715 observation may call. Prior physical document must be
    /// exact initial. This pure timer does not authorize any SQL change.
    pub(crate) fn begin(
        &mut self,
        row: &CharacterRecord,
        binding: &OwnerBinding,
        profile: &FruitProfile,
        document: &JourneyDocument,
        clock: &dyn HostClock,
    ) -> Result<bool, StoreError> {
        if self.prior.is_some() || !profile.active || !start_image(document, row)? {
            return Ok(false);
        }
        let first = Sample::capture(binding, profile, clock)?;
        if !own_row(row, binding, first.at / 1000)? {
            return Ok(false);
        }
        self.first = Some(first.clone());
        self.prior = Some(first);
        self.expected = Some(document.clone());
        self.total = 0;
        Ok(true)
    }
    /// No pre-threshold write or sample replacement. Future actual
    /// lifecycle validates source owner/profile/day under existing locks
    /// immediately before/after calling and adopting the known commit.
    pub(crate) fn plan_minute(
        &mut self,
        row: &CharacterRecord,
        binding: &OwnerBinding,
        profile: &FruitProfile,
        document: &JourneyDocument,
        clock: &dyn HostClock,
    ) -> Result<Option<ExpectedFruitMinute>, StoreError> {
        let (Some(first), Some(prior), Some(expected)) = (
            self.first.clone(),
            self.prior.clone(),
            self.expected.clone(),
        ) else {
            return Ok(None);
        };
        if self.total >= STEP {
            return Ok(None);
        }
        if !profile.active || *document != expected {
            self.retire();
            return Ok(None);
        }
        let next = Sample::capture(binding, profile, clock)?;
        if !own_row(row, binding, next.at / 1000)? {
            self.retire();
            return Ok(None);
        }
        if !first.same_scope(&prior)
            || !prior.same_scope(&next)
            || prior.tick < first.tick
            || prior.at < first.at
            || next.tick < prior.tick
            || next.at < prior.at
        {
            // Original resets its sample on backwards time or owner/profile
            // change. This narrower first-only scope conservatively retires
            // completely rather than crediting an interval across it.
            self.retire();
            return Ok(None);
        }
        let through = if self.total == 0 {
            if !start_image(document, row)? {
                self.retire();
                return Ok(None);
            }
            0
        } else {
            if document.document.as_ref()
                != Some(&exact_progress(row, prior.day, prior.at, self.total, None)?)
            {
                self.retire();
                return Ok(None);
            }
            prior.at
        };
        let Some(delta) = source_interval(prior.tick, prior.at, next.tick, next.at, through) else {
            return Ok(None);
        };
        let total = self.total.checked_add(delta).ok_or_else(invalid)?;
        if total < 0
            || total >= 2 * STEP
            || total > next.tick - first.tick
            || total > next.at - first.at
        {
            self.retire();
            return Ok(None);
        }
        let mail = if total >= STEP {
            let created = actual_wall(clock)?;
            let expiry_base = actual_wall(clock)?;
            if created < next.at
                || expiry_base < created
                || day_at_ms(created)? != next.day
                || day_at_ms(expiry_base)? != next.day
            {
                self.retire();
                return Ok(None);
            }
            Some(fruit_mail(
                row,
                created / 1000,
                expiry_base / 1000,
                next.day,
            )?)
        } else {
            None
        };
        let image = exact_progress(row, next.day, next.at, total, mail)?;
        Ok(Some(ExpectedFruitMinute {
            prior,
            next,
            expected,
            image,
            total,
            role: row.id,
            owner: row.account_id.clone(),
        }))
    }
    /// Pure state advance only after future opaque actual known commit:
    /// verify exact returned document and prior sample; never redraw or
    /// advance on failed/unknown SQL outcome.
    pub(crate) fn adopt_known(
        &mut self,
        plan: ExpectedFruitMinute,
        saved: &JourneyDocument,
    ) -> Result<bool, StoreError> {
        let next_rev = plan.expected.revision.checked_add(1).ok_or_else(invalid)?;
        if self.prior.as_ref() != Some(&plan.prior)
            || self.expected.as_ref() != Some(&plan.expected)
            || saved.revision != next_rev
            || saved.document.as_ref() != Some(&plan.image)
        {
            return Ok(false);
        }
        self.total = plan.total;
        self.prior = Some(plan.next);
        self.expected = Some(saved.clone());
        Ok(true)
    }
}
pub(crate) struct ExpectedFruitMinute {
    prior: Sample,
    next: Sample,
    expected: JourneyDocument,
    image: Value,
    total: i64,
    role: u16,
    owner: String,
}
impl ExpectedFruitMinute {
    pub(crate) fn document(&self) -> &Value {
        &self.image
    }
    pub(crate) fn expected(&self) -> &JourneyDocument {
        &self.expected
    }
    pub(crate) fn earned_first(&self) -> bool {
        self.total >= STEP
    }
    /// Recheck real host time under the same current scope before SQL
    /// write and before commit; never permit wall/tick rollback or day change.
    pub(crate) fn clock_not_before_sample(
        &self,
        clock: &dyn HostClock,
    ) -> Result<bool, StoreError> {
        let at = actual_wall(clock)?;
        let tick = clock
            .monotonic_millis()
            .map_err(|_| StoreError::Unavailable)?;
        Ok(at >= self.next.at && tick >= self.next.tick && day_at_ms(at)? == self.next.day)
    }
    /// Fixed expected source N99 + own private feedback, not authority.
    /// Future runtime emits only after exact known committed image and
    /// actual current endpoint/profile/day check. C1715 ACK is existing.
    pub(crate) fn earned_packets(
        &self,
        row: &CharacterRecord,
    ) -> Result<Vec<EntryPacket>, StoreError> {
        if row.id != self.role || row.account_id != self.owner {
            return Err(invalid());
        }
        if !self.earned_first() {
            return Ok(vec![]);
        }
        let at = num(&self.image["Mails"][0], "CreatedAt")?;
        let unread = mailbox::unread(&self.image, row, at)?;
        if unread != 1 {
            return Err(invalid());
        }
        let message = format!(
            "水果补给 · 在线 30 分钟，突变草莓礼盒 ×1 已寄至「{}」邮箱",
            row.name
        );
        Ok(vec![
            packet(0, 99, unread.to_le_bytes().to_vec()),
            packet(0, 488, activity_body(&message, false)?),
            packet(0, 488, activity_body(&message, true)?),
        ])
    }
}
fn num(v: &Value, k: &str) -> Result<i64, StoreError> {
    v[k].as_i64().ok_or_else(invalid)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
/// Same-day closed-read archive only after already earned exact first
/// source box, no timer restart, attachment claim or new grant.
pub(crate) fn exact_first_archive(row: &CharacterRecord, doc: &Value, day: i32, now: i64) -> bool {
    let check = || -> Result<bool, StoreError> {
        if row.id == 0
            || row.account_id.is_empty()
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || !clean_fruit_bag(row, now)?
            || day <= 0
            || service_day(now)? != day
        {
            return Ok(false);
        }
        let b = &doc["Festivals"][row.account_id.as_str()];
        let t = &b["WelfareTime"];
        let total = num(t, "TotalMs")?;
        let through = num(t, "Through")?;
        if !(STEP..2 * STEP).contains(&total) || through / 1000 > now {
            return Ok(false);
        }
        let Some(mails) = doc["Mails"].as_array().filter(|m| m.len() == 1) else {
            return Ok(false);
        };
        let mail = &mails[0];
        let created = num(mail, "CreatedAt")?;
        let base = num(mail, "ExpiresAt")?
            .checked_sub(EXPIRE)
            .ok_or_else(invalid)?;
        if created < through / 1000 || created > now || base > now {
            return Ok(false);
        }
        Ok(*doc
            == exact_progress(
                row,
                day,
                through,
                total,
                Some(fruit_mail(row, created, base, day)?),
            )?)
    };
    check().unwrap_or(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_source_minimum_clocks_threshold_and_through_math() {
        assert_eq!(source_interval(10, 1000, 60009, 62000, 0), None);
        assert_eq!(source_interval(10, 1000, 60010, 62000, 0), Some(60000));
        assert_eq!(source_interval(10, 1000, 61010, 61000, 0), Some(60000));
        assert_eq!(source_interval(10, 1000, 61010, 62000, 2000), Some(60000));
        assert_eq!(source_interval(10, 1000, 61010, 1000, 0), None);
        assert_eq!(source_interval(10, 1000, 9, 62000, 0), None);
        // Exact source integer type only; actual elapsed remains the
        // real wall/monotonic sample. No fixture clock or award here.
        assert_eq!(
            num(&json!({"Through":5_000_000_000i64}), "Through").ok(),
            Some(5_000_000_000)
        );
        assert!(num(&json!({"Through":"5000000000"}), "Through").is_err());
        assert!(num(&json!({"Through":5000000000.5f64}), "Through").is_err());
    }
}
