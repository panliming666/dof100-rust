//! Original classic-jar reward placement, separate from the event-615 shop.
//! A rejected complete reward leaves the caller's edit intact for one mail.
pub mod journal;
pub mod publication;
pub mod session;
pub mod transport;

/// Typed ClassicBatch/LuckyResult/Loot read only. A stale or empty batch is
/// still readable; reminder eligibility is a separate source predicate.
pub fn readable_batch(value: &Value) -> Result<(), StoreError> {
    fn integer(
        map: &serde_json::Map<String, Value>,
        key: &str,
        narrow: bool,
    ) -> Result<(), StoreError> {
        if let Some(value) = map.get(key) {
            let number = value.as_i64().ok_or_else(invalid)?;
            if narrow && i32::try_from(number).is_err() {
                return Err(invalid());
            }
        }
        Ok(())
    }
    if value.is_null() {
        return Ok(());
    }
    let map = value.as_object().ok_or_else(invalid)?;
    integer(map, "Character", true)?;
    integer(map, "Revision", false)?;
    integer(map, "BagRewards", true)?;
    if let Some(ids) = map.get("MailIds").filter(|v| !v.is_null()) {
        for id in ids.as_array().ok_or_else(invalid)? {
            id.as_u64().ok_or_else(invalid)?;
        }
    }
    if let Some(draws) = map.get("Draws").filter(|v| !v.is_null()) {
        for draw in draws.as_array().ok_or_else(invalid)? {
            if draw.is_null() {
                continue;
            }
            let row = draw.as_object().ok_or_else(invalid)?;
            if row
                .get("Grade")
                .is_some_and(|v| !v.is_null() && !v.is_string())
            {
                return Err(invalid());
            }
            for key in ["Goods", "Item"] {
                if let Some(loot) = row.get(key).filter(|v| !v.is_null()) {
                    let loot = loot.as_object().ok_or_else(invalid)?;
                    integer(loot, "Item", false)?;
                    for key in ["Count", "Weight", "Flag"] {
                        integer(loot, key, true)?;
                    }
                }
            }
        }
    }
    Ok(())
}
use crate::{
    period_inventory,
    store::{CharacterRecord, StoreError},
    tutorial_flags,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

pub const JAR: i64 = 490_711_015;
pub const EVENT: u16 = 2636;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Request {
    pub mode: u8,
    pub slot: u16,
}
pub fn read(body: &[u8]) -> Option<Request> {
    (body.len() == 20
        && body[13] <= 1
        && u32::from_le_bytes(body[16..20].try_into().ok()?) == JAR as u32)
        .then(|| Request {
            mode: body[13],
            slot: u16::from_le_bytes([body[14], body[15]]),
        })
}
impl Request {
    pub fn count(self) -> usize {
        if self.mode == 0 { 1 } else { 10 }
    }
}
/// Original FestivalExchange's exact classic cost, including the selected
/// source stack first and a ten-jar price spread across other unlocked stacks.
/// This is a receipt plan; it does not save, prune switch state, or draw.
pub fn debit(
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if request.mode > 1 {
        return Ok(None);
    }
    let mut state = row.state()?;
    let original = state.clone();
    let end = 96 + tutorial_flags::expansion(&state);
    let allowed = |slot| (3..=8).contains(&slot) || (65..=end).contains(&slot);
    let slot = i32::from(request.slot);
    if !allowed(slot) || tutorial_flags::locked(&state, slot) {
        return Ok(None);
    }
    let mut bag = period_inventory::effective_inventory(&state, now);
    if bag.iter().filter(|old| old.0 == slot).count() != 1
        || !bag
            .iter()
            .any(|old| old.0 == slot && old.1 == JAR && old.2 > 0)
    {
        return Ok(None);
    }
    let mut sources = bag
        .iter()
        .filter(|old| old.1 == JAR && old.2 > 0 && (request.mode == 1 || old.0 == slot))
        .copied()
        .collect::<Vec<_>>();
    sources.sort_by_key(|old| (old.0 != slot, old.0));
    let mut need = request.count() as i64;
    let mut lines = Vec::new();
    for old in sources {
        if tutorial_flags::locked(&state, old.0) || !allowed(old.0) {
            continue;
        }
        let take = need.min(old.2);
        lines.push((old.0, take));
        need -= take;
        if need == 0 {
            break;
        }
    }
    if need != 0 {
        return Ok(None);
    }
    let mut seen = BTreeSet::new();
    for (slot, take) in lines {
        if !seen.insert(slot) || bag.iter().filter(|old| old.0 == slot).count() != 1 {
            return Ok(None);
        }
        let Some(index) = bag
            .iter()
            .position(|old| old.0 == slot && old.1 == JAR && old.2 >= take)
        else {
            return Ok(None);
        };
        bag[index].2 -= take;
        if bag[index].2 == 0 {
            bag.remove(index);
            if !tutorial_flags::clear_position(&mut state, &original, slot, false, now) {
                return Ok(None);
            }
        }
    }
    // No new item can enter through this debit; every remaining copy already
    // belongs to GetInventory(row). The original receipt roundtrip is strict.
    tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)
}
fn catalog() -> Result<&'static Value, StoreError> {
    static TABLE: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            let value: Value = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/jar-request-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if value["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
                || value["Classic"]["Rewards"]
                    .as_array()
                    .is_none_or(|r| r.len() != 53)
            {
                return Err(invalid());
            }
            Ok(value)
        })
        .as_ref()
        .map_err(|e| *e)
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Reward {
    pub item: i64,
    pub count: i32,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Loot {
    pub item: i64,
    pub count: i32,
    pub weight: i32,
    pub flag: i32,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Draw {
    pub grade: String,
    pub goods: Loot,
    pub item: Loot,
}
fn weight_pick<'a>(
    entries: &'a [Value],
    random: &mut impl crate::ordinary3_combat::LootRandom,
) -> Result<&'a Value, StoreError> {
    let total = entries
        .iter()
        .try_fold(0i64, |sum, entry| {
            sum.checked_add(entry["Weight"].as_i64().filter(|n| *n > 0)?)
        })
        .ok_or_else(invalid)?;
    let mut pick = random.draw(crate::ordinary3_combat::DrawKind::NextMax, 0, total)?;
    if !(0..total).contains(&pick) {
        return Err(invalid());
    }
    for entry in entries {
        pick -= entry["Weight"].as_i64().ok_or_else(invalid)?;
        if pick < 0 {
            return Ok(entry);
        }
    }
    Err(invalid())
}
/// Three independent original weighted selections per paid jar, in source
/// order: grade, goods, that grade's item. Repeated weighted rows stay distinct.
pub fn roll_with_random(
    count: usize,
    random: &mut impl crate::ordinary3_combat::LootRandom,
) -> Result<Vec<Draw>, StoreError> {
    if !matches!(count, 1 | 10) {
        return Ok(Vec::new());
    }
    let table = &catalog()?["Classic"];
    let grades = table["Grades"].as_array().ok_or_else(invalid)?;
    let goods = table["Goods"].as_array().ok_or_else(invalid)?;
    let mut draws = Vec::with_capacity(count);
    for _ in 0..count {
        let grade = weight_pick(grades, random)?;
        let goods = weight_pick(goods, random)?;
        let item = weight_pick(grade["Items"].as_array().ok_or_else(invalid)?, random)?;
        draws.push(Draw {
            grade: grade["Name"].as_str().ok_or_else(invalid)?.to_owned(),
            goods: serde_json::from_value(goods.clone()).map_err(|_| invalid())?,
            item: serde_json::from_value(item.clone()).map_err(|_| invalid())?,
        });
    }
    Ok(draws)
}
pub fn roll(count: usize) -> Result<Vec<Draw>, StoreError> {
    roll_with_random(count, &mut crate::ordinary3_combat::TrustedLootRandom)
}
fn grade_code(grade: &str) -> Result<u8, StoreError> {
    match grade {
        "b" => Ok(1),
        "a" => Ok(2),
        "s" => Ok(3),
        _ => Err(invalid()),
    }
}
fn matches_reward(pool: &Value, reward: &Loot) -> bool {
    pool.as_array().is_some_and(|entries| {
        entries.iter().any(|entry| {
            entry["Item"].as_i64() == Some(reward.item)
                && entry["Count"].as_i64() == Some(i64::from(reward.count))
                && entry["Weight"].as_i64() == Some(i64::from(reward.weight))
                && entry["Flag"].as_i64() == Some(i64::from(reward.flag))
        })
    })
}
pub fn validate_draws(draws: &[Draw]) -> Result<(), StoreError> {
    if !matches!(draws.len(), 1 | 10) {
        return Err(invalid());
    }
    let table = &catalog()?["Classic"];
    for draw in draws {
        grade_code(&draw.grade)?;
        let grade = table["Grades"]
            .as_array()
            .ok_or_else(invalid)?
            .iter()
            .find(|g| g["Name"].as_str() == Some(&draw.grade))
            .ok_or_else(invalid)?;
        if !matches_reward(&table["Goods"], &draw.goods)
            || !matches_reward(&grade["Items"], &draw.item)
        {
            return Err(invalid());
        }
    }
    Ok(())
}
/// Builds only the already committed batch; it never draws again. The native
/// result always reserves ten rows, including a single-jar purchase.
pub fn reply(mode: u8, draws: &[Draw]) -> Result<Vec<u8>, StoreError> {
    if mode > 1 || draws.len() != if mode == 0 { 1 } else { 10 } {
        return Err(invalid());
    }
    validate_draws(draws)?;
    let mut body = vec![0; 176];
    body[0] = 1;
    body[1] = mode;
    for (i, draw) in draws.iter().enumerate() {
        let pos = 6 + i * 17;
        body[pos] = grade_code(&draw.grade)?;
        body[pos + 1..pos + 5].copy_from_slice(
            &u32::try_from(draw.goods.item)
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        body[pos + 5..pos + 9].copy_from_slice(
            &u32::try_from(draw.item.item)
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        body[pos + 9..pos + 13].copy_from_slice(&draw.goods.count.to_le_bytes());
        body[pos + 13..pos + 17].copy_from_slice(&draw.item.count.to_le_bytes());
    }
    Ok(body)
}
pub struct Distribution {
    pub character: CharacterRecord,
    pub letters: Vec<Reward>,
    pub bag_rewards: usize,
}
pub fn distribute(
    row: &CharacterRecord,
    draws: &[Draw],
    now: i64,
) -> Result<Distribution, StoreError> {
    validate_draws(draws)?;
    let mut result = Distribution {
        character: row.clone(),
        letters: Vec::new(),
        bag_rewards: 0,
    };
    for draw in draws {
        for gift in [&draw.goods, &draw.item] {
            if let Some(after) = place_reward(&result.character, gift.item, gift.count, now)? {
                result.character = after;
                result.bag_rewards += 1;
            } else {
                result.letters.push(Reward {
                    item: gift.item,
                    count: gift.count,
                });
            }
        }
    }
    debug_assert_eq!(result.bag_rewards + result.letters.len(), draws.len() * 2);
    Ok(result)
}
/// The 53 actual reward templates contain only ordinary stackable 65/121
/// categories, all untimed and below mythology. Other catalogs remain scoped
/// to their own receipt writers rather than acquiring this authorization.
pub fn place_reward(
    row: &CharacterRecord,
    item: i64,
    count: i32,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    place_with_policy(row, item, count, now, !crate::campaign86::k_profile())
}

/// A journal letter holds exactly one roll, never a user-specified stack.
pub(crate) fn mail_reward(item: i64, count: i64) -> bool {
    let Ok(table) = catalog() else { return false };
    let classic = &table["Classic"];
    let contains = |pool: &Value| {
        pool.as_array().is_some_and(|rows| {
            rows.iter()
                .any(|r| r["Item"].as_i64() == Some(item) && r["Count"].as_i64() == Some(count))
        })
    };
    count > 0
        && (contains(&classic["Goods"])
            || classic["Grades"]
                .as_array()
                .is_some_and(|grades| grades.iter().any(|g| contains(&g["Items"]))))
}

fn reward_rule(item: i64) -> Option<&'static Value> {
    catalog().ok()?["Classic"]["Rewards"]
        .as_array()?
        .iter()
        .find(|r| r["Item"].as_i64() == Some(item))
}

pub(crate) fn reward_start(item: i64) -> Option<i32> {
    i32::try_from(reward_rule(item)?["Start"].as_i64()?).ok()
}

pub(crate) fn consumable_cap(item: i64) -> Option<i64> {
    let rule = reward_rule(item)?;
    if rule["Start"] != 65 || rule["Single"] != false {
        return None;
    }
    rule["Stack"].as_i64().filter(|cap| *cap > 0)
}

fn place_with_policy(
    row: &CharacterRecord,
    item: i64,
    count: i32,
    now: i64,
    allocate_quick_slot: bool,
) -> Result<Option<CharacterRecord>, StoreError> {
    let rule = reward_rule(item).ok_or_else(invalid)?;
    if count <= 0 {
        return Ok(None);
    }
    let start =
        i32::try_from(rule["Start"].as_i64().ok_or_else(invalid)?).map_err(|_| invalid())?;
    let category_end =
        i32::try_from(rule["End"].as_i64().ok_or_else(invalid)?).map_err(|_| invalid())?;
    let cap = rule["Stack"].as_i64().ok_or_else(invalid)?;
    if !matches!(start, 65 | 121)
        || rule["Single"] != false
        || rule["PetKnown"] != false
        || rule["AvatarSlot"] != -1
        || period_inventory::voucher_days(item) != 0
    {
        return Err(invalid());
    }
    if i64::from(count) > cap {
        return Ok(None);
    }
    let state = row.state()?;
    let end = category_end.min(start + 31 + tutorial_flags::expansion(&state));
    let mut bag = period_inventory::effective_inventory(&state, now);
    let merge = bag.iter().position(|old| {
        old.1 == item
            && old.2 <= cap - i64::from(count)
            && !tutorial_flags::locked(&state, old.0)
            && ((start..=end).contains(&old.0) || start == 65 && (3..=8).contains(&old.0))
    });
    if let Some(index) = merge {
        bag[index].2 += i64::from(count)
    } else {
        let mut used = bag.iter().map(|i| i.0).collect::<BTreeSet<_>>();
        if used.len() != bag.len() {
            return Ok(None);
        }
        for slot in start..=end {
            if tutorial_flags::locked(&state, slot) {
                used.insert(slot);
            }
        }
        if start == 65 {
            for slot in 3..=8 {
                if tutorial_flags::locked(&state, slot) {
                    used.insert(slot);
                }
            }
        }
        let slot = (start..=end).find(|slot| !used.contains(slot)).or_else(|| {
            (allocate_quick_slot && start == 65)
                .then(|| (3..=8).find(|slot| !used.contains(slot)))
                .flatten()
        });
        let Some(slot) = slot else { return Ok(None) };
        bag.push((slot, item, i64::from(count)));
    }
    tutorial_flags::write_received_untimed(row, state, &bag, now, |template| {
        reward_rule(template)?;
        crate::repair_catalog::max_durability(u32::try_from(template).ok()?).ok()
    })
}

#[cfg(test)]
mod overflow_tests {
    use super::*;

    #[test]
    fn growth_full_bag_mails_even_with_free_shortcuts_but_keeps_merges() {
        let mut bag: Vec<_> = (65..=96).map(|slot| (slot, 51, 1)).collect();
        let row = |bag: &[(i32, i64, i64)]| CharacterRecord {
            id: 1,
            account_id: "test".into(),
            name: "test".into(),
            level: 4,
            job: 0,
            slot: 0,
            favorite_slot: 0,
            state_json: serde_json::json!({"inventory":bag}).to_string(),
            other: Default::default(),
        };
        let gift = 490711018;
        assert!(
            place_with_policy(&row(&bag), gift, 1, 1, false)
                .unwrap()
                .is_none()
        );
        assert!(
            place_with_policy(&row(&bag), gift, 1, 1, true)
                .unwrap()
                .is_some()
        );
        bag.push((5, gift, 2));
        let saved = place_with_policy(&row(&bag), gift, 1, 1, false)
            .unwrap()
            .unwrap();
        assert!(
            period_inventory::effective_inventory(&saved.state().unwrap(), 1)
                .contains(&(5, gift, 3))
        );
    }
}
