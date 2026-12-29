//! Original AdventureAccount defaults and period/login updates. Unknown data survives.
use crate::store::{StoreError, fatigue_day};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::FatigueDay;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub fn weekly_dungeons_body(account: &Value) -> Result<[u8; 5], StoreError> {
    const DEFAULT: [u8; 5] = [27, 26, 19, 22, 24];
    let Some(stored) = account.get("WeeklyDungeons").filter(|v| !v.is_null()) else {
        return Ok(DEFAULT);
    };
    let bytes = STANDARD
        .decode(stored.as_str().ok_or_else(invalid)?)
        .map_err(|_| invalid())?;
    if !valid_weekly_dungeons_selection(&bytes) {
        return Ok(DEFAULT);
    }
    bytes.try_into().map_err(|_| invalid())
}
pub(crate) fn valid_weekly_dungeons_selection(bytes: &[u8]) -> bool {
    let mut seen = BTreeSet::new();
    bytes.len() == 5
        && bytes
            .iter()
            .all(|&id| id == 255 || matches!(id,0|1|4|6..=15|17|19..=27) && seen.insert(id))
}
fn int(value: &Value, name: &str) -> Result<i32, StoreError> {
    value
        .get(name)
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)
}
fn ulong(value: &Value, name: &str) -> Result<u64, StoreError> {
    value
        .get(name)
        .map_or(Some(0), Value::as_u64)
        .ok_or_else(invalid)
}
fn overlay(defaults: &mut Value, input: &Value) -> Result<(), StoreError> {
    let target = defaults.as_object_mut().ok_or_else(invalid)?;
    for (key, value) in input.as_object().ok_or_else(invalid)? {
        target.insert(key.clone(), value.clone());
    }
    Ok(())
}
pub fn normalized_account(input: Option<&Value>, now: i64) -> Result<Value, StoreError> {
    if !(0..=253_402_271_999).contains(&now) {
        return Err(invalid());
    }
    let mut result: Value = serde_json::from_str(r#"{
        "Retired":0,"Extra":0,"Capsule":0,"Display":null,"CapsuleWeek":0,"Redeemed":0,
        "Settled":0,"Crystals":0,"Month":0,"Purchases":null,"LoginDay":0,"LoginDays":0,"CreatedDate":0,
        "MasteryByCharacter":null,"Glory":0,"Coins":0,"ChallengeState":"","AradState":"","Materials":{},
        "Record":{"Recommended":0,"Fiend":0,"Prey":0,"Sirocco":0,"Ozma":0},"WeeklyDungeons":null,
        "FeaturedChallenge":0,"EliteState":"","RevelationWeek":-1,"RevelationRewards":0,"SongWeek":"",
        "SongEarned":0,"RevelationEntries":-1,"HopeAlbumWeek":"","PalacePurchases":null,"TreeQuests":0,
        "SanctuaryQuests":0,"SanctuaryDay":-1,"SanctuaryEntries":0,"SanctuaryKills":0,"NeoQuests":0,
        "Expedition":null,"Emotes":null,"FestivalRaidWins":null,"RecommendedWins":null,"JourneyDismantled":0,"EpicPieces":null,"UniqueGauge":0
    }"#).map_err(|_| invalid())?;
    if let Some(input) = input {
        overlay(&mut result, input)?;
    }
    let mut materials = json!({"EventTicket":0,"SpecialTicket":0,"Ticket":0,"Gem":0,"OtherGem":0,"Undying":0,"CompassA":0,"CompassS":0,"CompassSS":0,"CompassSSS":0,"Festival":{}});
    overlay(&mut materials, &result["Materials"])?;
    let mut festival = json!({"Leaves":0,"Opal":0,"Emerald":0,"Topaz":0,"Sapphire":0,"Ruby":0,"Amethyst":0,"Diamond":0,"DanjinCoin":0,"PixelPieces":0,"AnniversarySeals":0,"ChaosSeals":0,"PandaCoin":0,"BambooCoin":0,"JarFragment":0,"SanctuaryMark":0,"DestinyOwned":0,"WorldTreeFruit":0,"NeoEssence":0,"NeoFragments":0});
    overlay(&mut festival, &materials["Festival"])?;
    materials["Festival"] = festival;
    let day = FatigueDay::from_unix_seconds(now).ordinal();
    let date = fatigue_day(day).parse::<i32>().map_err(|_| invalid())?;
    let month = date / 100;
    let week = i32::try_from((day - FatigueDay::from_unix_seconds(1_519_257_600).ordinal()) / 7)
        .map_err(|_| invalid())?;
    if int(&result, "CapsuleWeek")? != week {
        result["Capsule"] = json!(0);
        result["CapsuleWeek"] = json!(week);
    }
    if int(&result, "Month")? != month {
        result["Month"] = json!(month);
        result["Purchases"] = Value::Null;
        result["Glory"] = json!(0);
        result["Coins"] = json!(0);
        materials["Gem"] = json!(0);
        materials["OtherGem"] = json!(0);
    }
    result["Materials"] = materials;
    Ok(result)
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub(crate) struct ChallengeLedger {
    pub(crate) counts: BTreeMap<i32, i32>,
    pub(crate) finished: BTreeMap<i32, i32>,
    pub(crate) claimed: BTreeSet<i32>,
    pub(crate) distinct: BTreeMap<i32, BTreeSet<i32>>,
    pub(crate) daily_day: i32,
    pub(crate) daily_streak: i32,
    pub(crate) gathering_teams: BTreeMap<i32, BTreeSet<i32>>,
    pub(crate) gathering_week: i32,
    pub(crate) gathering_streak: i32,
    #[serde(flatten)]
    other: BTreeMap<String, Value>,
}
impl ChallengeLedger {
    /// Source Dictionary updates retain insertion order when the ledger JSON
    /// string is serialized again. New fact IDs follow the catalog's order.
    pub(crate) fn serialize_with_order(&self, original: &str) -> Result<String, StoreError> {
        let mut encoded: Value = if original.is_empty() {
            json!({})
        } else {
            serde_json::from_str(original).map_err(|_| invalid())?
        };
        if encoded.is_null() {
            encoded = json!({});
        }
        let defaults = serde_json::to_value(self).map_err(|_| invalid())?;
        for (name, values) in [("Counts", &self.counts), ("Finished", &self.finished)] {
            let mut ordered = serde_json::Map::new();
            if let Some(old) = encoded.get(name).and_then(Value::as_object) {
                for key in old.keys() {
                    let id = key.parse::<i32>().map_err(|_| invalid())?;
                    if let Some(value) = values.get(&id) {
                        ordered.insert(id.to_string(), json!(value));
                    }
                }
            }
            for (id, value) in values {
                ordered
                    .entry(id.to_string())
                    .or_insert_with(|| json!(value));
            }
            encoded[name] = Value::Object(ordered);
        }
        let fields = encoded.as_object_mut().ok_or_else(invalid)?;
        for (key, value) in defaults.as_object().ok_or_else(invalid)? {
            fields.entry(key.clone()).or_insert_with(|| value.clone());
        }
        Ok(encoded.to_string())
    }
    pub(crate) fn read_native(text: &str) -> Result<Self, StoreError> {
        if text.is_empty() {
            Ok(Self::default())
        } else {
            serde_json::from_str::<Option<Self>>(text)
                .map_err(|_| invalid())
                .map(Option::unwrap_or_default)
        }
    }
    pub(crate) fn observe(&mut self, id: i32, goal: i32, value: i32, at: i32) -> bool {
        if self.finished.contains_key(&id) {
            return false;
        }
        let count = value.clamp(0, goal);
        let mut changed = self.counts.get(&id).copied().unwrap_or(0) != count;
        if changed {
            if count == 0 {
                self.counts.remove(&id);
            } else {
                self.counts.insert(id, count);
            }
        }
        if count == goal {
            self.finished.insert(id, at);
            changed = true;
        }
        changed
    }
}
/// SaveAdventureData's original income/capsule/login bookkeeping, without reward grants.
pub fn account_challenges(
    previous: Option<&Value>,
    next: &Value,
    now: i64,
) -> Result<Value, StoreError> {
    let old_coins = if let Some(old) = previous {
        if int(old, "Month")? == int(next, "Month")? {
            int(old, "Coins")?
        } else {
            0
        }
    } else {
        0
    };
    let coins = int(next, "Coins")?
        .checked_sub(old_coins)
        .ok_or_else(invalid)?;
    let capsules = i32::try_from(ulong(next, "Capsule")? / 11_691_495).map_err(|_| invalid())?;
    let old_capsules = previous
        .map(|old| ulong(old, "Capsule"))
        .transpose()?
        .unwrap_or(0)
        / 11_691_495;
    let days = int(next, "LoginDays")?;
    let old_days = previous
        .map(|old| int(old, "LoginDays"))
        .transpose()?
        .unwrap_or(0);
    if coins <= 0
        && u64::try_from(capsules).map_err(|_| invalid())? == old_capsules
        && days == old_days
    {
        return Ok(next.clone());
    }
    let text = next["ChallengeState"].as_str().ok_or_else(invalid)?;
    let mut ledger = ChallengeLedger::read_native(text)?;
    let at = i32::try_from(now).map_err(|_| invalid())?;
    let mut changed = false;
    changed |= ledger.observe(57, 10, capsules, at);
    for (id, goal) in [(61, 100), (62, 200), (63, 300), (64, 500), (65, 1000)] {
        changed |= ledger.observe(id, goal, days, at);
    }
    if coins > 0 {
        for (id, goal) in [(66, 1000), (67, 2000), (68, 5000), (69, 10000), (70, 20000)] {
            let count = ledger.counts.get(&id).copied().unwrap_or(0);
            changed |= ledger.observe(
                id,
                goal,
                (i64::from(count) + i64::from(coins)).min(i64::from(goal)) as i32,
                at,
            );
        }
    }
    let mut result = next.clone();
    if changed {
        result["ChallengeState"] = json!(ledger.serialize_with_order(text)?);
    }
    Ok(result)
}
pub fn note_login(previous: Option<&Value>, now: i64) -> Result<Value, StoreError> {
    let mut next = normalized_account(previous, now)?;
    let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .map_err(|_| invalid())?;
    let day = int(&next, "LoginDay")?;
    if day >= today {
        return Ok(next);
    }
    let days = if day == today - 1 {
        int(&next, "LoginDays")?
            .checked_add(1)
            .ok_or_else(invalid)?
    } else {
        1
    };
    next["LoginDay"] = json!(today);
    next["LoginDays"] = json!(days);
    account_challenges(previous, &next, now)
}
