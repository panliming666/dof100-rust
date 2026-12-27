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
