//! First source-proven weekly owner claim, direct store/service only.
//! No game dispatcher, shop, time override, injected receipt or generic grant.
use super::{invalid, map, n, normalize_book, normalize_extensions, period, roll_member};
use crate::{
    personal_cargo_sort::{exact_triple, slot_evidence, unmapped},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const COIN: i64 = 490011648;
const COUNT: i64 = 300;
const STALE: &str = "角色资料已更新，请重新操作。";
const NO_DUE: &str = "没有可领取的奖励。每周四 6 点结算硬币，每月贡献 1100 点可领取药剂。";
const BAG: &str = "请清理任务栏后重试。";
const SAVE: &str = "存档写入失败，未扣费或发放奖励，请稍后重试。";
const UNSUPPORTED: &str = "公会或角色资料已变化。";

pub struct Claim {
    pub saved: PreparedSessionCommand,
    pub slot: i32,
    pub count: i64,
}
type Reply = Result<Result<Claim, &'static str>, StoreError>;

fn unrelated(mut state: Value) -> Result<Value, StoreError> {
    state
        .as_object_mut()
        .ok_or_else(invalid)?
        .remove("inventory");
    Ok(state)
}
fn unchanged_group(mut group: Value) -> Result<Value, StoreError> {
    let extension = group["Extension"].as_object_mut().ok_or_else(invalid)?;
    for field in ["RankMonth", "LastRank", "MonthScores", "PreviousRank"] {
        extension.remove(field);
    }
    Ok(group)
}
fn fresh_extension(extension: &Value) -> Result<bool, StoreError> {
    for field in [
        "Permissions",
        "GradeNames",
        "Grades",
        "Facilities",
        "Circles",
        "Receipts",
        "Trainer",
    ] {
        if !map(&extension[field])?.is_empty() {
            return Ok(false);
        }
    }
    Ok(n(extension, "Revision")? == 0
        && n(extension, "NextCircle")? == 1
        && n(extension, "NextEnvelope")? == 1
        && extension["Envelopes"].as_array().is_some_and(Vec::is_empty)
        && extension["Benefits"].as_array().is_some_and(Vec::is_empty))
}
fn tick_week(ticks: i64) -> Result<i64, StoreError> {
    let seconds = ticks
        .checked_sub(621_355_968_000_000_000)
        .ok_or_else(invalid)?
        / 10_000_000;
    if seconds <= 0 {
        return Err(invalid());
    }
    Ok(period(seconds)?.1)
}

/// Direct explicitly timed source-compatible transaction, restricted to the
/// existing authenticated caller's current account snapshot and physical row.
/// Only a real prior single clear and earned weekly contribution may roll.
/// The game host never calls this method; test time is not a production clock.
pub fn claim_first_week(
    store: &NativeMysqlStore,
    expected: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    now: i64,
) -> Reply {
    if now <= 0 || expected.account.id != selected.account_id || expected.characters.len() != 1 {
        return Ok(Err(STALE));
    }
    let (snapshot, roster) = match store.account_snapshot_with_all_characters(&selected.account_id)
    {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(Err(STALE)),
        Err(e) => return Err(e),
    };
    if snapshot.revision != expected.revision
        || snapshot.globals != expected.globals
        || snapshot.characters != expected.characters
        || snapshot.account.id != expected.account.id
        || roster.len() != 1
        || crate::legacy_fixed::blocked(&snapshot.globals, &selected.account_id)
    {
        return Ok(Err(STALE));
    }
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
    else {
        return Ok(Err(STALE));
    };
    let logical = crate::selection_switch::source_selected_runtime(&snapshot, physical)?;
    if *selected != *physical && *selected != logical {
        return Ok(Err(STALE));
    }
    let Some(raw) = snapshot.globals.get("Guilds").filter(|v| !v.is_null()) else {
        return Ok(Err("请先加入公会。"));
    };
    let mut book = normalize_book(raw)?;
    if map(&book["People"])?.len() != 1 || map(&book["Groups"])?.len() != 1 {
        return Ok(Err(UNSUPPORTED));
    }
    let member_key = selected.id.to_string();
    let Some(member) = book["People"].get(&member_key).cloned() else {
        return Ok(Err("请先加入公会。"));
    };
    let guild = n(&member, "Guild")?;
    let Some(group) = book["Groups"].get(guild.to_string()) else {
        return Ok(Err("请先加入公会。"));
    };
    let (day, week, month) = period(now)?;
    let old_week = n(&member, "Week")?;
    if old_week == week && n(&member, "Due")? == 0 {
        return Ok(Err(NO_DUE));
    }
    let points = n(&member, "Points")?;
    let last_clear = n(&member, "LastClear")?;
    // Exact first ordinary tier-one founder history as witnessed by #432.
    // Other guilds, old due archives, multiple clears, timed benefits and
    // monthly potion or expired-item cleanup require separate source proof.
    if guild <= 0
        || n(group, "Id")? != guild
        || n(group, "Leader")? != i64::from(selected.id)
        || n(group, "Tier")? != 1
        || n(group, "Promotion")? != 0
        || n(group, "Wins")? != 1
        || n(group, "Crystals")? != 1
        || n(group, "Xp")? != 958934
        || n(group, "Funds")? != 0
        || !fresh_extension(&group["Extension"])?
        || week.checked_sub(old_week) != Some(1)
        || !(1..=1000).contains(&points)
        || n(&member, "Due")? != 0
        || last_clear <= 0
        || tick_week(last_clear)? != old_week
        || n(&member, "Total")? < points
        || n(&member, "Month")? > month
        || n(&member, "Login")? > day
        || n(&member, "Speech")? > day
        || n(&member, "Monthly")? >= 1100
        || n(&member, "ElixirUntil")? != 0
        || !member["Timed"].is_null()
        || !group["Extension"]["Benefits"]
            .as_array()
            .is_some_and(Vec::is_empty)
    {
        return Ok(Err(UNSUPPORTED));
    }
    let preserved_group = unchanged_group(group.clone())?;
    let mut rolled = roll_member(member.clone(), now)?;
    if n(&rolled, "Due")? != COUNT
        || n(&rolled, "Points")? != 0
        || n(&rolled, "Week")? != week
        || n(&rolled, "LastClear")? != last_clear
        || n(&rolled, "Total")? != n(&member, "Total")?
    {
        return Ok(Err(UNSUPPORTED));
    }
    let before = logical.state()?;
    let mut bag = crate::tutorial_flags::inventory(&before, now);
    let mut distinct = BTreeSet::new();
    if unmapped(&before, false)
        || before["inventory"]
            .as_array()
            .is_none_or(|v| v.len() != bag.len())
        || bag
            .iter()
            .any(|r| !distinct.insert(r.0) || !exact_triple(&before, false, *r) || r.1 == COIN)
        || crate::period_inventory::classify(COIN) != 0
    {
        return Ok(Err(BAG));
    }
    // fd72 CategoryRange coin177..232, BagRange base32 + paid expansions;
    // source GuildGive uses first actual free slot and then rejects its lock.
    let end = (208 + crate::tutorial_flags::expansion(&before)).min(232);
    let Some(slot) = (177..=end).find(|s| !distinct.contains(s)) else {
        return Ok(Err(BAG));
    };
    if crate::tutorial_flags::locked(&before, slot) || slot_evidence(&before, slot) {
        return Ok(Err(BAG));
    }
    bag.push((slot, COIN, COUNT));
    let Some(planned) = crate::tutorial_flags::write_received_untimed(
        &logical,
        before.clone(),
        &bag,
        now,
        |item| (item == COIN).then_some(0),
    )?
    else {
        return Ok(Err(BAG));
    };
    // Source claim rolls only the real member and applies ordinary guild
    // normalization. Guilds outside this verified single group stay unopened.
    rolled["Due"] = json!(0);
    book["People"][&member_key] = rolled;
    if book["Applications"].is_null() {
        book["Applications"] = json!({});
    }
    normalize_extensions(&mut book, &roster, &snapshot.globals, now)?;
    // Normal source weekly/monthly rank calculation only; no old edited
    // facility/circle/trainer/benefit or other unrelated group mutation.
    if unchanged_group(book["Groups"][guild.to_string()].clone())? != preserved_group {
        return Ok(Err(UNSUPPORTED));
    }
    let mut globals = snapshot.globals.clone();
    globals["Guilds"] = book;
    let next =
        crate::quest_shared_cube::physical_after(physical, &planned, &snapshot, &globals, now)?;
    let before_physical = physical.state()?;
    let after_physical = next.state()?;
    if unrelated(before.clone())? != unrelated(planned.state()?)?
        || unrelated(before_physical.clone())? != unrelated(after_physical.clone())?
    {
        return Ok(Err(BAG));
    }
    let mut expected_bag = crate::inventory::rows_at(&before_physical, now)?;
    if before_physical["inventory"]
        .as_array()
        .is_none_or(|v| v.len() != expected_bag.len())
        || expected_bag
            .iter()
            .any(|r| r.1 == COIN || !exact_triple(&before_physical, false, *r))
    {
        return Ok(Err(BAG));
    }
    expected_bag.push((slot, COIN, COUNT));
    expected_bag.sort_unstable();
    let mut actual_bag = crate::inventory::rows_at(&after_physical, now)?;
    actual_bag.sort_unstable();
    if actual_bag != expected_bag
        || after_physical["inventory"]
            .as_array()
            .is_none_or(|rows| rows.len() != actual_bag.len())
    {
        return Ok(Err(BAG));
    }
    let saved = match store.save_native_world_stage(&snapshot, &next, &globals, true) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Err(SAVE));
        }
        Err(e) => return Err(e),
    };
    Ok(Ok(Claim {
        saved,
        slot,
        count: COUNT,
    }))
}
