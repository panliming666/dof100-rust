//! Original Journey account facts and its read-only native window. Pickup's
//! document commit follows the already committed role/drop grant; it never
//! changes that earlier result when the later document save fails.
use crate::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::FatigueDay;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct JourneyBook {
    pub version: i64,
    pub day: i32,
    pub week: i32,
    pub login_day: i32,
    pub week_logins: i32,
    pub today_proper: i32,
    pub week_proper: i32,
    pub today_monsters: i32,
    pub week_growth: i32,
    pub week_raids: i32,
    pub dismantled_applied: i64,
    pub last_character: i32,
    pub last_entry: i64,
    pub progress: Option<Vec<i64>>,
    pub taken: Option<Vec<i32>>,
    pub power: i32,
    pub gifts: u32,
    pub period_claims: Option<Vec<Option<String>>>,
}
impl Default for JourneyBook {
    fn default() -> Self {
        Self {
            version: 0,
            day: -1,
            week: -1,
            login_day: -1,
            week_logins: 0,
            today_proper: 0,
            week_proper: 0,
            today_monsters: 0,
            week_growth: 0,
            week_raids: 0,
            dismantled_applied: 0,
            last_character: 0,
            last_entry: 0,
            progress: Some(vec![0; 12]),
            taken: Some(vec![0; 12]),
            power: 0,
            gifts: 0,
            period_claims: Some(Vec::new()),
        }
    }
}
impl JourneyBook {
    pub fn at(&self, day: i32) -> Self {
        let mut result = self.clone();
        if day > result.day {
            result.day = day;
            result.today_proper = 0;
            result.today_monsters = 0;
        }
        let week = day.wrapping_sub(3) / 7;
        if week > result.week {
            result.week = week;
            result.week_logins = 0;
            result.week_proper = 0;
            result.week_growth = 0;
            result.week_raids = 0;
        }
        result
    }
    pub fn readable(&self, day: i32) -> bool {
        self.day <= day
            && (0..i64::MAX).contains(&self.version)
            && self.power >= 0
            && self.taken.as_ref().is_some_and(|values| {
                values.len() == 12 && values.iter().all(|n| (0..=9).contains(n))
            })
            && self
                .progress
                .as_ref()
                .is_some_and(|values| values.len() == 12 && values.iter().all(|n| *n >= 0))
            && self.period_claims.is_some()
            && (self.gifts >> 27) == 0
    }
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct JourneyView {
    pub character: u16,
    pub day: i32,
    pub schedule: i64,
    pub version: i64,
    pub taken: Vec<i32>,
    #[serde(default)]
    pub dismantled: i64,
    #[serde(default)]
    pub refresh: bool,
}
#[derive(Clone, Copy)]
pub struct JourneyContext<'a> {
    pub owner: &'a str,
    pub selected: bool,
    pub current_owner: bool,
    pub visible389: bool,
    pub entered: bool,
    pub forest: bool,
    pub count: i32,
    pub shown: Option<&'a JourneyView>,
}
#[derive(Clone, Copy, Debug)]
pub enum JourneyFact {
    Login,
    Pickup(i64),
    Fatigue,
}
pub struct JourneyChange {
    pub document: Value,
    pub shown: Option<JourneyView>,
    pub version: i64,
}
pub struct JourneyProjection {
    pub change: Option<Value>,
    pub packets: Vec<EntryPacket>,
    pub shown: Option<JourneyView>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishDecision {
    Clear,
    Unchanged,
    Refresh { login: bool },
}
#[derive(Clone, Copy)]
pub struct JourneyPublishContext<'a> {
    pub phase: &'a str,
    pub current_owner: bool,
    pub visible312_389: bool,
    pub shown: Option<&'a JourneyView>,
    pub schedule: i64,
    pub dismantled: i64,
    pub rollover: bool,
}

pub fn service_day(now: i64) -> Result<i32, StoreError> {
    i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719162).map_err(|_| invalid())
}
fn merge(default: &Value, saved: &Value) -> Value {
    match (default.as_object(), saved.as_object()) {
        (Some(default), Some(saved)) => {
            let mut value = default.clone();
            for (key, saved) in saved {
                value.insert(
                    key.clone(),
                    value
                        .get(key)
                        .map_or_else(|| saved.clone(), |default| merge(default, saved)),
                );
            }
            Value::Object(value)
        }
        _ => saved.clone(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ChallengeReward {
    slot: usize,
    goals: Vec<i64>,
    power: Vec<i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PeriodReward {
    slot: usize,
    goal: i32,
    power: i32,
    item: i64,
    count: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct GiftReward {
    slot: usize,
    power: i32,
    item: i64,
    quantity: i32,
}
pub struct JourneyClaimPlan {
    pub document: Value,
    pub points: i32,
    pub total: i32,
    pub letters: Vec<(i64, i32)>,
}
pub struct JourneyClaimContext<'a> {
    pub shown: &'a JourneyView,
    pub schedule: i64,
    pub event: u32,
    pub slot: i32,
    pub now: i64,
}
pub enum JourneyClaim {
    Reject(String),
    Commit(JourneyClaimPlan),
}
pub struct NativeJourneyCatalog {
    equipment: BTreeMap<i64, [i32; 2]>,
    festival: Value,
    auction: Value,
    period_goals: Vec<i32>,
    challenges: Vec<ChallengeReward>,
    period_rewards: Vec<PeriodReward>,
    gifts: Vec<GiftReward>,
    time_goals: Vec<i64>,
    gift_thresholds: Vec<i32>,
    send_all: u16,
}
static PINNED: OnceLock<Result<NativeJourneyCatalog, StoreError>> = OnceLock::new();
impl NativeJourneyCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        PINNED
            .get_or_init(|| {
                let value: Value = serde_json::from_slice(include_bytes!(
                    "../resources/native-entry/journey-catalog.json"
                ))
                .map_err(|_| invalid())?;
                Self::from_metadata(&value)
            })
            .as_ref()
            .map_err(|error| *error)
    }
    pub fn from_metadata(value: &Value) -> Result<Self, StoreError> {
        if value["Schema"] != 1
            || value["Source"] != "panliming666/dof100"
            || value["Branch"] != "dev"
            || value["Commit"] != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        {
            return Err(invalid());
        }
        let equipment: BTreeMap<i64, [i32; 2]> =
            serde_json::from_value(value["Equipment"].clone()).map_err(|_| invalid())?;
        let defaults: JourneyBook =
            serde_json::from_value(value["Book"].clone()).map_err(|_| invalid())?;
        if equipment.len() < 1000
            || equipment.values().any(|row| row[0] < 0)
            || defaults != JourneyBook::default()
            || !value["Festival"].is_object()
            || !value["Auction"].is_object()
        {
            return Err(invalid());
        }
        let tasks = value["Tables"]["PeriodTasks"]
            .as_array()
            .ok_or_else(invalid)?;
        if tasks.len() != 9 {
            return Err(invalid());
        }
        let period_goals = tasks
            .iter()
            .map(|task| {
                task["Goal"]
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(invalid)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let challenges: Vec<ChallengeReward> =
            serde_json::from_value(value["Tables"]["Tasks"].clone()).map_err(|_| invalid())?;
        let period_rewards: Vec<PeriodReward> =
            serde_json::from_value(value["Tables"]["PeriodTasks"].clone())
                .map_err(|_| invalid())?;
        let gifts: Vec<GiftReward> =
            serde_json::from_value(value["Tables"]["Gifts"].clone()).map_err(|_| invalid())?;
        if challenges.len() != 12
            || challenges.iter().enumerate().any(|(i, t)| {
                t.slot != i
                    || t.goals.len() != 9
                    || t.power.len() != 9
                    || t.goals.iter().any(|n| *n <= 0)
                    || t.power.iter().any(|n| *n <= 0)
            })
            || period_rewards.len() != 9
            || period_rewards.iter().enumerate().any(|(i, t)| {
                t.slot != i || t.goal <= 0 || t.power <= 0 || t.item <= 0 || t.count <= 0
            })
            || gifts.len() != 27
            || gifts
                .iter()
                .enumerate()
                .any(|(i, g)| g.slot != i || g.power <= 0 || g.item <= 0 || g.quantity <= 0)
        {
            return Err(invalid());
        }
        let time_goals: Vec<i64> =
            serde_json::from_value(value["Tables"]["Tasks"][6]["Goals"].clone())
                .map_err(|_| invalid())?;
        if time_goals.len() != 9 || time_goals.iter().any(|v| *v <= 0) {
            return Err(invalid());
        }
        let gift_thresholds = value["Tables"]["Gifts"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .filter(|gift| gift["Slot"].as_i64().is_some_and(|slot| slot % 3 == 2))
            .map(|gift| {
                gift["Power"]
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(invalid)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let send_all = value["Tables"]["PowerStepForSendAll"]
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .ok_or_else(invalid)?;
        if gift_thresholds.len() != 9 || send_all != 10 {
            return Err(invalid());
        }
        Ok(Self {
            equipment,
            festival: value["Festival"].clone(),
            auction: value["Auction"].clone(),
            period_goals,
            challenges,
            period_rewards,
            gifts,
            time_goals,
            gift_thresholds,
            send_all,
        })
    }
    pub fn equipment(&self, item: i64) -> (i32, i32) {
        self.equipment
            .get(&item)
            .map_or((-1, -1), |row| (row[0], row[1]))
    }
    pub(crate) fn document(&self, saved: Option<&Value>) -> Result<Value, StoreError> {
        let mut value = match saved {
            None => self.auction.clone(),
            Some(saved) => {
                if !saved.is_object() {
                    return Err(invalid());
                }
                merge(&self.auction, saved)
            }
        };
        for field in ["Listings", "Bids", "Mails", "History"] {
            value[field].as_array().ok_or_else(invalid)?;
        }
        value["Festivals"].as_object().ok_or_else(invalid)?;
        value["NextId"] = json!(value["NextId"].as_u64().ok_or_else(invalid)?.max(1));
        let pool = value["BotGoldPool"].as_i64().ok_or_else(invalid)?;
        let listed = value["BotListedCount"].as_i64().ok_or_else(invalid)?;
        let bought = value["BotBoughtCount"].as_i64().ok_or_else(invalid)?;
        if pool <= 0 && listed == 0 && bought == 0 {
            value["BotGoldPool"] = self.auction["BotGoldPool"].clone();
        }
        Ok(value)
    }
    pub(crate) fn festival(&self, document: &Value, owner: &str) -> Result<Value, StoreError> {
        let saved = document["Festivals"]
            .as_object()
            .ok_or_else(invalid)?
            .get(owner)
            .filter(|saved| !saved.is_null());
        let value = match saved {
            None => self.festival.clone(),
            Some(saved) => {
                if !saved.is_object() {
                    return Err(invalid());
                }
                merge(&self.festival, saved)
            }
        };
        Ok(value)
    }
    pub fn book(&self, document: Option<&Value>, owner: &str) -> Result<JourneyBook, StoreError> {
        let document = self.document(document)?;
        let festival = self.festival(&document, owner)?;
        serde_json::from_value(festival["Journey"].clone()).map_err(|_| invalid())
    }
    fn changed(
        &self,
        mut document: Value,
        mut festival: Value,
        owner: &str,
        book: &JourneyBook,
    ) -> Result<Value, StoreError> {
        festival["Journey"] = serde_json::to_value(book).map_err(|_| invalid())?;
        document["Festivals"]
            .as_object_mut()
            .ok_or_else(invalid)?
            .insert(owner.to_owned(), festival);
        let history = document["History"].as_array_mut().ok_or_else(invalid)?;
        if history.len() > 2000 {
            history.drain(..history.len() - 2000);
        }
        if document.get("Pending").is_some_and(Value::is_null) {
            document
                .as_object_mut()
                .ok_or_else(invalid)?
                .remove("Pending");
        }
        Ok(document)
    }
    /// Original ClaimJourney: initially visible view, account+period+version
    /// guard, claim state and each threshold mail in one document CAS. No
    /// mutation or receipt escapes a failed CAS.
    pub fn plan_claim(
        &self,
        saved: Option<&Value>,
        row: &CharacterRecord,
        context: &JourneyClaimContext<'_>,
    ) -> Result<JourneyClaim, StoreError> {
        let reject = |reason: &str| Ok(JourneyClaim::Reject(reason.to_owned()));
        let stale = "进度已变化，请按刷新后的任务列表领取。";
        let failed = "奖励未保存，请刷新后重试。";
        let document = self.document(saved)?;
        let festival = self.festival(&document, &row.account_id)?;
        let book: JourneyBook =
            serde_json::from_value(festival["Journey"].clone()).map_err(|_| invalid())?;
        let day = service_day(context.now)?;
        let shown = context.shown;
        if row.id != shown.character
            || row.level < 1
            || day != shown.day
            || !book.readable(day)
            || shown.version != book.version
            || shown.schedule != context.schedule
        {
            return reject(stale);
        }
        let mut changed = book.at(day);
        let mut letters = Vec::new();
        let Ok(slot) = usize::try_from(context.slot) else {
            return reject(stale);
        };
        let points = match context.event {
            389 if slot < 12 => {
                let taken = changed.taken.as_mut().ok_or_else(invalid)?;
                let tier = taken[slot] as usize;
                if shown.taken.get(slot) != Some(&taken[slot]) {
                    return reject(stale);
                }
                if tier >= 9 {
                    return reject("该挑战的9档奖励已全部领取。");
                }
                let rule = &self.challenges[slot];
                let value = if slot == 6 {
                    (festival["ExploreTime"]["TotalMs"]
                        .as_i64()
                        .ok_or_else(invalid)?
                        / 1000)
                        .max(0)
                } else {
                    changed.progress.as_ref().ok_or_else(invalid)?[slot]
                };
                if value < rule.goals[tier] {
                    return reject(&if slot == 6 {
                        format!(
                            "还需在线{}分钟才能领取下一档。",
                            (rule.goals[tier] - value + 59) / 60
                        )
                    } else {
                        format!(
                            "第{}档进度为{value}/{}，尚未达标。",
                            tier + 1,
                            rule.goals[tier]
                        )
                    });
                }
                taken[slot] += 1;
                rule.power[tier]
            }
            312 if slot < 9 => {
                let key = if slot < 4 {
                    format!("D{}/{slot}", changed.day)
                } else {
                    format!("W{}/{slot}", changed.week)
                };
                let mut values = [
                    i32::from(changed.login_day == changed.day),
                    changed.today_proper,
                    changed.today_monsters,
                    0,
                    changed.week_logins,
                    changed.week_proper,
                    changed.week_growth,
                    changed.week_raids,
                    0,
                ];
                for i in [0, 1, 2, 4, 5, 6, 7] {
                    if values[i] >= self.period_goals[i] {
                        values[if i < 3 { 3 } else { 8 }] += 1;
                    }
                }
                let claims = changed.period_claims.as_mut().ok_or_else(invalid)?;
                if claims.iter().any(|c| c.as_ref() == Some(&key)) {
                    return reject(if slot < 4 {
                        "今天已领取该任务奖励。"
                    } else {
                        "本周已领取该任务奖励。"
                    });
                }
                let rule = &self.period_rewards[slot];
                if values[slot] < rule.goal {
                    return reject(&format!(
                        "任务进度为{}/{}，尚未达标。",
                        values[slot], rule.goal
                    ));
                }
                claims.push(Some(key));
                letters.push((rule.item, rule.count));
                rule.power
            }
            _ => return reject(stale),
        };
        let Some(power) = changed.power.checked_add(points) else {
            return reject(failed);
        };
        for gift in &self.gifts {
            if gift.power > changed.power
                && gift.power <= power
                && changed.gifts & (1 << gift.slot) == 0
            {
                changed.gifts |= 1 << gift.slot;
                letters.push((gift.item, gift.quantity));
            }
        }
        changed.power = power;
        changed.version += 1;
        if document.get("Pending").is_some_and(|v| !v.is_null()) {
            return reject(failed);
        }
        let mut document = self.changed(document, festival, &row.account_id, &changed)?;
        for &(item, count) in &letters {
            let id = document["NextId"].as_u64().ok_or_else(invalid)?;
            let Some(next) = id.checked_add(1) else {
                return reject(failed);
            };
            document["NextId"] = json!(next);
            let expires = context.now.checked_add(30 * 86400).ok_or_else(invalid)?;
            document["Mails"].as_array_mut().ok_or_else(invalid)?.push(json!({"Id":id,"ToCharId":row.id,"ToAccount":row.account_id,"Sender":"土罐","Title":"阿拉德流浪之旅","Body":"[与土罐携手 阿拉德流浪之旅]活动奖励已送达， 请注意查收。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":item,"Count":count,"Claimed":false}],"CreatedAt":context.now,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false}));
        }
        Ok(JourneyClaim::Commit(JourneyClaimPlan {
            document,
            points,
            total: power,
            letters,
        }))
    }

    /// Source PlayTime.Add, with source transaction boundaries and one
    /// Journey challenge refresh only when its next time goal is reached.
    pub fn plan_explore_time(
        &self,
        saved: Option<&Value>,
        owner: &str,
        start: i64,
        end: i64,
    ) -> Result<(Value, bool), StoreError> {
        let document = self.document(saved)?;
        let mut festival = self.festival(&document, owner)?;
        let book: JourneyBook =
            serde_json::from_value(festival["Journey"].clone()).map_err(|_| invalid())?;
        let old = &festival["ExploreTime"];
        let through = old["Through"].as_i64().ok_or_else(invalid)?;
        let total = old["TotalMs"].as_i64().ok_or_else(invalid)?;
        let old_day = old["Day"].as_i64().ok_or_else(invalid)?;
        let today = old["TodayMs"].as_i64().ok_or_else(invalid)?;
        let day = service_day(end / 1000)?;
        let from = start.max(through);
        let mut due = false;
        if end > from && i64::from(day) >= old_day {
            let boundary =
                (FatigueDay::from_unix_seconds(end / 1000).ordinal() * 86400 - 7200) * 1000;
            let updated = total.checked_add(end - from).ok_or_else(invalid)?;
            let updated_today = (if old_day == i64::from(day) { today } else { 0 })
                .checked_add(end - from.max(boundary))
                .ok_or_else(invalid)?;
            festival["ExploreTime"] =
                json!({"Through":end,"TotalMs":updated,"Day":day,"TodayMs":updated_today});
            if let Some(tier) = book
                .taken
                .as_ref()
                .filter(|v| v.len() == 12)
                .and_then(|v| usize::try_from(v[6]).ok())
                .and_then(|n| self.time_goals.get(n))
            {
                due = total / 1000 < *tier && updated / 1000 >= *tier;
            }
        }
        Ok((self.changed(document, festival, owner, &book)?, due))
    }

    /// Login and Fatigue are the source C4/entry dependencies of normal pickup.
    /// Kill/Clear and reward claims retain their separate admission boundaries.
    pub fn plan_fact(
        &self,
        saved: Option<&Value>,
        row: &CharacterRecord,
        context: &JourneyContext<'_>,
        fact: JourneyFact,
        now: i64,
    ) -> Result<Option<JourneyChange>, StoreError> {
        if context.count <= 0
            || !context.selected
            || !context.current_owner
            || row.level < 1
            || row.account_id != context.owner
            || !context.visible389
        {
            return Ok(None);
        }
        let rarity = match fact {
            JourneyFact::Pickup(item) => {
                if context.forest || !context.entered || item < 0 {
                    return Ok(None);
                }
                if item == 0 {
                    None
                } else {
                    let (slot, rarity) = self.equipment(item);
                    if slot < 0 {
                        return Ok(None);
                    }
                    Some(rarity)
                }
            }
            _ => None,
        };
        let document = self.document(saved)?;
        let festival = self.festival(&document, &row.account_id)?;
        let book: JourneyBook =
            serde_json::from_value(festival["Journey"].clone()).map_err(|_| invalid())?;
        let day = service_day(now)?;
        if day < book.day
            || book.progress.as_ref().is_none_or(|p| p.len() != 12)
            || book.taken.as_ref().is_none_or(|p| p.len() != 12)
            || book.version == i64::MAX
        {
            return Ok(None);
        }
        let mut updated = book.at(day);
        let progress = updated.progress.as_mut().ok_or_else(invalid)?;
        match fact {
            JourneyFact::Login => {
                if updated.login_day == day {
                    return Ok(None);
                }
                progress[0] = progress[0].wrapping_add(1);
                updated.login_day = day;
                updated.week_logins = updated.week_logins.wrapping_add(1);
            }
            JourneyFact::Fatigue => {
                progress[5] = progress[5].wrapping_add(i64::from(context.count));
            }
            JourneyFact::Pickup(item) => {
                if item == 0 {
                    progress[7] = progress[7].wrapping_add(1);
                } else {
                    progress[10] = progress[10].wrapping_add(1);
                    progress[3] = progress[3].wrapping_add(match rarity {
                        Some(4) => 1,
                        Some(7) => 10,
                        _ => 0,
                    });
                }
            }
        }
        updated.version = updated.version.checked_add(1).ok_or_else(invalid)?;
        if document
            .get("Pending")
            .is_some_and(|pending| !pending.is_null())
        {
            return Ok(None);
        }
        let mut shown = context.shown.cloned();
        if let Some(view) = shown.as_mut()
            && view.character == row.id
            && !view.refresh
        {
            view.refresh = true;
        }
        Ok(Some(JourneyChange {
            document: self.changed(document, festival, &row.account_id, &updated)?,
            shown,
            version: updated.version,
        }))
    }
    /// Projection after any required login fact has completed. If `change` is
    /// present, commit it first; a failed disassembly sync publishes no packets
    /// and keeps Shown cleared, matching the source publisher.
    pub fn projection(
        &self,
        saved: Option<&Value>,
        row: &CharacterRecord,
        now: i64,
        schedule: i64,
        dismantled: i64,
    ) -> Result<JourneyProjection, StoreError> {
        let document = self.document(saved)?;
        let festival = self.festival(&document, &row.account_id)?;
        let mut book: JourneyBook =
            serde_json::from_value(festival["Journey"].clone()).map_err(|_| invalid())?;
        let day = service_day(now)?;
        let empty = || JourneyProjection {
            change: None,
            packets: Vec::new(),
            shown: None,
        };
        if !book.readable(day) {
            return Ok(empty());
        }
        let mut change = None;
        if book.dismantled_applied >= 0 && dismantled > book.dismantled_applied {
            let added = dismantled - book.dismantled_applied;
            let progress = book.progress.as_mut().ok_or_else(invalid)?;
            if progress[11] > i64::MAX - added {
                return Ok(empty());
            }
            progress[11] += added;
            book.dismantled_applied = dismantled;
            book.version = book.version.wrapping_add(1);
            if document
                .get("Pending")
                .is_some_and(|pending| !pending.is_null())
            {
                return Ok(empty());
            }
            change = Some(self.changed(document, festival.clone(), &row.account_id, &book)?);
        }
        let current = book.at(day);
        let taken = book.taken.as_ref().ok_or_else(invalid)?;
        let progress = book.progress.as_ref().ok_or_else(invalid)?;
        let mut values = [
            i32::from(current.login_day == current.day),
            current.today_proper,
            current.today_monsters,
            0,
            current.week_logins,
            current.week_proper,
            current.week_growth,
            current.week_raids,
            0,
        ];
        for index in [0, 1, 2, 4, 5, 6, 7] {
            if values[index] >= self.period_goals[index] {
                values[if index < 3 { 3 } else { 8 }] += 1;
            }
        }
        let claims = current.period_claims.as_ref().ok_or_else(invalid)?;
        let mut regular = vec![9];
        for (index, value) in values.into_iter().enumerate() {
            let key = if index < 4 {
                format!("D{}/{index}", current.day)
            } else {
                format!("W{}/{index}", current.week)
            };
            regular.push(index as u8);
            regular.push(u8::from(
                claims.iter().any(|claim| claim.as_ref() == Some(&key)),
            ));
            regular.extend((value.clamp(0, i32::from(u16::MAX)) as u16).to_le_bytes());
        }
        let mut challenges = Vec::with_capacity(78);
        challenges.extend((book.power as u32).to_le_bytes());
        let level = 1 + self
            .gift_thresholds
            .iter()
            .filter(|&&power| book.power >= power)
            .count();
        challenges.extend((level.min(usize::from(self.send_all)) as u16).to_le_bytes());
        let online = festival["ExploreTime"]["TotalMs"]
            .as_i64()
            .ok_or_else(invalid)?
            / 1000;
        for index in 0..12 {
            let value = if index == 6 {
                online.max(0)
            } else {
                progress[index]
            };
            challenges.extend((value.min(i64::from(i32::MAX)) as u32).to_le_bytes());
            challenges.extend((taken[index] as u16).to_le_bytes());
        }
        Ok(JourneyProjection {
            change,
            packets: vec![
                EntryPacket {
                    class: 0,
                    opcode: 1292,
                    body: regular,
                    compressed: false,
                },
                EntryPacket {
                    class: 0,
                    opcode: 1785,
                    body: challenges,
                    compressed: false,
                },
            ],
            shown: Some(JourneyView {
                character: row.id,
                day,
                schedule,
                version: current.version,
                taken: current.taken.ok_or_else(invalid)?,
                dismantled: current.dismantled_applied,
                refresh: false,
            }),
        })
    }
}
pub fn plan_pickup(
    document: Option<&Value>,
    row: &CharacterRecord,
    context: &JourneyContext<'_>,
    item: i64,
    now: i64,
) -> Result<Option<JourneyChange>, StoreError> {
    NativeJourneyCatalog::pinned()?.plan_fact(
        document,
        row,
        context,
        JourneyFact::Pickup(item),
        now,
    )
}
pub fn publish_decision(
    row: Option<&CharacterRecord>,
    context: &JourneyPublishContext<'_>,
    now: i64,
) -> Result<PublishDecision, StoreError> {
    let JourneyPublishContext {
        phase,
        current_owner,
        visible312_389,
        shown,
        schedule,
        dismantled,
        rollover,
    } = *context;
    let Some(row) =
        row.filter(|row| row.level >= 1 && phase == "Town" && current_owner && visible312_389)
    else {
        return Ok(PublishDecision::Clear);
    };
    let day = service_day(now)?;
    let same = shown.is_some_and(|view| {
        view.character == row.id && view.day == day && view.schedule == schedule
    });
    Ok(
        if rollover
            && same
            && shown.is_some_and(|view| !view.refresh && view.dismantled >= dismantled)
        {
            PublishDecision::Unchanged
        } else {
            PublishDecision::Refresh {
                login: rollover && !same,
            }
        },
    )
}

#[cfg(test)]
mod detached_source_calendar_boundaries {
    use super::*;

    #[test]
    fn observed_day_and_thursday_week_reset_only_the_source_period_fields() {
        // Detached existing-history arithmetic; no real clock or owner.
        // For the original (day - 3) / 7, 740001 opens the next week.
        let prior = JourneyBook {
            version: 17,
            day: 739_999,
            week: 105_713,
            login_day: 739_999,
            today_proper: 2,
            today_monsters: 3,
            week_logins: 4,
            week_proper: 5,
            week_growth: 6,
            dismantled_applied: 8,
            progress: Some(vec![i64::MAX; 12]),
            taken: Some(vec![9; 12]),
            power: i32::MAX,
            gifts: (1u32 << 27) - 1,
            period_claims: Some(vec![Some("D739999/0".to_owned())]),
            ..JourneyBook::default()
        };
        assert!(prior.readable(prior.day));
        assert_eq!(prior.at(prior.day), prior);

        let mut daily = prior.clone();
        daily.day = 740_000;
        daily.today_proper = 0;
        daily.today_monsters = 0;
        assert_eq!(prior.at(740_000), daily);

        let mut weekly = daily.clone();
        weekly.day = 740_001;
        weekly.week = 105_714;
        weekly.week_logins = 0;
        weekly.week_proper = 0;
        weekly.week_growth = 0;
        assert_eq!(daily.at(740_001), weekly);
        assert_eq!(prior.at(740_001), weekly);
        assert_eq!(weekly.at(740_001), weekly);
        // Source refuses reading a future-dated book; At alone does not
        // rewind its observed period.
        assert!(!weekly.readable(740_000));
        assert_eq!(weekly.at(740_000), weekly);
    }

    #[test]
    fn observed_challenge_readability_preserves_source_integer_boundaries() {
        let day = 740_001;
        let valid = JourneyBook {
            day,
            version: i64::MAX - 1,
            power: i32::MAX,
            progress: Some(vec![i64::MAX; 12]),
            taken: Some(vec![9; 12]),
            gifts: (1u32 << 27) - 1,
            ..JourneyBook::default()
        };
        assert!(valid.readable(day));
        let mut wrong = valid.clone();
        wrong.version = i64::MAX;
        assert!(!wrong.readable(day));
        let mut wrong = valid.clone();
        wrong.progress.as_mut().unwrap()[11] = -1;
        assert!(!wrong.readable(day));
        let mut wrong = valid.clone();
        wrong.taken.as_mut().unwrap()[11] = 10;
        assert!(!wrong.readable(day));
        let mut wrong = valid.clone();
        wrong.gifts |= 1u32 << 27;
        assert!(!wrong.readable(day));
        let mut wrong = valid.clone();
        wrong.power = -1;
        assert!(!wrong.readable(day));
    }
}
