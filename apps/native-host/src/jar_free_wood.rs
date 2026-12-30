//! Detached A072 first free wood entitlement, grounded in actual original #659.
//! No registration, SQL writer, paid draw, attachment claim, or generic
//! activity admission. A later private bridge must independently establish
//! actual current endpoint and closed-ready -> active615 publication,
//! use a dedicated indexed own RR view, lock/recheck all physical inputs,
//! and publish a positive plan only after exact known durable commit.
use crate::{
    activity_control::ActivitySnapshot,
    auth_http::HostClock,
    journey::NativeJourneyCatalog,
    live_activity_schedule::LiveActivityView,
    mailbox,
    online_delivery::OwnerBinding,
    store::{CharacterRecord, JourneyDocument, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use serde_json::{Value, json};

const EVENT: u32 = 615;
const COIN: i64 = 490026073;
const TITLE: &str = "土罐的特别袖珍罐商店";
const EXPIRE: i64 = 30 * 86_400;
const MAX_SECONDS: i64 = 253_402_271_999;
const REQUEST: [u8; 12] = [0x67, 2, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];

// The actual fd72 FestivalRules.Jars[0] unlimited wood pool, in source
// order and exact weights; all 18 quantities are one. Names use the exact
// source GameServer.FestivalReceipts.cs switch, not a guessed client item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WoodLoot {
    item: u32,
    weight: u32,
    name: &'static str,
}
const WOOD: [WoodLoot; 18] = [
    WoodLoot {
        item: 490026074,
        weight: 1450,
        name: "[期限]时间引导石礼盒 (100个)",
    },
    WoodLoot {
        item: 490026075,
        weight: 1450,
        name: "[期限]时间引导石礼盒 (150个)",
    },
    WoodLoot {
        item: 490026077,
        weight: 1450,
        name: "[期限]时间引导石礼盒 (200个)",
    },
    WoodLoot {
        item: 490026079,
        weight: 1450,
        name: "[期限]时间引导石礼盒 (250个)",
    },
    WoodLoot {
        item: 490026167,
        weight: 50,
        name: "变异的扭转书",
    },
    WoodLoot {
        item: 490026168,
        weight: 100,
        name: "异界气息净化书",
    },
    WoodLoot {
        item: 490026093,
        weight: 50,
        name: "Lv100史诗自选礼盒 (武器除外)",
    },
    WoodLoot {
        item: 490026098,
        weight: 500,
        name: "黑夜残息礼盒 (10个)",
    },
    WoodLoot {
        item: 490026099,
        weight: 500,
        name: "黑夜残息礼盒 (15个)",
    },
    WoodLoot {
        item: 490026100,
        weight: 500,
        name: "黑夜残息礼盒 (20个)",
    },
    WoodLoot {
        item: 490026128,
        weight: 400,
        name: "绝望矿石礼盒 (50个)",
    },
    WoodLoot {
        item: 490026133,
        weight: 400,
        name: "绝望矿石礼盒 (100个)",
    },
    WoodLoot {
        item: 490026135,
        weight: 400,
        name: "绝望矿石礼盒 (150个)",
    },
    WoodLoot {
        item: 490026136,
        weight: 300,
        name: "紫英花瓣礼盒 (5个)",
    },
    WoodLoot {
        item: 490026137,
        weight: 300,
        name: "紫英花瓣礼盒 (10个)",
    },
    WoodLoot {
        item: 490026165,
        weight: 300,
        name: "混沌灵念礼盒 (5个)",
    },
    WoodLoot {
        item: 490026166,
        weight: 200,
        name: "混沌灵念礼盒 (10个)",
    },
    WoodLoot {
        item: 490026169,
        weight: 200,
        name: "光芒圣痕护石自选礼盒",
    },
];

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn at(clock: &dyn HostClock) -> Result<i64, StoreError> {
    let now = i64::try_from(clock.unix_millis().map_err(|_| StoreError::Unavailable)? / 1000)
        .map_err(|_| invalid())?;
    if !(1..=MAX_SECONDS).contains(&now) {
        return Err(invalid());
    }
    Ok(now)
}
fn day(now: i64) -> Result<i32, StoreError> {
    if !(1..=MAX_SECONDS).contains(&now) {
        return Err(invalid());
    }
    crate::journey::service_day(now)
}
fn after_click_guard(last: i64, actual: i64) -> bool {
    last >= 0
        && actual
            .checked_sub(last)
            .is_some_and(|elapsed| elapsed >= 1500)
}
fn total() -> u32 {
    WOOD.iter().map(|item| item.weight).sum()
}
fn choose(mut draw: u32) -> Option<WoodLoot> {
    for item in WOOD {
        if draw < item.weight {
            return Some(item);
        }
        draw -= item.weight;
    }
    None
}
fn actual_draw() -> Result<WoodLoot, StoreError> {
    // Uniform bounded OS entropy, rejection sampling avoids modulo bias.
    // No caller-selected outcome and no injectable runtime random callback.
    let bound = u64::from(total());
    let threshold = bound.wrapping_neg() % bound;
    loop {
        let mut bytes = [0; 8];
        getrandom::fill(&mut bytes).map_err(|_| StoreError::Unavailable)?;
        let n = u64::from_le_bytes(bytes);
        if n >= threshold {
            return choose((n % bound) as u32).ok_or_else(invalid);
        }
    }
}

pub(crate) fn exact_request(body: &[u8]) -> bool {
    body == REQUEST
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct WoodProfile {
    raw: ActivitySnapshot,
    live: LiveActivityView,
    active: bool,
}
impl WoodProfile {
    pub(crate) fn checked(raw: ActivitySnapshot, live: LiveActivityView) -> Option<Self> {
        if live.rejected || raw.revision != live.schedule.revision {
            return None;
        }
        let event = raw.events.iter().find(|e| e.id == EVENT as u16)?;
        if event.start_utc.is_some()
            || event.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != EVENT as u16)
        {
            return None;
        }
        let active = match (
            raw.master_enabled,
            event.enabled,
            live.schedule.jar_shop_default_read_only,
            live.schedule.jar_shop_default_closed,
        ) {
            (true, true, true, false) => true,
            (false, false, false, true) => false,
            _ => return None,
        };
        Some(Self { raw, live, active })
    }
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }
    pub(crate) fn matches_view(&self, live: &LiveActivityView) -> bool {
        &self.live == live
    }
}
fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Exact indexed SQL own physical identity. The private store computes
/// raw BINARY world/account SHA256 in SQL and validates only the current
/// own source zero-coin projection; no global/account raw payload or
/// credential hash is transported. No public constructor or wire input.
#[derive(Clone, PartialEq)]
pub(crate) struct WoodPhysical {
    revision: i64,
    world_digest: String,
    account_digest: String,
    row: CharacterRecord,
}
impl WoodPhysical {
    pub(crate) fn from_indexed_store(
        revision: i64,
        world_digest: String,
        account_digest: String,
        row: CharacterRecord,
    ) -> Result<Self, StoreError> {
        if revision <= 0
            || !valid_digest(&world_digest)
            || !valid_digest(&account_digest)
            || row.id == 0
            || row.account_id.is_empty()
            || row.slot != 0
            || row.job != 2
            || row.level != 1
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(invalid());
        }
        Ok(Self {
            revision,
            world_digest,
            account_digest,
            row,
        })
    }
    pub(crate) fn revision(&self) -> i64 {
        self.revision
    }
    pub(crate) fn world_digest(&self) -> &str {
        &self.world_digest
    }
    pub(crate) fn account_digest(&self) -> &str {
        &self.account_digest
    }
    pub(crate) fn row(&self) -> &CharacterRecord {
        &self.row
    }
}

/// Current own physical singleton. A future trusted bridge must construct
/// this only from actual selected current endpoint and dedicated indexed RR
/// view; cached/client values alone never create an entitlement.
pub(crate) struct WoodScope<'a> {
    physical: &'a WoodPhysical,
    binding: &'a OwnerBinding,
    row: &'a CharacterRecord,
}
impl<'a> WoodScope<'a> {
    pub(crate) fn checked(
        physical: &'a WoodPhysical,
        binding: &'a OwnerBinding,
        row: &'a CharacterRecord,
        now: i64,
    ) -> Result<Option<Self>, StoreError> {
        if binding.account.is_empty()
            || binding.character == 0
            || row.account_id != binding.account
            || row.id != binding.character
            || physical.row() != row
        {
            return Ok(None);
        }
        day(now)?;
        let state = row.state()?;
        if state.get("grow_type").and_then(Value::as_u64) != Some(1) {
            return Ok(None);
        }
        let bag = crate::tutorial_flags::inventory(&state, now);
        let raw = &state["inventory"];
        if (if raw.is_null() {
            !bag.is_empty()
        } else {
            raw != &json!(bag)
        }) || bag.iter().any(|item| item.1 == COIN)
        {
            return Ok(None);
        }
        Ok(Some(Self {
            physical,
            binding,
            row,
        }))
    }
}
fn source_mail(
    row: &CharacterRecord,
    picked: WoodLoot,
    created: i64,
    expiry_base: i64,
) -> Result<Value, StoreError> {
    if expiry_base < created || day(created)? != day(expiry_base)? {
        return Err(invalid());
    }
    let expires = expiry_base.checked_add(EXPIRE).ok_or_else(invalid)?;
    if expires > MAX_SECONDS {
        return Err(invalid());
    }
    Ok(json!({
        "Id":1,"ToCharId":row.id,"ToAccount":row.account_id,
        "Sender":"土罐","Title":TITLE,"Body":"袖珍罐开启奖励已送达！",
        "Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":picked.item,"Count":1,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,
        "Claimed":false,"GoldClaimed":false,"Saved":false
    }))
}
struct Image {
    document: Value,
    festival: Value,
    used: bool,
}
fn image(scope: &WoodScope<'_>, expected: &JourneyDocument, now: i64) -> Result<Image, StoreError> {
    if expected.revision < 0
        || expected.revision == i64::MAX
        || (expected.revision == 0) != expected.document.is_none()
    {
        return Err(invalid());
    }
    image_value(scope.row, expected.document.as_ref(), now)
}

fn image_value(
    row: &CharacterRecord,
    saved_document: Option<&Value>,
    now: i64,
) -> Result<Image, StoreError> {
    let current_day = day(now)?;
    let catalog = NativeJourneyCatalog::pinned()?;
    let default = catalog.document(None)?;
    let document = catalog.document(saved_document)?;
    if saved_document.is_some_and(|raw| *raw != document) {
        return Err(invalid());
    }
    let festival = catalog.festival(&document, &row.account_id)?;
    let saved = document["Festivals"].get(&row.account_id);
    if saved.is_some_and(|raw| *raw != festival) {
        return Err(invalid());
    }
    let before = catalog.festival(&default, &row.account_id)?;
    if before["Jars"] != json!({"FreeDay":-1,"Paid":0,"Revision":0,"Drawn":{}}) {
        return Err(invalid());
    }
    let mut exact = default;
    // The proven source first fresh book has no existing own or foreign
    // reward/mail/history. Existing unrelated or legacy state fails closed.
    if saved.is_none() && festival == before && document == exact {
        return Ok(Image {
            document,
            festival,
            used: false,
        });
    }
    let mut used_festival = before;
    used_festival["Jars"]["FreeDay"] = json!(current_day);
    used_festival["Jars"]["Revision"] = json!(1);
    if festival != used_festival || saved.is_none() {
        return Err(invalid());
    }
    let mails = document["Mails"].as_array().ok_or_else(invalid)?;
    let [mail] = mails.as_slice() else {
        return Err(invalid());
    };
    let item = mail["Items"]
        .as_array()
        .and_then(|v| match v.as_slice() {
            [item] => item["ItemId"].as_u64(),
            _ => None,
        })
        .ok_or_else(invalid)?;
    let picked = WOOD
        .into_iter()
        .find(|loot| u64::from(loot.item) == item)
        .ok_or_else(invalid)?;
    let created = mail["CreatedAt"].as_i64().ok_or_else(invalid)?;
    let expiry_base = mail["ExpiresAt"]
        .as_i64()
        .and_then(|v| v.checked_sub(EXPIRE))
        .ok_or_else(invalid)?;
    if created > now
        || expiry_base > now
        || expiry_base < created
        || day(created)? != current_day
        || day(expiry_base)? != current_day
    {
        return Err(invalid());
    }
    exact["Festivals"][&row.account_id] = used_festival;
    exact["NextId"] = json!(2);
    exact["Mails"] = json!([source_mail(row, picked, created, expiry_base)?]);
    if exact != document {
        return Err(invalid());
    }
    Ok(Image {
        document,
        festival,
        used: true,
    })
}

/// Narrow existing archive read for later ordinary C4 compatibility only.
/// No authority to claim, draw, issue a receipt, mutate the book or enable
/// any activity. Future mailbox caller may reset only its *temporary*
/// validation copy of Jars after this exact own whole-document check;
/// the actual stored festival and mail must be retained unchanged.
pub(crate) fn readable_archive(row: &CharacterRecord, document: &Value, now: i64) -> bool {
    (|| -> Result<bool, StoreError> {
        if row.id == 0
            || row.account_id.is_empty()
            || row.slot != 0
            || row.level != 1
            || row.job != 2
        {
            return Ok(false);
        }
        let state = row.state()?;
        if state.get("grow_type").and_then(Value::as_u64) != Some(1) {
            return Ok(false);
        }
        let bag = crate::tutorial_flags::inventory(&state, now);
        let raw = &state["inventory"];
        if (if raw.is_null() {
            !bag.is_empty()
        } else {
            raw != &json!(bag)
        }) || bag.iter().any(|item| item.1 == COIN)
        {
            return Ok(false);
        }
        Ok(image_value(row, Some(document), now)?.used)
    })()
    .unwrap_or(false)
}

fn panel(used: bool) -> [u8; 28] {
    let mut body = [0; 28];
    body[16] = u8::from(used);
    body
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(text: &str) -> Result<[EntryPacket; 2], StoreError> {
    Ok([
        packet(0, 488, activity_body(text, false)?),
        packet(0, 488, activity_body(text, true)?),
    ])
}
fn failure(reason: &str, visible: bool, used: bool) -> Result<Vec<EntryPacket>, StoreError> {
    let mut fail = vec![0, 19, 0];
    fail.extend(EVENT.to_le_bytes());
    let mut out = vec![packet(1, 680, fail)];
    out.extend(feedback(&format!("土罐商店 · 本次未扣特制金币。{reason}"))?);
    if visible {
        out.push(packet(0, 2134, panel(used).to_vec()));
    }
    Ok(out)
}
fn success(
    scope: &WoodScope<'_>,
    document: &Value,
    picked: WoodLoot,
    created: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let unread = mailbox::unread(document, scope.row, created)?;
    if unread != 1 {
        return Err(invalid());
    }
    let mut ack = [0u8; 45];
    ack[0] = 1;
    ack[1..5].copy_from_slice(&EVENT.to_le_bytes());
    ack[5..9].copy_from_slice(&1u32.to_le_bytes());
    ack[13..17].copy_from_slice(&picked.item.to_le_bytes());
    ack[17..21].copy_from_slice(&1u32.to_le_bytes());
    let mut out = vec![packet(0, 99, unread.to_le_bytes().to_vec())];
    out.extend(feedback(&format!(
        "{TITLE} · {} ×1 已寄到「{}」邮箱",
        picked.name, scope.row.name
    ))?);
    out.push(packet(1, 680, ack.to_vec()));
    out.push(packet(0, 488, activity_body(
        "土罐商店 · 今日免费木罐已用，不增加能量，再开需要特制金币，公共仓库特制金币余 0，累计付费开罐 0 次。",
        false)?));
    out.push(packet(0, 2134, panel(true).to_vec()));
    Ok(out)
}

#[derive(Clone)]
struct Quote {
    binding: OwnerBinding,
    profile: WoodProfile,
    day: i32,
    document: JourneyDocument,
    physical: WoodPhysical,
    used: bool,
}
#[derive(Clone)]
struct ReadyOwner {
    binding: OwnerBinding,
    day: i32,
    physical: WoodPhysical,
}
#[derive(Default)]
pub(crate) struct WoodState {
    ready: Option<ReadyOwner>,
    quote: Option<Quote>,
    // Ephemeral actual commit tick for this exact current owner/day only.
    // A fresh actual closed C4+ready has no previous session click sample.
    last_draw: Option<(OwnerBinding, i32, i64)>,
}
impl WoodState {
    pub(crate) fn retire(&mut self) {
        self.ready = None;
        self.quote = None;
        self.last_draw = None;
    }
    /// Source closed C680 calls the real closed panel path after its
    /// refusal. Clear only that quote after actual successful output;
    /// neither an operator edit alone nor this helper grants readiness.
    pub(crate) fn clear_actual_closed_quote(&mut self) {
        self.quote = None;
    }
    /// Only the actual successful closed C4 + ordinary ready C1715
    /// lifecycle, never an arbitrary active selector or a saved quote.
    /// Future private bridge must establish that lifecycle independently.
    pub(crate) fn observe_actual_closed_ready(
        &mut self,
        scope: &WoodScope<'_>,
        profile: &WoodProfile,
        expected: &JourneyDocument,
        clock: &dyn HostClock,
    ) -> Result<bool, StoreError> {
        let now = at(clock)?;
        let today = day(now)?;
        let last = self
            .last_draw
            .take()
            .filter(|(binding, d, _)| *binding == *scope.binding && *d == today);
        self.retire();
        if profile.active {
            return Ok(false);
        }
        image(scope, expected, now)?;
        self.ready = Some(ReadyOwner {
            binding: scope.binding.clone(),
            day: today,
            physical: scope.physical.clone(),
        });
        self.last_draw = last;
        Ok(true)
    }
    fn ready(&self, scope: &WoodScope<'_>, now: i64) -> bool {
        self.ready.as_ref().is_some_and(|r| {
            r.binding == *scope.binding
                && day(now).ok() == Some(r.day)
                && r.physical == *scope.physical
        })
    }
    pub(crate) fn pending_panel(
        &self,
        scope: &WoodScope<'_>,
        profile: &WoodProfile,
        expected: &JourneyDocument,
        clock: &dyn HostClock,
    ) -> Result<Option<[u8; 28]>, StoreError> {
        let now = at(clock)?;
        if !profile.active || !self.ready(scope, now) {
            return Ok(None);
        }
        let image = image(scope, expected, now)?;
        if self.current(scope, profile, expected, now, image.used) {
            return Ok(None);
        }
        Ok(Some(panel(image.used)))
    }

    /// Only after the actual opaque SQL commit is known successful and
    /// current durable owner re-read matches the committed image. No
    /// persisted/guessed clock can mint this ephemeral click sample.
    pub(crate) fn note_known_commit(
        &mut self,
        scope: &WoodScope<'_>,
        expected: &JourneyDocument,
        clock: &dyn HostClock,
    ) -> Result<bool, StoreError> {
        let now = at(clock)?;
        if !self.ready(scope, now) || !image(scope, expected, now)?.used {
            self.retire();
            return Ok(false);
        }
        let tick = clock
            .monotonic_millis()
            .map_err(|_| StoreError::Unavailable)?;
        if tick < 0 {
            self.retire();
            return Ok(false);
        }
        self.last_draw = Some((scope.binding.clone(), day(now)?, tick));
        // Prior free quote no longer matches this authoritative book.
        self.quote = None;
        Ok(true)
    }

    /// Only after original A071 current-owner N2134 successfully written,
    /// using the exact same pre/post physical owner and profile. This
    /// detached method is not called by the live publisher.
    pub(crate) fn observe_actual_panel(
        &mut self,
        scope: &WoodScope<'_>,
        profile: &WoodProfile,
        expected: &JourneyDocument,
        sent: &[u8],
        clock: &dyn HostClock,
    ) -> Result<bool, StoreError> {
        let now = at(clock)?;
        let image = image(scope, expected, now)?;
        if !self.ready(scope, now) || !profile.active || sent != panel(image.used) {
            self.retire();
            return Ok(false);
        }
        self.quote = Some(Quote {
            binding: scope.binding.clone(),
            profile: profile.clone(),
            day: day(now)?,
            document: expected.clone(),
            physical: scope.physical.clone(),
            used: image.used,
        });
        Ok(true)
    }
    fn current(
        &self,
        scope: &WoodScope<'_>,
        profile: &WoodProfile,
        expected: &JourneyDocument,
        now: i64,
        used: bool,
    ) -> bool {
        self.ready(scope, now)
            && self.quote.as_ref().is_some_and(|q| {
                q.binding == *scope.binding
                    && q.profile == *profile
                    && day(now).ok() == Some(q.day)
                    && q.document == *expected
                    && q.physical == *scope.physical
                    && q.used == used
            })
    }
}

/// Opaque candidate only. It has no serialization or generic grant API.
/// Later own-only CAS must validate snapshot and document, commit exactly
/// this derived image, adopt known committed state, then publish packets.
pub(crate) struct WoodWrite {
    physical: WoodPhysical,
    expected: JourneyDocument,
    next: Value,
    packets: Vec<EntryPacket>,
}
impl WoodWrite {
    pub(crate) fn store_parts(&self) -> (&WoodPhysical, &JourneyDocument, &Value) {
        (&self.physical, &self.expected, &self.next)
    }
    // Future private store consumes this only *after* known commit.
    pub(crate) fn into_committed_packets(self) -> Vec<EntryPacket> {
        self.packets
    }
}

// No paid route is represented. Only one natural draw in a current real
// free quote, or exact existing closed/used denial; future bridge must
// realize source 1500ms duplicate guard independently before used denial.
pub(crate) enum WoodAction {
    Write(Box<WoodWrite>),
    Refusal(Vec<EntryPacket>),
}
pub(crate) fn plan(
    state: &WoodState,
    scope: &WoodScope<'_>,
    profile: &WoodProfile,
    expected: &JourneyDocument,
    body: &[u8],
    clock: &dyn HostClock,
) -> Result<Option<WoodAction>, StoreError> {
    if !exact_request(body) {
        return Ok(None);
    }
    let now = at(clock)?;
    let mut image = image(scope, expected, now)?;
    if !state.ready(scope, now) {
        return Ok(None);
    }
    if !profile.active {
        // Actual source #659 closed refusal followed the used active quote.
        // An initial closed request or unknown/stale image stays outside scope.
        if !image.used
            || !state.quote.as_ref().is_some_and(|q| {
                q.used
                    && q.binding == *scope.binding
                    && q.physical == *scope.physical
                    && q.document == *expected
                    && day(now).ok() == Some(q.day)
            })
        {
            return Ok(None);
        }
        return Ok(Some(WoodAction::Refusal(failure(
            "商店未开启。",
            false,
            true,
        )?)));
    }
    if !state.current(scope, profile, expected, now, image.used) {
        // Stale/unsupported proof is not an opportunity to roll an item.
        return Ok(None);
    }
    if image.used {
        // The actual source #659 used denial is after the real click guard
        // interval, or after ordinary fresh current-role authentication.
        // Early duplicate notice remains intentionally unavailable; zero draw.
        if let Some((owner, d, tick)) = &state.last_draw {
            let actual = clock
                .monotonic_millis()
                .map_err(|_| StoreError::Unavailable)?;
            if *owner != *scope.binding || day(now)? != *d || !after_click_guard(*tick, actual) {
                return Ok(None);
            }
        }
        return Ok(Some(WoodAction::Refusal(failure(
            "需要土罐的特制金币 ×5，请检查可用数量和道具锁。",
            true,
            true,
        )?)));
    }
    let picked = actual_draw()?;
    // Source QueueAuctionMail obtains actual wall seconds twice; both
    // observations must remain in the same genuine current quote/day.
    let created = at(clock)?;
    let expiry_base = at(clock)?;
    if created < now
        || expiry_base < created
        || day(now)? != day(created)?
        || day(created)? != day(expiry_base)?
        || !state.current(scope, profile, expected, expiry_base, false)
    {
        return Ok(None);
    }
    image.festival["Jars"]["FreeDay"] = json!(day(created)?);
    image.festival["Jars"]["Revision"] = json!(1);
    image.document["Festivals"][&scope.row.account_id] = image.festival;
    image.document["NextId"] = json!(2);
    image.document["Mails"] = json!([source_mail(scope.row, picked, created, expiry_base)?]);
    let packets = success(scope, &image.document, picked, created)?;
    Ok(Some(WoodAction::Write(Box::new(WoodWrite {
        physical: scope.physical.clone(),
        expected: expected.clone(),
        next: image.document,
        packets,
    }))))
}

// Exact paid-insufficiency refusal above requires the current actual used
// quote and real elapsed same-session guard (or genuinely fresh auth).
// The earlier different duplicate notice is intentionally not implemented.
/// After independently proven *definite* unchanged SQL rollback only.
pub(crate) fn rollback_refusal(
    state: &WoodState,
    scope: &WoodScope<'_>,
    profile: &WoodProfile,
    expected: &JourneyDocument,
    clock: &dyn HostClock,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let now = at(clock)?;
    if !profile.active
        || image(scope, expected, now)?.used
        || !state.current(scope, profile, expected, now, false)
    {
        return Ok(None);
    }
    Ok(Some(failure(
        "开罐奖励未能保存，请刷新后重试。",
        true,
        false,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_source_wood_pool_weights_no_fixed_runtime_outcome() {
        let mut start = 0;
        let mut items = std::collections::BTreeSet::new();
        for loot in WOOD {
            assert!(items.insert(loot.item));
            assert!(loot.weight > 0);
            assert_eq!(choose(start), Some(loot));
            assert_eq!(choose(start + loot.weight - 1), Some(loot));
            start += loot.weight;
        }
        assert_eq!(items.len(), 18);
        assert_eq!(start, total());
        assert_eq!(choose(start), None);
        assert!(exact_request(&REQUEST));
        let mut paid = REQUEST;
        paid[8] = 1;
        assert!(!exact_request(&paid));
        assert!(!exact_request(&REQUEST[..11]));
        assert_eq!(panel(false), [0; 28]);
        assert_eq!(panel(true)[16], 1);
    }
    #[test]
    fn exact_read_only_wood_archive_does_not_admit_foreign_or_claimed_history() {
        // Pure static shape vectors only, never a live fixture or actual
        // mailbox/store write; real source/native outcomes remain independent.
        let now = 1_798_598_400;
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic-own".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1,"inventory":[]}).to_string(),
            favorite_slot: 0,
            other: std::collections::BTreeMap::new(),
        };
        let cat = NativeJourneyCatalog::pinned().unwrap();
        let mut doc = cat.document(None).unwrap();
        let mut festival = cat.festival(&doc, &row.account_id).unwrap();
        festival["Jars"]["FreeDay"] = json!(day(now).unwrap());
        festival["Jars"]["Revision"] = json!(1);
        doc["Festivals"][&row.account_id] = festival;
        doc["NextId"] = json!(2);
        doc["Mails"] = json!([source_mail(&row, WOOD[0], now - 1, now).unwrap()]);
        assert!(source_mail(&row, WOOD[0], now, now - 1).is_err());
        assert!(readable_archive(&row, &doc, now));
        let mut bad = doc.clone();
        bad["Mails"][0]["ToAccount"] = json!("other");
        assert!(!readable_archive(&row, &bad, now));
        let mut bad = doc.clone();
        bad["Mails"][0]["Claimed"] = json!(true);
        assert!(!readable_archive(&row, &bad, now));
        let mut bad = doc.clone();
        bad["Festivals"][&row.account_id]["Jars"]["Paid"] = json!(1);
        assert!(!readable_archive(&row, &bad, now));
        assert!(!readable_archive(&row, &doc, now + 86_400));
        assert!(!readable_archive(&row, &doc, now - 1));
    }

    #[test]
    fn exact_real_monotonic_duplicate_guard_boundary() {
        assert!(!after_click_guard(10, 9));
        assert!(!after_click_guard(-1, 2000));
        assert!(!after_click_guard(10, 1509));
        assert!(after_click_guard(10, 1510));
        assert!(after_click_guard(10, 1610));
    }
    #[test]
    fn digest_must_be_exact_lowercase_sha256() {
        assert!(valid_digest(&"a".repeat(64)));
        assert!(!valid_digest(&"a".repeat(63)));
        assert!(!valid_digest(&"A".repeat(64)));
        assert!(!valid_digest(&"z".repeat(64)));
    }
}
