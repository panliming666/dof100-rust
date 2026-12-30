//! Fixed fd72 Panda event 2637: one actual current-owner daily chance.
//! No client-supplied RNG, token, clock, reward amount or generic mailbox
//! grant. The dispatcher must bind its real ordinary current owner and
//! validated exclusive opt-in profile before using this detached core.
use crate::{
    journey::NativeJourneyCatalog,
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use dof100_domain::FatigueDay;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const EVENT: u32 = 2637;
const REVEAL: i64 = 12 * 440 + 360;
const DURATION: i64 = 30_000;
const EXTRA: i64 = 5_000;
const PANDA: i64 = 490026238;
const BAMBOO: i64 = 490026239;
const SENDER: &str = "胖萌熊猫侠";
const TITLE: &str = "萌萌熊猫对对胖";
const MAIL_TEXT: &str = "[萌萌熊猫对对胖]活动奖励已送达， 请注意查收。";
const EXPIRY: i64 = 30 * 86_400;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) fn event_day(ms: i64) -> Result<i32, StoreError> {
    if !(1..=253_402_300_799_999).contains(&ms) {
        return Err(invalid());
    }
    i32::try_from(FatigueDay::from_unix_seconds(ms / 1000).ordinal() + 719_162)
        .map_err(|_| invalid())
}

// One per actual socket, never constructed from an incoming packet. Not
// Debug/Serialize: only the original durable Round has its source GUID.
pub(crate) struct PandaToken(String);
impl PandaToken {
    pub(crate) fn new() -> Result<Self, StoreError> {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|_| invalid())?;
        b[6] = (b[6] & 0x0f) | 0x40;
        b[8] = (b[8] & 0x3f) | 0x80;
        let mut text = String::with_capacity(36);
        use std::fmt::Write as _;
        for (i, byte) in b.into_iter().enumerate() {
            if matches!(i, 4 | 6 | 8 | 10) {
                text.push('-');
            }
            write!(&mut text, "{byte:02x}").map_err(|_| invalid())?;
        }
        Ok(Self(text))
    }
}
fn guid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_digit() || (b'a'..=b'f').contains(&b)
            }
        })
        && text != "00000000-0000-0000-0000-000000000000"
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Round {
    owner: u16,
    token: String,
    began: i64,
    faces: [i32; 12],
    abilities: [i32; 12],
    matched: u16,
    bonus: i64,
    completed_paid: bool,
    // Original System.Text.Json public computed property.
    pairs: u8,
}
impl Round {
    fn owns(&self, role: u16, token: &PandaToken) -> bool {
        self.owner == role && self.token == token.0
    }
    fn in_time(&self, now: i64) -> bool {
        now.checked_sub(self.began)
            .is_some_and(|age| (0..=REVEAL + DURATION + self.bonus).contains(&age))
    }
    fn valid(&self) -> bool {
        if self.owner == 0
            || !guid(&self.token)
            || !(1..=253_402_300_799_999).contains(&self.began)
            || self.matched > 4095
            || self.pairs != (self.matched.count_ones() / 2) as u8
            || self.completed_paid != (self.pairs == 6)
            || !matches!(self.bonus, 0 | EXTRA)
        {
            return false;
        }
        let mut groups = BTreeMap::<i32, Vec<usize>>::new();
        for (i, &face) in self.faces.iter().enumerate() {
            if !(1..=14).contains(&face) || !(0..=5).contains(&self.abilities[i]) {
                return false;
            }
            groups.entry(face).or_default().push(i);
        }
        if groups.len() != 6 || groups.values().any(|g| g.len() != 2) {
            return false;
        }
        let mut special = 0;
        let mut time_pair = false;
        let mut time_matched = false;
        for group in groups.values() {
            let a = group[0];
            let b = group[1];
            let mask = (1u16 << a) | (1u16 << b);
            let picked = self.matched & mask;
            if self.abilities[a] != self.abilities[b] || (picked != 0 && picked != mask) {
                return false;
            }
            if self.abilities[a] != 0 {
                special += 1;
                if self.abilities[a] == 3 {
                    time_pair = true;
                    time_matched = self.matched & mask == mask;
                }
            }
        }
        special == 1
            && (self.bonus == 0 || time_pair && time_matched)
            && (!time_pair || !time_matched || self.pairs == 6 || self.bonus == EXTRA)
    }
    fn deal(role: u16, token: &PandaToken, now: i64) -> Result<Self, StoreError> {
        if role == 0 || event_day(now).is_err() {
            return Err(invalid());
        }
        fn roll(random: &mut TrustedLootRandom, upper: usize) -> Result<usize, StoreError> {
            let r = random.draw(
                DrawKind::NextMax,
                0,
                i64::try_from(upper).map_err(|_| invalid())?,
            )?;
            usize::try_from(r)
                .ok()
                .filter(|n| *n < upper)
                .ok_or_else(invalid)
        }
        fn shuffle<T>(values: &mut [T], random: &mut TrustedLootRandom) -> Result<(), StoreError> {
            for i in (1..values.len()).rev() {
                let j = roll(random, i + 1)?;
                values.swap(i, j);
            }
            Ok(())
        }
        let mut random = TrustedLootRandom;
        let mut pool = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
        shuffle(&mut pool, &mut random)?;
        let mut faces = [0; 12];
        for i in 0..6 {
            faces[2 * i] = pool[i];
            faces[2 * i + 1] = pool[i];
        }
        shuffle(&mut faces, &mut random)?;
        let special = pool[roll(&mut random, 6)?];
        let effect = i32::try_from(roll(&mut random, 5)? + 1).map_err(|_| invalid())?;
        let abilities = faces.map(|face| if face == special { effect } else { 0 });
        let out = Self {
            owner: role,
            token: token.0.clone(),
            began: now,
            faces,
            abilities,
            matched: 0,
            bonus: 0,
            completed_paid: false,
            pairs: 0,
        };
        if out.valid() { Ok(out) } else { Err(invalid()) }
    }
    fn match_pair(&self, body: &[u8], now: i64) -> Option<Self> {
        if body.len() != 28 || !self.in_time(now) || self.completed_paid {
            return None;
        }
        let int =
            |at: usize| i32::from_le_bytes(body[at..at + 4].try_into().expect("length checked"));
        let a = usize::try_from(int(12)).ok().filter(|n| *n < 12)?;
        let b = usize::try_from(int(20)).ok().filter(|n| *n < 12)?;
        if a == b
            || self.faces[a] != self.faces[b]
            || self.faces[a] != int(8)
            || self.faces[b] != int(16)
        {
            return None;
        }
        let pair = (1u16 << a) | (1u16 << b);
        if self.matched & pair != 0 {
            return None;
        }
        let mut next = self.clone();
        next.matched |= pair;
        next.pairs = (next.matched.count_ones() / 2) as u8;
        if self.abilities[b] == 3 && next.matched != 4095 {
            next.bonus += EXTRA;
        }
        if next.pairs == 6 {
            next.completed_paid = true;
        }
        next.valid().then_some(next)
    }
}
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Progress {
    day: i32,
    proper: u8,
    character: u16,
    entry: i64,
    spent: bool,
    reset: bool,
    round: Option<Round>,
    score: u8,
}
impl Progress {
    // The actual source scope is first daily chance. Other existing
    // activities and unproven recommended-clear/reset history never enter.
    fn valid_first(&self, role: Option<u16>) -> bool {
        self.day >= 0
            && self.proper == 0
            && self.character == 0
            && self.entry == 0
            && !self.reset
            && self.score <= 6
            && (self.day != 0 || !self.spent && self.score == 0 && self.round.is_none())
            && self.round.as_ref().is_none_or(|r| {
                self.spent
                    && self.score == r.pairs
                    && role.is_none_or(|id| id == r.owner)
                    && event_day(r.began) == Ok(self.day)
                    && r.valid()
            })
    }
    fn read(value: &Value, role: Option<u16>) -> Result<Self, StoreError> {
        let p: Self = serde_json::from_value(value.clone()).map_err(|_| invalid())?;
        if p.valid_first(role) {
            Ok(p)
        } else {
            Err(invalid())
        }
    }
    fn at(&self, day: i32) -> Self {
        if day > self.day {
            Self {
                day,
                character: self.character,
                entry: self.entry,
                ..Self::default()
            }
        } else {
            self.clone()
        }
    }
    fn view(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(158);
        b.extend(i32::from(self.score).to_le_bytes());
        b.push(u8::from(self.round.is_some()));
        b.extend(i32::from(self.spent).to_le_bytes());
        b.extend(i32::from(self.proper).to_le_bytes());
        b.push(u8::from(self.reset));
        for i in 0..12 {
            b.extend(self.round.as_ref().map_or(0, |r| r.faces[i]).to_le_bytes());
            b.extend(
                self.round
                    .as_ref()
                    .map_or(0, |r| r.abilities[i])
                    .to_le_bytes(),
            );
            b.extend(
                i32::from(
                    self.round
                        .as_ref()
                        .is_some_and(|r| r.matched & (1 << i) != 0),
                )
                .to_le_bytes(),
            );
        }
        b
    }
}

/// C4 may recognize only source-valid first-chance archives. This does
/// not create a board, write state, reset a cooldown or grant any activity.
pub(crate) fn archive(value: &Value, role: Option<u16>) -> bool {
    Progress::read(value, role).is_ok()
}

pub(crate) struct PandaScope<'a> {
    snapshot: &'a NativeAccountSnapshot,
    row: &'a CharacterRecord,
    token: &'a PandaToken,
    now: i64,
}
impl<'a> PandaScope<'a> {
    pub(crate) fn clock_current(&self, now: i64) -> bool {
        now >= self.now && event_day(now) == event_day(self.now)
    }
    /// Wrapper supplies its actual authenticated normal-town owner check,
    /// fresh physical snapshot and actual singleton roster. No packet field
    /// supplies any of these. Only the source-proven first-chance role scope.
    pub(crate) fn checked(
        snapshot: &'a NativeAccountSnapshot,
        row: &'a CharacterRecord,
        roster: &[CharacterRecord],
        token: &'a PandaToken,
        now: i64,
        warm_owner: bool,
    ) -> Result<Option<Self>, StoreError> {
        if !warm_owner
            || snapshot.revision < 0
            || snapshot.account.id != row.account_id
            || snapshot.characters.len() != 1
            || roster.len() != 1
            || roster[0] != snapshot.characters[0]
            || snapshot.characters[0].id != row.id
            || row.id == 0
            || row.level != 1
            || row.job != 0
            || event_day(now).is_err()
        {
            return Ok(None);
        }
        let physical = &snapshot.characters[0];
        if physical != row
            && crate::selection_switch::source_selected_runtime(snapshot, physical)? != *row
        {
            return Ok(None);
        }
        let state = row.state()?;
        if state.get("grow_type").map_or(Some(0), Value::as_u64) != Some(0)
            || state.get("blade_song").is_some_and(|v| !v.is_null())
        {
            return Ok(None);
        }
        Ok(Some(Self {
            snapshot,
            row,
            token,
            now,
        }))
    }
}
// Opaque mutation minted only by the checked current-owner transition.
// A storage implementation must compare this exact expected world and
// document revision/value before exposing any positive packet.
pub(crate) struct PandaWrite {
    snapshot: NativeAccountSnapshot,
    expected: JourneyDocument,
    next: Value,
}
pub(crate) struct PandaCommitParts {
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) expected: JourneyDocument,
    pub(crate) next: Value,
}
impl PandaWrite {
    pub(crate) fn into_parts(self) -> PandaCommitParts {
        PandaCommitParts {
            snapshot: self.snapshot,
            expected: self.expected,
            next: self.next,
        }
    }
}
pub(crate) struct PandaPlan {
    pub(crate) write: Option<PandaWrite>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(detail: &str) -> Result<Vec<EntryPacket>, StoreError> {
    // Source ActivityFeedbackAsync sends detail then short owner notice.
    Ok(vec![
        packet(0, 488, activity_body(detail, false)?),
        packet(0, 488, activity_body(detail, true)?),
    ])
}
fn valid_action(body: &[u8]) -> Option<i32> {
    if body.len() < 8 || body[..4] != EVENT.to_le_bytes() {
        return None;
    }
    let action = i32::from_le_bytes(body[4..8].try_into().ok()?);
    if !(1..=5).contains(&action)
        || body.len() != if action == 2 { 28 } else { 12 }
        || body[body.len() - 4..] != action.to_le_bytes()
    {
        return None;
    }
    Some(action)
}
fn ack(body: &[u8], ok: bool, valid: bool) -> EntryPacket {
    let mut b = vec![0; if ok { 45 } else { 47 }];
    b[0] = u8::from(ok);
    let at = if ok {
        1
    } else {
        b[1..3].copy_from_slice(&19u16.to_le_bytes());
        3
    };
    b[at..at + 4].copy_from_slice(&EVENT.to_le_bytes());
    if valid {
        b[at + 4..at + body.len() - 4].copy_from_slice(&body[4..body.len() - 4]);
    }
    packet(1, 681, b)
}
pub(crate) fn inactive(body: &[u8]) -> PandaPlan {
    PandaPlan {
        write: None,
        packets: vec![ack(body, false, valid_action(body).is_some())],
    }
}
fn opened(
    scope: &PandaScope<'_>,
    expected: &JourneyDocument,
) -> Result<(Value, Value, Progress), StoreError> {
    let catalog = NativeJourneyCatalog::pinned()?;
    let doc = catalog.document(expected.document.as_ref())?;
    if expected.document.as_ref().is_some_and(|v| *v != doc) {
        return Err(invalid());
    }
    let f = catalog.festival(&doc, &scope.row.account_id)?;
    if doc["Festivals"]
        .get(&scope.row.account_id)
        .is_some_and(|v| *v != f)
    {
        return Err(invalid());
    }
    let old = Progress::read(&f["Panda03"], Some(scope.row.id))?;
    let support_catalog = crate::festival::NativeFestivalCatalog::pinned()?;
    let mut support = f.clone();
    support["Panda03"] = support_catalog.normalize_account(None)?["Panda03"].clone();
    support_catalog.require_supported(&support)?;
    if old.day > event_day(scope.now)? {
        return Err(invalid());
    }
    Ok((doc, f, old))
}
fn changed(
    scope: &PandaScope<'_>,
    expected: &JourneyDocument,
    mut doc: Value,
    mut festival: Value,
    next: &Progress,
) -> Result<PandaWrite, StoreError> {
    if !next.valid_first(Some(scope.row.id)) {
        return Err(invalid());
    }
    festival["Panda03"] = serde_json::to_value(next).map_err(|_| invalid())?;
    doc["Festivals"][&scope.row.account_id] = festival;
    Ok(PandaWrite {
        snapshot: scope.snapshot.clone(),
        expected: expected.clone(),
        next: doc,
    })
}
/// Existing source EnterActivity03 projection: persist first real day and
/// abandon another socket's unfinished round; never restore a spent chance.
pub(crate) fn enter(
    scope: &PandaScope<'_>,
    expected: &JourneyDocument,
) -> Result<PandaPlan, StoreError> {
    let (doc, f, old) = opened(scope, expected)?;
    let mut next = old.at(event_day(scope.now)?);
    if let Some(r) = &next.round {
        if !r.owns(scope.row.id, scope.token) {
            next.score = if r.completed_paid { r.pairs } else { 0 };
            next.round = None;
        }
    }
    let write = if next != old {
        Some(changed(scope, expected, doc, f, &next)?)
    } else {
        None
    };
    Ok(PandaPlan {
        write,
        packets: vec![packet(0, 2166, next.view())],
    })
}
/// Ordinary activity pulse is projection only; a live same-token round
/// must survive the natural day boundary until its original deadline.
pub(crate) fn pulse(
    scope: &PandaScope<'_>,
    expected: &JourneyDocument,
) -> Result<PandaPlan, StoreError> {
    let (_, _, old) = opened(scope, expected)?;
    let day = event_day(scope.now)?;
    let shown = if old.day < day
        && old
            .round
            .as_ref()
            .is_some_and(|r| r.owns(scope.row.id, scope.token) && r.in_time(scope.now))
    {
        old
    } else {
        old.at(day)
    };
    Ok(PandaPlan {
        write: None,
        packets: vec![packet(0, 2166, shown.view())],
    })
}
fn reward_mail(
    scope: &PandaScope<'_>,
    doc: &mut Value,
    pairs: u8,
) -> Result<Vec<EntryPacket>, StoreError> {
    if !(1..=6).contains(&pairs) {
        return Err(invalid());
    }
    let item_counts = if pairs <= 3 {
        vec![(PANDA, i64::from(pairs))]
    } else {
        vec![(PANDA, 3), (BAMBOO, i64::from(pairs - 3))]
    };
    let mut id = doc["NextId"]
        .as_u64()
        .filter(|id| *id > 0)
        .ok_or_else(invalid)?;
    let mut seen = BTreeSet::new();
    let mails = doc["Mails"].as_array_mut().ok_or_else(invalid)?;
    if mails.iter().any(|m| {
        m["Id"]
            .as_u64()
            .is_none_or(|v| v == 0 || v >= id || !seen.insert(v))
    }) {
        return Err(invalid());
    }
    let now = scope.now / 1000;
    let expires = now.checked_add(EXPIRY).ok_or_else(invalid)?;
    for &(item, count) in &item_counts {
        mails.push(json!({"Id":id,"ToCharId":scope.row.id,"ToAccount":scope.row.account_id,
            "Sender":SENDER,"Title":TITLE,"Body":MAIL_TEXT,"Gold":0,"Cera":0,
            "Items":[{"RawItem":null,"Transfer":null,"ItemId":item,"Count":count,"Claimed":false}],
            "CreatedAt":now,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false}));
        id = id.checked_add(1).ok_or_else(invalid)?;
    }
    let unread = mails
        .iter()
        .filter(|m| {
            m["ToCharId"].as_u64() == Some(u64::from(scope.row.id))
                && m["ToAccount"].as_str() == Some(scope.row.account_id.as_str())
                && m["ExpiresAt"].as_i64().is_some_and(|v| v > now)
                && m["Read"].as_bool() == Some(false)
        })
        .count()
        .min(u16::MAX as usize);
    doc["NextId"] = json!(id);
    let mut packets = vec![packet(0, 99, (unread as u16).to_le_bytes().to_vec())];
    if pairs <= 3 {
        packets.extend(feedback(&format!(
            "{TITLE} · 熊猫硬币 ×{pairs} 已寄到「{}」邮箱",
            scope.row.name
        ))?);
    } else {
        packets.push(packet(
            0,
            488,
            activity_body(
                &format!(
                    "{TITLE} · 已寄到「{}」邮箱  熊猫硬币 ×3、竹子硬币 ×{}",
                    scope.row.name,
                    pairs - 3
                ),
                false,
            )?,
        ));
        packets.push(packet(
            0,
            488,
            activity_body(
                &format!(
                    "{TITLE} · 共 2 封奖励邮件已寄到「{}」邮箱，明细见消息栏",
                    scope.row.name
                ),
                true,
            )?,
        ));
    }
    Ok(packets)
}
fn refusal(action: i32, body: &[u8], p: &Progress) -> Result<PandaPlan, StoreError> {
    let message = match action {
        1 => "萌萌熊猫对对胖 · 请先完成当前牌局或查看今日剩余次数。",
        4 => "萌萌熊猫对对胖 · 用完当天机会、通关5次推荐地下城后可重置一次。",
        _ => "萌萌熊猫对对胖 · 牌局未更新，请查看剩余时间与已配对的牌。",
    };
    let mut packets = vec![packet(0, 2166, p.view()), ack(body, false, true)];
    packets.extend(feedback(message)?);
    Ok(PandaPlan {
        write: None,
        packets,
    })
}
/// Entire first daily chance lifecycle. Positive publication MUST follow
/// durable document CAS; new mail generation is part of that same change.
/// Action4 remains an exact negative in the proven proper=0 first chance;
/// a real recommended-clear producer is a separate prerequisite.
pub(crate) fn action(
    scope: &PandaScope<'_>,
    expected: &JourneyDocument,
    body: &[u8],
) -> Result<PandaPlan, StoreError> {
    let Some(action) = valid_action(body) else {
        return Ok(inactive(body));
    };
    let (mut doc, f, old) = opened(scope, expected)?;
    let day = event_day(scope.now)?;
    let continuing = old.day < day
        && old.round.as_ref().is_some_and(|r| {
            r.owns(scope.row.id, scope.token)
                && (matches!(action, 2 | 3 | 5) || r.in_time(scope.now))
        });
    let mut p = if continuing { old.clone() } else { old.at(day) };
    let rejected_view = if old.day < day
        && old
            .round
            .as_ref()
            .is_some_and(|r| r.owns(scope.row.id, scope.token) && r.in_time(scope.now))
    {
        old.clone()
    } else {
        old.at(day)
    };
    // No stale socket may observe the saved board through a failure path.
    if p.round
        .as_ref()
        .is_some_and(|r| !r.owns(scope.row.id, scope.token))
    {
        return Ok(PandaPlan {
            write: None,
            packets: vec![ack(body, false, true)],
        });
    }
    let mut payout = 0;
    match action {
        1 if !p.spent && p.round.is_none() => {
            p.spent = true;
            p.score = 0;
            p.round = Some(Round::deal(scope.row.id, scope.token, scope.now)?);
        }
        2 => {
            let Some(r) = p.round.as_ref() else {
                return refusal(action, body, &rejected_view);
            };
            let Some(next) = r.match_pair(body, scope.now) else {
                return refusal(action, body, &rejected_view);
            };
            p.score = next.pairs;
            if next.completed_paid {
                payout = next.pairs;
            }
            p.round = Some(next);
        }
        3 => {
            let Some(r) = p.round.as_ref() else {
                return refusal(action, body, &rejected_view);
            };
            let age = scope.now.checked_sub(r.began).ok_or_else(invalid)?;
            if age < 0 || r.pairs < 6 && age < DURATION + r.bonus {
                return refusal(action, body, &rejected_view);
            }
            if !r.completed_paid {
                payout = r.pairs;
            }
            p.score = r.pairs;
            p.round = None;
        }
        5 => {
            let Some(r) = p.round.as_ref() else {
                return refusal(action, body, &rejected_view);
            };
            p.score = if r.completed_paid { r.pairs } else { 0 };
            p.round = None;
        }
        _ => return refusal(action, body, &rejected_view),
    }
    if p.day < day && p.round.is_none() {
        let score = p.score;
        p = p.at(day);
        p.score = score;
    }
    let mut packets = if payout > 0 {
        reward_mail(scope, &mut doc, payout)?
    } else {
        vec![]
    };
    let write = changed(scope, expected, doc, f, &p)?;
    packets.push(packet(0, 2166, p.view()));
    packets.push(ack(body, true, true));
    Ok(PandaPlan {
        write: Some(write),
        packets,
    })
}

/// Revalidate the sampled real planner clock just before a SQL write.
/// A delayed match may no longer be valid; retain the exact prior source
/// round from the expected document and do not deal again or create mail.
pub(crate) fn mutation_clock_current(
    scope: &PandaScope<'_>,
    expected: &JourneyDocument,
    body: Option<&[u8]>,
    now: i64,
) -> Result<bool, StoreError> {
    if !scope.clock_current(now) {
        return Ok(false);
    }
    if body.and_then(valid_action) != Some(2) {
        return Ok(true);
    }
    let (_, _, old) = opened(scope, expected)?;
    Ok(old
        .round
        .as_ref()
        .is_some_and(|round| round.owns(scope.row.id, scope.token) && round.in_time(now)))
}

/// A known rollback can expose only the unchanged current persisted view.
/// The wrapper must revalidate its fresh owner and exact document first;
/// unknown commit outcome never reaches this helper.
pub(crate) fn failed_after_rollback(
    scope: &PandaScope<'_>,
    expected: &JourneyDocument,
    body: &[u8],
) -> Result<PandaPlan, StoreError> {
    let Some(action) = valid_action(body) else {
        return Ok(inactive(body));
    };
    let (_, _, old) = opened(scope, expected)?;
    let day = event_day(scope.now)?;
    let p = if old.day < day
        && old
            .round
            .as_ref()
            .is_some_and(|r| r.owns(scope.row.id, scope.token) && r.in_time(scope.now))
    {
        old.clone()
    } else {
        old.at(day)
    };
    if p.round
        .as_ref()
        .is_some_and(|r| !r.owns(scope.row.id, scope.token))
    {
        return Ok(PandaPlan {
            write: None,
            packets: vec![ack(body, false, true)],
        });
    }
    refusal(action, body, &p)
}

/// Opaque exact existing own source Panda letter attachment, never minted
/// from a client item/count. A source-owned persisted inbox row is the
/// authority. This helper accepts no generic mail currency.
pub(crate) struct PandaAttachment {
    snapshot: NativeAccountSnapshot,
    expected: JourneyDocument,
    account: String,
    role: u16,
    item: i64,
    count: i64,
    receipt: String,
    expires: i64,
}
impl PandaAttachment {
    /// Only the current, durable owner mailbox and actual visible attachment
    /// claim ID may mint a proof; the save transaction rechecks this exact
    /// document while holding its lock.
    pub(crate) fn from_document(
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        expected: &JourneyDocument,
        claim_id: u64,
        now: i64,
    ) -> Option<Self> {
        if expected.revision <= 0
            || snapshot.account.id != row.account_id
            || snapshot.characters.as_slice() != std::slice::from_ref(row)
            || row.level != 1
            || row.job != 0
            || row
                .state()
                .ok()?
                .get("grow_type")
                .map_or(Some(0), Value::as_u64)
                != Some(0)
        {
            return None;
        }
        let mails = expected.document.as_ref()?.get("Mails")?.as_array()?;
        let mut matches = mails.iter().filter(|mail| {
            mail["Id"]
                .as_u64()
                .and_then(|id| id.checked_mul(1000))
                .and_then(|id| id.checked_add(1))
                == Some(claim_id)
        });
        let mail = matches.next()?;
        if matches.next().is_some()
            || mail["ToAccount"].as_str() != Some(row.account_id.as_str())
            || mail["ToCharId"].as_u64() != Some(u64::from(row.id))
            || mail["Sender"].as_str() != Some(SENDER)
            || mail["Title"].as_str() != Some(TITLE)
            || mail["Body"].as_str() != Some(MAIL_TEXT)
            || mail["Gold"].as_i64() != Some(0)
            || mail["Cera"].as_i64() != Some(0)
            || mail["Claimed"].as_bool() != Some(false)
            || mail["GoldClaimed"].as_bool() != Some(false)
            || mail.get("OnlineProof").is_some_and(|v| !v.is_null())
            || mail.get("FruitBox").is_some_and(|v| v.as_i64() != Some(0))
        {
            return None;
        }
        let id = mail["Id"].as_u64().filter(|v| *v > 0)?;
        let created = mail["CreatedAt"].as_i64().filter(|v| *v > 0 && *v <= now)?;
        let expires = mail["ExpiresAt"]
            .as_i64()
            .filter(|v| *v > now && (*v - created >= EXPIRY) && (*v - created <= EXPIRY + 1))?;
        let items = mail["Items"].as_array().filter(|v| v.len() == 1)?;
        let item = &items[0];
        let template = item["ItemId"]
            .as_i64()
            .filter(|v| matches!(*v, PANDA | BAMBOO))?;
        let count = item["Count"].as_i64().filter(|v| (1..=3).contains(v))?;
        if item["Claimed"].as_bool() != Some(false)
            || item.get("RawItem").is_some_and(|v| !v.is_null())
            || item.get("Transfer").is_some_and(|v| !v.is_null())
            || item.get("GmGear").is_some_and(|v| !v.is_null())
        {
            return None;
        }
        Some(Self {
            snapshot: snapshot.clone(),
            expected: expected.clone(),
            account: row.account_id.clone(),
            role: row.id,
            item: template,
            count,
            receipt: format!("{id}/{created}/0"),
            expires,
        })
    }
    /// This typed proof derives only the exact owner material field and
    /// verifies the standard existing mail-candidate role receipt.
    pub(crate) fn claim_globals(
        &self,
        snapshot: &NativeAccountSnapshot,
        next: &CharacterRecord,
        now: i64,
    ) -> Result<Value, StoreError> {
        if snapshot.revision != self.snapshot.revision
            || snapshot.globals != self.snapshot.globals
            || snapshot.characters != self.snapshot.characters
            || serde_json::to_value(&snapshot.account).map_err(|_| invalid())?
                != serde_json::to_value(&self.snapshot.account).map_err(|_| invalid())?
            || snapshot.account.id != self.account
            || next.account_id != self.account
            || next.id != self.role
            || self.expires <= now
            || snapshot.characters.len() != 1
        {
            return Err(invalid());
        }
        let old = &snapshot.characters[0];
        if old.id != self.role || old.account_id != self.account {
            return Err(invalid());
        }
        let mut identity = next.clone();
        identity.state_json = old.state_json.clone();
        if identity != *old {
            return Err(invalid());
        }
        let mut state = old.state()?;
        if state.get("mail_receipts").is_none_or(Value::is_null) {
            state["mail_receipts"] = json!({});
        }
        let receipts = state["mail_receipts"].as_object_mut().ok_or_else(invalid)?;
        if receipts.contains_key(&self.receipt) {
            return Err(invalid());
        }
        // Source ReceiveMail removes expired numeric receipts before appending.
        receipts.retain(|_, v| v.as_i64().is_none_or(|n| n > now));
        receipts.insert(self.receipt.clone(), json!(self.expires));
        if state != next.state()? {
            return Err(invalid());
        }
        let mut globals = snapshot.globals.clone();
        let prior = globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&self.account));
        let prior = prior.ok_or_else(invalid)?;
        let mut data = crate::adventure_account::normalized_account(Some(prior), now)?;
        if &data != prior {
            return Err(invalid());
        }
        let field = if self.item == PANDA {
            "PandaCoin"
        } else {
            "BambooCoin"
        };
        let held = data["Materials"]["Festival"][field]
            .as_i64()
            .filter(|v| (0..=i64::from(i32::MAX)).contains(v))
            .ok_or_else(invalid)?;
        let credited = held
            .checked_add(self.count)
            .filter(|v| *v <= i64::from(i32::MAX))
            .ok_or_else(invalid)?;
        data["Materials"]["Festival"][field] = json!(credited);
        if crate::adventure_account::account_challenges(Some(prior), &data, now)? != data {
            return Err(invalid());
        }
        globals["AdventureAccounts"]
            .as_object_mut()
            .ok_or_else(invalid)?
            .insert(self.account.clone(), data);
        Ok(globals)
    }
    pub(crate) fn receipt_candidate(
        &self,
        snapshot: &NativeAccountSnapshot,
        now: i64,
    ) -> Result<CharacterRecord, StoreError> {
        let mut row = snapshot.characters.first().cloned().ok_or_else(invalid)?;
        let mut state = row.state()?;
        if state.get("mail_receipts").is_none_or(Value::is_null) {
            state["mail_receipts"] = json!({});
        }
        let receipts = state["mail_receipts"].as_object_mut().ok_or_else(invalid)?;
        if receipts.contains_key(&self.receipt) {
            return Err(invalid());
        }
        receipts.retain(|_, v| v.as_i64().is_none_or(|n| n > now));
        receipts.insert(self.receipt.clone(), json!(self.expires));
        row.state_json = state.to_string();
        self.claim_globals(snapshot, &row, now)?;
        Ok(row)
    }
    pub(crate) fn document_guard(&self) -> &JourneyDocument {
        &self.expected
    }
    pub(crate) fn material(&self) -> (i64, i64) {
        (self.item, self.count)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_source_archive_window_and_action_validation() {
        let default = json!({"Day":0,"Proper":0,"Character":0,"Entry":0,"Spent":false,"Reset":false,"Round":null,"Score":0});
        assert!(archive(&default, Some(1)));
        let p = Progress::read(&default, Some(1)).unwrap();
        assert_eq!(p.view(), vec![0; 158]);
        let mut bad = default.clone();
        bad["Proper"] = json!(5);
        assert!(!archive(&bad, Some(1)));
        let mut start = EVENT.to_le_bytes().to_vec();
        start.extend(1i32.to_le_bytes());
        start.extend(1i32.to_le_bytes());
        assert_eq!(valid_action(&start), Some(1));
        start[8] = 5;
        assert_eq!(valid_action(&start), None);
        assert_eq!(inactive(&start).packets[0].body.len(), 47);
    }
    #[test]
    fn authentic_host_random_shape_and_timing() {
        let token = PandaToken::new().unwrap();
        let now = 1_800_000_000_000;
        let round = Round::deal(1, &token, now).unwrap();
        assert!(round.valid() && round.owns(1, &token) && round.in_time(now + REVEAL + DURATION));
        assert!(!round.in_time(now - 1) && !round.in_time(now + REVEAL + DURATION + 1));
        let second = PandaToken::new().unwrap();
        assert!(!round.owns(1, &second) && !round.owns(2, &token));
        let mut malformed = round.clone();
        malformed.matched = 1;
        assert!(!malformed.valid());
        malformed = round;
        malformed.completed_paid = true;
        assert!(!malformed.valid());
    }
    // Detached synthetic clock/owner shape tests are validation only.
    // They are never used to create production authority or claim source
    // parity. The actual native TCP proof must use real host RNG and time.
    fn fixture() -> (NativeAccountSnapshot, CharacterRecord, PandaToken) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture-panda".into(),
            slot: 0,
            name: "PandaOwner".into(),
            level: 1,
            job: 0,
            state_json: json!({"grow_type":0,"cera":0}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 3,
            globals: json!({"AdventureAccounts":{}}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        (snapshot, row, PandaToken::new().unwrap())
    }
    fn fixture_scope<'a>(
        s: &'a NativeAccountSnapshot,
        row: &'a CharacterRecord,
        token: &'a PandaToken,
        now: i64,
    ) -> PandaScope<'a> {
        PandaScope::checked(s, row, &s.characters, token, now, true)
            .unwrap()
            .unwrap()
    }
    fn command(action: i32) -> Vec<u8> {
        let mut b = EVENT.to_le_bytes().to_vec();
        b.extend(action.to_le_bytes());
        b.extend(action.to_le_bytes());
        b
    }
    fn visible(plan: &PandaPlan) -> Vec<u8> {
        plan.packets
            .iter()
            .find(|p| p.class == 0 && p.opcode == 2166)
            .unwrap()
            .body
            .clone()
    }
    fn apply(plan: PandaPlan, expect: &JourneyDocument) -> JourneyDocument {
        let parts = plan
            .write
            .expect("synthetic expected mutation")
            .into_parts();
        assert_eq!(parts.expected, *expect);
        JourneyDocument {
            revision: expect.revision + 1,
            document: Some(parts.next),
        }
    }
    #[test]
    fn queued_pair_cannot_commit_after_real_round_or_day_boundary() {
        let (s, row, token) = fixture();
        let now = 1_800_000_000_000;
        let scope = fixture_scope(&s, &row, &token, now);
        let mut doc = JourneyDocument {
            revision: 0,
            document: None,
        };
        doc = apply(enter(&scope, &doc).unwrap(), &doc);
        let start = action(&scope, &doc, &command(1)).unwrap();
        let view = visible(&start);
        doc = apply(start, &doc);
        let faces: Vec<i32> = (0..12)
            .map(|i| i32::from_le_bytes(view[14 + i * 12..18 + i * 12].try_into().unwrap()))
            .collect();
        let first = faces[0];
        let second = faces
            .iter()
            .enumerate()
            .skip(1)
            .find(|(_, f)| **f == first)
            .unwrap()
            .0;
        let mut pair = EVENT.to_le_bytes().to_vec();
        pair.extend(2i32.to_le_bytes());
        for index in [0, second] {
            pair.extend(first.to_le_bytes());
            pair.extend((index as i32).to_le_bytes());
        }
        pair.extend(2i32.to_le_bytes());
        let deadline = now + REVEAL + DURATION;
        let queued = fixture_scope(&s, &row, &token, deadline - 1);
        assert!(action(&queued, &doc, &pair).unwrap().write.is_some());
        assert!(mutation_clock_current(&queued, &doc, Some(&pair), deadline).unwrap());
        assert!(!mutation_clock_current(&queued, &doc, Some(&pair), deadline + 1).unwrap());
        assert!(!mutation_clock_current(&queued, &doc, Some(&pair), deadline - 2).unwrap());
        assert!(!mutation_clock_current(&queued, &doc, None, deadline + 86_400_000).unwrap());
        let other_token = PandaToken::new().unwrap();
        let other = fixture_scope(&s, &row, &other_token, deadline - 1);
        assert!(!mutation_clock_current(&other, &doc, Some(&pair), deadline).unwrap());
    }
    #[test]
    fn synthetic_planner_six_visible_pairs_paid_once_and_typed_receipt() {
        let (s, row, token) = fixture();
        let now = 1_800_000_000_000;
        let mut doc = JourneyDocument {
            revision: 0,
            document: None,
        };
        doc = apply(
            enter(&fixture_scope(&s, &row, &token, now), &doc).unwrap(),
            &doc,
        );
        let start = action(&fixture_scope(&s, &row, &token, now), &doc, &command(1)).unwrap();
        let view = visible(&start);
        doc = apply(start, &doc);
        let faces: Vec<i32> = (0..12)
            .map(|i| i32::from_le_bytes(view[14 + i * 12..18 + i * 12].try_into().unwrap()))
            .collect();
        let mut pairs = BTreeMap::<i32, Vec<usize>>::new();
        for (i, face) in faces.iter().enumerate() {
            pairs.entry(*face).or_default().push(i);
        }
        let mut last = vec![];
        for (i, pair) in pairs.values().enumerate() {
            let mut b = EVENT.to_le_bytes().to_vec();
            b.extend(2i32.to_le_bytes());
            for &at in pair {
                b.extend(faces[at].to_le_bytes());
                b.extend((at as i32).to_le_bytes());
            }
            b.extend(2i32.to_le_bytes());
            last = b.clone();
            let plan = action(
                &fixture_scope(&s, &row, &token, now + REVEAL + 900 * (i as i64 + 1)),
                &doc,
                &b,
            )
            .unwrap();
            doc = apply(plan, &doc);
            let mail = doc.document.as_ref().unwrap()["Mails"].as_array().unwrap();
            assert_eq!(mail.len(), if i == 5 { 2 } else { 0 });
        }
        let rejected = action(&fixture_scope(&s, &row, &token, now + 15_000), &doc, &last).unwrap();
        assert!(rejected.write.is_none());
        doc = apply(
            action(
                &fixture_scope(&s, &row, &token, now + 15_001),
                &doc,
                &command(3),
            )
            .unwrap(),
            &doc,
        );
        let fresh = PandaToken::new().unwrap();
        assert!(
            enter(&fixture_scope(&s, &row, &fresh, now + 15_002), &doc)
                .unwrap()
                .write
                .is_none()
        );
        let again = action(
            &fixture_scope(&s, &row, &fresh, now + 15_003),
            &doc,
            &command(1),
        )
        .unwrap();
        assert!(again.write.is_none());
        let payload = doc.document.as_ref().unwrap();
        let mut current = s.clone();
        current.globals["AdventureAccounts"][&row.account_id] =
            crate::adventure_account::normalized_account(None, now / 1000 + 16).unwrap();
        let mut selected = row.clone();
        // Source standard receipt reader treats a persisted null the same as
        // absence. Exercise it only in the synthetic detached unit fixture.
        let mut legacy = selected.state().unwrap();
        legacy["mail_receipts"] = Value::Null;
        selected.state_json = legacy.to_string();
        current.characters = vec![selected.clone()];
        for mail in payload["Mails"].as_array().unwrap() {
            let claim_id = mail["Id"].as_u64().unwrap() * 1000 + 1;
            let mut removed = doc.clone();
            removed.document.as_mut().unwrap()["Mails"] = json!([]);
            assert!(
                PandaAttachment::from_document(
                    &current,
                    &selected,
                    &removed,
                    claim_id,
                    now / 1000 + 16
                )
                .is_none()
            );
            assert!(
                PandaAttachment::from_document(
                    &current,
                    &selected,
                    &doc,
                    claim_id + 1,
                    now / 1000 + 16
                )
                .is_none()
            );
            let a = PandaAttachment::from_document(
                &current,
                &selected,
                &doc,
                claim_id,
                now / 1000 + 16,
            )
            .unwrap();
            assert_eq!(a.document_guard(), &doc);
            let (item, count) = a.material();
            assert!(matches!(item, PANDA | BAMBOO) && count == 3);
            let next = a.receipt_candidate(&current, now / 1000 + 16).unwrap();
            current.globals = a.claim_globals(&current, &next, now / 1000 + 16).unwrap();
            current.characters = vec![next.clone()];
            selected = next;
            assert!(
                a.claim_globals(&current, &selected, now / 1000 + 16)
                    .is_err()
            );
        }
        let f = &current.globals["AdventureAccounts"][&row.account_id]["Materials"]["Festival"];
        assert_eq!(f["PandaCoin"], 3);
        assert_eq!(f["BambooCoin"], 3);
        assert_eq!(
            selected.state().unwrap()["mail_receipts"]
                .as_object()
                .unwrap()
                .len(),
            2
        );
    }
    #[test]
    fn synthetic_timeout_cancel_and_relogin_no_mail() {
        let (s, row, token) = fixture();
        let now = 1_800_000_000_000;
        let mut doc = JourneyDocument {
            revision: 0,
            document: None,
        };
        doc = apply(
            enter(&fixture_scope(&s, &row, &token, now), &doc).unwrap(),
            &doc,
        );
        doc = apply(
            action(&fixture_scope(&s, &row, &token, now), &doc, &command(1)).unwrap(),
            &doc,
        );
        assert!(
            action(
                &fixture_scope(&s, &row, &token, now + 5_000),
                &doc,
                &command(3)
            )
            .unwrap()
            .write
            .is_none()
        );
        let fresh = PandaToken::new().unwrap();
        let recovered = apply(
            enter(&fixture_scope(&s, &row, &fresh, now + 5_000), &doc).unwrap(),
            &doc,
        );
        assert!(
            action(
                &fixture_scope(&s, &row, &fresh, now + 5_001),
                &recovered,
                &command(1)
            )
            .unwrap()
            .write
            .is_none()
        );
        for (op, at) in [(3, now + REVEAL + DURATION + 1), (5, now + 6_000)] {
            let ended = apply(
                action(&fixture_scope(&s, &row, &token, at), &doc, &command(op)).unwrap(),
                &doc,
            );
            assert!(
                ended.document.unwrap()["Mails"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
    }
}
