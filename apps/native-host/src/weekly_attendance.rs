//! Source Activities03/GameServer.WeekAttendance.cs: week-card projection only.
//! No stamp, makeup, reward, clear fact, or asset-grant operation belongs here.
use crate::{
    journey::NativeJourneyCatalog,
    store::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
struct Card {
    first: i32,
    week: i32,
    stamps: i32,
    extra: i32,
    proper: i32,
    signed: bool,
    claimed: i32,
    character: i32,
    entry: i64,
    recipients: Option<Vec<i32>>,
    total_recipients: Option<Vec<i32>>,
}
impl Card {
    fn number(&self) -> i32 {
        7.min(self.week.wrapping_sub(self.first).wrapping_add(1))
    }
    fn live(&self) -> bool {
        (1..=7).contains(&self.number())
    }
    fn makeup(&self) -> bool {
        self.live()
            && self.extra < 2
            && self.stamps.wrapping_add(i32::from(!self.signed)) < self.number()
    }
    fn can_stamp(&self) -> bool {
        self.live()
            && self.stamps < self.number()
            && if !self.signed {
                self.proper >= 4
            } else {
                self.makeup() && self.proper >= 20
            }
    }
    fn due(&self, n: i32) -> bool {
        self.live() && self.stamps >= n && (self.claimed & (1 << n)) == 0
    }
    fn at(&self, week: i32, first: i32) -> Option<Self> {
        if week < self.week || first > week {
            return None;
        }
        let mut next = self.clone();
        if self.first < 0 {
            next.first = first;
            next.week = week
        } else if week != self.week {
            next.week = week;
            next.proper = 0;
            next.signed = false
        }
        Some(next)
    }
    fn view(&self, eligible: bool) -> Vec<u8> {
        let mut out = vec![0; 459];
        for (pos, num) in [
            (4, self.stamps),
            (8, self.claimed),
            (0x1b4, self.proper),
            (0x1bc, self.extra),
            (0x1c0, i32::from(self.signed)),
            (0x1c4, self.number()),
        ] {
            out[pos..pos + 4].copy_from_slice(&num.to_le_bytes());
        }
        out[0x1c8] = u8::from(eligible && self.can_stamp());
        out[0x1c9] = u8::from(self.makeup());
        out[0x1ca] = u8::from(eligible && (self.due(3) || self.due(6)));
        out
    }
    fn wire_record(&self) -> Result<Value, StoreError> {
        let mut v = serde_json::to_value(self).map_err(|_| StoreError::InvalidRecord)?;
        v["Number"] = json!(self.number());
        v["Live"] = json!(self.live());
        v["Makeup"] = json!(self.makeup());
        v["CanStamp"] = json!(self.can_stamp());
        v["ClearLimit"] = json!(
            (if self.signed { 0 } else { 4 })
                + 20 * (2i32.wrapping_sub(self.extra).min(
                    0.max(
                        self.number()
                            .wrapping_sub(self.stamps)
                            .wrapping_sub(i32::from(!self.signed))
                    )
                ))
        );
        Ok(v)
    }
}
fn solo_hint(level: u8) -> &'static str {
    match level {
        17..=23 => "主线战斗图或解锁后的天空之城普通图也可计入。",
        24..=29 => "主线战斗图或解锁后的天帷巨兽普通图也可计入。",
        87..=89 => "主线战斗图或已解锁的地轨中心普通图也可计入。",
        90..=95 => "主线战斗图或已解锁的哈林普通图（如全蚀市场）也可计入。",
        30..=86 | 96..=99 => "升级中的当前主线战斗图也可计入。",
        _ => "",
    }
}
#[derive(Clone, Debug)]
pub struct WeekClock {
    pub character: u16,
    pub stamp_week: i32,
    pub town_day: i32,
}
impl WeekClock {
    pub fn new(character: u16) -> Self {
        Self {
            character,
            stamp_week: -1,
            town_day: -1,
        }
    }
}
pub struct Projection {
    pub document: Option<Value>,
    pub page: EntryPacket,
    pub hint: Option<EntryPacket>,
    pub stamp_week: i32,
}
pub fn plan(
    saved: Option<&Value>,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    day: i32,
    start_day: Option<i32>,
    stamp_week: i32,
) -> Result<Option<Projection>, StoreError> {
    let catalog = NativeJourneyCatalog::pinned()?;
    let mut document = catalog.document(saved)?;
    let mut festival = catalog.festival(&document, &row.account_id)?;
    let old: Card = serde_json::from_value(festival["Weekly03"].clone())
        .map_err(|_| StoreError::InvalidRecord)?;
    let week = (day - 3) / 7;
    let first = start_day.map_or(week, |d| week.min((d - 3) / 7));
    let Some(card) = old.at(week, first) else {
        return Ok(None);
    };
    let eligible = row.level >= 17;
    let change = if eligible && card.live() && card != old {
        if document.get("Pending").is_some_and(|p| !p.is_null()) {
            return Ok(None);
        }
        festival["Weekly03"] = card.wire_record()?;
        document["Festivals"][&row.account_id] = festival;
        Some(document)
    } else {
        None
    };
    let mut hint = String::new();
    let mut published_week = -1;
    if eligible && card.live() {
        published_week = card.week;
        let first = stamp_week != card.week;
        if card.can_stamp() && first {
            if !(0..7).contains(&card.stamps) {
                return Err(StoreError::InvalidRecord);
            }
            let n = card.stamps + 1;
            hint = format!(
                "第 {n} 格可{}，请回城领取第{n}周签到礼盒 ×1。",
                if card.signed { "补签" } else { "签到" }
            );
        } else if first && card.stamps < 7 && (!card.signed || card.makeup()) {
            let need: i32 = if card.signed { 20 } else { 4 };
            hint = format!(
                "本周还需通关 {} 次推荐地下城可{}。{}",
                0.max(need.wrapping_sub(card.proper)),
                if card.signed { "补签" } else { "签到" },
                solo_hint(row.level)
            );
        }
        if first {
            let due = [3, 6]
                .into_iter()
                .filter(|n| card.due(*n))
                .map(|n| n.to_string())
                .collect::<Vec<_>>();
            if !due.is_empty() {
                hint += &format!("第 {} 格累计奖励可另领。", due.join("、"))
            }
            if card.signed
                && card.stamps > 0
                && card.stamps <= 7
                && let Some(recipients) = card.recipients.as_ref().filter(|v| v.len() == 7)
            {
                let who = recipients[(card.stamps - 1) as usize];
                if who > 0 && who != i32::from(row.id) {
                    let mailbox = roster
                        .iter()
                        .find(|r| i32::from(r.id) == who && r.account_id == row.account_id)
                        .map_or_else(
                            || "当时角色的邮箱".to_owned(),
                            |r| format!("「{}」的邮箱", r.name),
                        );
                    hint += &format!("第 {} 格已寄至{mailbox}。", card.stamps);
                }
            }
        }
    }
    let hint = if hint.is_empty() {
        None
    } else {
        Some(EntryPacket {
            class: 0,
            opcode: 488,
            compressed: false,
            body: crate::town_entry::activity_body(&format!("周周惊喜乐开怀 · {hint}"), false)?,
        })
    };
    Ok(Some(Projection {
        document: change,
        page: EntryPacket {
            class: 0,
            opcode: 1084,
            body: card.view(eligible),
            compressed: false,
        },
        hint,
        stamp_week: published_week,
    }))
}

/// Commit the normalized page before publishing. A rejected CAS must not
/// advance the shared view or release any projected frames.
pub fn commit_projection(
    store: &NativeMysqlStore,
    cache: &mut JourneyDocument,
    mut projection: Projection,
) -> Result<Projection, StoreError> {
    if let Some(document) = projection.document.take() {
        *cache = store.commit_auction_document(cache, document)?;
    }
    Ok(projection)
}

/// Original N1084 must succeed before StampWeek changes; a failed hint
/// never rolls back the durable normalized card or successfully sent page.
pub fn publish(
    projection: Projection,
    clock: &mut WeekClock,
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    send(&projection.page)?;
    clock.stamp_week = projection.stamp_week;
    if let Some(hint) = projection.hint {
        send(&hint)?
    }
    Ok(())
}

/// C1107 has no client-provided slot: the durable source card chooses the next
/// reward, and the ordinary and makeup conditions share exactly one operation.
pub enum StampClaim {
    Reject(String),
    Commit {
        document: Value,
        letters: Vec<(i64, i32)>,
        next_total: i32,
    },
}
fn recipient_name(roster: &[CharacterRecord], row: &CharacterRecord, who: i32) -> String {
    roster
        .iter()
        .find(|r| i32::from(r.id) == who && r.account_id == row.account_id)
        .map_or_else(
            || "当时角色的邮箱".to_owned(),
            |r| format!("「{}」的邮箱", r.name),
        )
}
pub fn plan_stamp(
    saved: Option<&Value>,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    day: i32,
    start_day: Option<i32>,
    now: i64,
) -> Result<StampClaim, StoreError> {
    let reject = |text: &str| Ok(StampClaim::Reject(text.to_owned()));
    if row.level < 17 {
        return reject("需要 17 级以上角色。");
    }
    let catalog = NativeJourneyCatalog::pinned()?;
    let mut document = catalog.document(saved)?;
    let mut festival = catalog.festival(&document, &row.account_id)?;
    let old: Card = serde_json::from_value(festival["Weekly03"].clone())
        .map_err(|_| StoreError::InvalidRecord)?;
    let week = (day - 3) / 7;
    let first = start_day.map_or(week, |d| week.min((d - 3) / 7));
    let Some(mut card) = old
        .at(week, first)
        .filter(|card| card.live() && (0..=7).contains(&card.stamps))
    else {
        return reject("签到进度未同步，请重新打开窗口。");
    };
    if !card.can_stamp() {
        let mut reason = if card.stamps >= 7 {
            "已完成全部 7 格签到。".into()
        } else if card.signed && !card.makeup() {
            "本周已签，没有可补签的格子。".into()
        } else if card.signed {
            format!(
                "补签还需通关 {} 次推荐地下城。",
                20i32.wrapping_sub(card.proper)
            )
        } else if card.stamps >= card.number() {
            "本周已完成签到。".into()
        } else {
            format!(
                "本周还需通关 {} 次推荐地下城。",
                4i32.wrapping_sub(card.proper)
            )
        };
        if card.signed && card.stamps > 0 && !card.makeup() {
            let who = card
                .recipients
                .as_ref()
                .and_then(|r| r.get((card.stamps - 1) as usize))
                .copied()
                .unwrap_or(0);
            reason += &format!(
                "第 {} 格已寄至{}。",
                card.stamps,
                recipient_name(roster, row, who)
            )
        }
        return Ok(StampClaim::Reject(reason));
    }
    if document.get("Pending").is_some_and(|p| !p.is_null()) {
        return reject("领取未保存，请稍后重试。");
    }
    let index = card.stamps as usize;
    let mut recipients = card
        .recipients
        .take()
        .filter(|r| r.len() == 7)
        .unwrap_or_else(|| vec![0; 7]);
    recipients[index] = i32::from(row.id);
    card.recipients = Some(recipients);
    card.stamps += 1;
    if card.signed {
        card.extra += 1;
        card.proper -= 20;
    } else {
        card.proper -= 4;
    }
    card.signed = true;
    let next_total = if matches!(card.stamps, 3 | 6) && card.due(card.stamps) {
        card.stamps
    } else {
        0
    };
    let item = 490022652 + index as i64;
    let letters = vec![(item, 1)];
    if !queue_stamp_letters(&mut document, row, now, &letters)? {
        return reject("领取未保存，请稍后重试。");
    }
    festival["Weekly03"] = card.wire_record()?;
    document["Festivals"][&row.account_id] = festival;
    Ok(StampClaim::Commit {
        document,
        letters,
        next_total,
    })
}

/// Original C681 event 2208 awards every currently due threshold, in
/// source order (3,6). The request never chooses an item or threshold.
pub fn plan_total(
    saved: Option<&Value>,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    day: i32,
    start_day: Option<i32>,
    now: i64,
) -> Result<StampClaim, StoreError> {
    let reject = |text: &str| Ok(StampClaim::Reject(text.to_owned()));
    if row.level < 17 {
        return reject("需要 17 级以上角色。");
    }
    let catalog = NativeJourneyCatalog::pinned()?;
    let mut document = catalog.document(saved)?;
    let mut festival = catalog.festival(&document, &row.account_id)?;
    let old: Card = serde_json::from_value(festival["Weekly03"].clone())
        .map_err(|_| StoreError::InvalidRecord)?;
    let week = (day - 3) / 7;
    let first = start_day.map_or(week, |d| week.min((d - 3) / 7));
    let Some(mut card) = old
        .at(week, first)
        .filter(|card| card.live() && (0..=7).contains(&card.stamps))
    else {
        return reject("签到进度未同步，请重新打开窗口。");
    };
    let mut letters = Vec::new();
    for (threshold, item, count) in [(3, 490022662, 1), (6, 490022661, 2)] {
        if !card.due(threshold) {
            continue;
        }
        card.claimed |= 1 << threshold;
        let mut recipients = card
            .total_recipients
            .take()
            .filter(|r| r.len() == 7)
            .unwrap_or_else(|| vec![0; 7]);
        recipients[(threshold - 1) as usize] = i32::from(row.id);
        card.total_recipients = Some(recipients);
        letters.push((item, count));
    }
    if letters.is_empty() {
        let mut reason = if card.stamps >= 6 {
            "累积奖励已领取。".into()
        } else {
            format!(
                "累计签到 {} 周，下一档需要 {} 周。",
                card.stamps,
                if card.stamps < 3 { 3 } else { 6 }
            )
        };
        let sent = [3, 6]
            .into_iter()
            .filter(|&n| card.claimed & (1 << n) != 0)
            .map(|n| {
                let who = card
                    .total_recipients
                    .as_ref()
                    .and_then(|r| r.get((n - 1) as usize))
                    .copied()
                    .unwrap_or(0);
                format!("{n} 格已寄至{}", recipient_name(roster, row, who))
            })
            .collect::<Vec<_>>();
        if !sent.is_empty() {
            reason += &sent.join("、");
            reason += "。";
        }
        return Ok(StampClaim::Reject(reason));
    }
    if document.get("Pending").is_some_and(|p| !p.is_null())
        || !queue_stamp_letters(&mut document, row, now, &letters)?
    {
        return reject("领取未保存，请稍后重试。");
    }
    festival["Weekly03"] = card.wire_record()?;
    document["Festivals"][&row.account_id] = festival;
    Ok(StampClaim::Commit {
        document,
        letters,
        next_total: 0,
    })
}
fn queue_stamp_letters(
    document: &mut Value,
    row: &CharacterRecord,
    now: i64,
    letters: &[(i64, i32)],
) -> Result<bool, StoreError> {
    let Some(expires) = now.checked_add(30 * 86400) else {
        return Ok(false);
    };
    for &(item, count) in letters {
        let id = document["NextId"]
            .as_u64()
            .ok_or(StoreError::InvalidRecord)?;
        let Some(next) = id.checked_add(1) else {
            return Ok(false);
        };
        document["NextId"] = json!(next);
        document["Mails"].as_array_mut().ok_or(StoreError::InvalidRecord)?.push(json!({"Id":id,"ToCharId":row.id,"ToAccount":row.account_id,"Sender":"赛丽亚","Title":"周周惊喜乐开怀","Body":"[周周惊喜乐开怀] 签到奖励已送达，请查收。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":item,"Count":count,"Claimed":false}],"CreatedAt":now,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false}));
    }
    Ok(true)
}
fn item_name(item: i64) -> Result<String, StoreError> {
    Ok(match item {
        490022652..=490022658 => format!("第{}周签到礼盒", item - 490022651),
        490022661 => "Lv100史诗跨界石".into(),
        490022662 => "Lv100史诗自选礼盒 (武器除外)".into(),
        _ => return Err(StoreError::InvalidRecord),
    })
}

pub fn commit_stamp(
    store: &NativeMysqlStore,
    cache: &mut JourneyDocument,
    plan: StampClaim,
    row: &CharacterRecord,
    now: i64,
) -> Result<StampResult, StoreError> {
    match plan {
        StampClaim::Reject(reason) => Ok(StampResult {
            ok: false,
            reason,
            notifications: Vec::new(),
            next_total: 0,
        }),
        StampClaim::Commit {
            document,
            letters,
            next_total,
        } => {
            let Ok(updated) = store.commit_auction_document(cache, document) else {
                return Ok(StampResult::rejected("领取未保存，请稍后重试。"));
            };
            *cache = updated;
            let mut notifications = vec![crate::ordinary3_cards::unread_mail(
                cache.document.as_ref().ok_or(StoreError::InvalidRecord)?,
                row,
                now,
            )?];
            let entries = letters
                .iter()
                .map(|&(item, count)| Ok(format!("{} ×{count}", item_name(item)?)))
                .collect::<Result<Vec<_>, StoreError>>()?;
            if entries.len() == 1 {
                crate::mailbox_commands::activity(
                    &mut notifications,
                    &format!("周周惊喜乐开怀 · {} 已寄到「{}」邮箱", entries[0], row.name),
                    true,
                )?;
            } else {
                for chunk in entries.chunks(3) {
                    crate::mailbox_commands::activity(
                        &mut notifications,
                        &format!(
                            "周周惊喜乐开怀 · 已寄到「{}」邮箱  {}",
                            row.name,
                            chunk.join("、")
                        ),
                        false,
                    )?;
                }
                crate::mailbox_commands::activity_short(
                    &mut notifications,
                    &format!(
                        "周周惊喜乐开怀 · 共 {} 封奖励邮件已寄到「{}」邮箱，明细见消息栏",
                        letters.len(),
                        row.name
                    ),
                )?;
            }
            Ok(StampResult {
                ok: true,
                reason: String::new(),
                notifications,
                next_total,
            })
        }
    }
}

pub struct StampResult {
    pub ok: bool,
    pub reason: String,
    notifications: Vec<EntryPacket>,
    next_total: i32,
}
impl StampResult {
    pub fn rejected(reason: &str) -> Self {
        Self {
            ok: false,
            reason: reason.into(),
            notifications: Vec::new(),
            next_total: 0,
        }
    }
    /// AlarmMailboxAsync suppresses its write error; after transport retirement
    /// CurrentPlayer is false, but the original still attempts C1107 ACK.
    pub fn publish_prefix(
        &self,
        mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
    ) -> std::io::Result<bool> {
        for packet in &self.notifications {
            if packet.opcode == 99 {
                if send(packet).is_err() {
                    return Ok(false);
                }
            } else {
                send(packet)?;
            }
        }
        Ok(true)
    }
    pub fn publish_finish(
        &self,
        current: bool,
        send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.publish_finish_for(1107, &[], current, send)
    }
    pub fn publish_finish_for(
        &self,
        opcode: u16,
        request: &[u8],
        current: bool,
        mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if current {
            let mut notifications = Vec::new();
            if self.ok && self.next_total > 0 {
                crate::mailbox_commands::activity(
                    &mut notifications,
                    &format!(
                        "周周惊喜乐开怀 · 已签到 {} 格，请另点下方的累积签到奖励。",
                        self.next_total
                    ),
                    false,
                )
                .map_err(std::io::Error::other)?;
            }
            if !self.ok {
                crate::mailbox_commands::activity(
                    &mut notifications,
                    &format!("周周惊喜乐开怀 · {}", self.reason),
                    true,
                )
                .map_err(std::io::Error::other)?;
            }
            for p in notifications {
                send(&p)?;
            }
        }
        let body = if opcode == 681 {
            let mut reply = vec![0; if self.ok { 45 } else { 47 }];
            let offset = if self.ok {
                reply[0] = 1;
                1
            } else {
                reply[1..3].copy_from_slice(&19u16.to_le_bytes());
                3
            };
            reply[offset..offset + 4].copy_from_slice(&2208u32.to_le_bytes());
            if (8..=44).contains(&request.len()) && request.len().is_multiple_of(4) {
                reply[offset + 4..offset + request.len()].copy_from_slice(&request[4..]);
            }
            reply
        } else if self.ok {
            vec![1, 0, 0, 0, 0]
        } else {
            vec![0, 1, 0]
        };
        send(&EntryPacket {
            class: 1,
            opcode,
            compressed: false,
            body,
        })
    }
}
