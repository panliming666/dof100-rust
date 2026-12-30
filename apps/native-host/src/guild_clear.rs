//! Original GuildDo(Clear), restricted to an actual paid Wisdom run.
//! This is its own caught SaveFile stage; it never rewrites Selected.
use super::*;
use crate::{room_loading::RoomRuntime, store::NativeAccountSnapshot};
use std::sync::OnceLock;

pub(crate) const SAVE_FAILED: &str = "存档写入失败，未扣费或发放奖励，请稍后重试。";
pub(crate) struct Plan {
    pub globals: Option<Value>,
    pub message: String,
}
fn no(message: &str) -> Plan {
    Plan {
        globals: None,
        message: message.to_owned(),
    }
}
fn facts() -> Result<&'static Value, StoreError> {
    static DATA: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let value: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/wisdom-guild-clear.json"
        ))
        .map_err(|_| invalid())?;
        if value["Schema"] != 1
            || value["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || value["Dungeon"] != crate::wisdom_pillar::DUNGEON
            || list(&value["Levels"])?.len() != 100
            || list(&value["Goals"])?.len() != 50
        {
            return Err(invalid());
        }
        Ok(value)
    })
    .as_ref()
    .map_err(|e| *e)
}
/// `roster` is the complete stored roster used by NormalizeGuildExtensions,
/// not just the current account. `ticks` retains DateTimeOffset precision.
pub(crate) fn wisdom(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: impl FnOnce() -> Result<Vec<CharacterRecord>, StoreError>,
    runtime: &RoomRuntime,
    old_level: u8,
    now: i64,
    ticks: i64,
) -> Result<Plan, StoreError> {
    let current = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .map(|r| crate::selection_switch::source_selected_runtime(snapshot, r))
        .transpose()?;
    if current.as_ref() != Some(row) {
        return Ok(no("角色资料已更新，请重新操作。"));
    }
    let key = row.id.to_string();
    let Some(raw) = snapshot.globals.get("Guilds").filter(|v| !v.is_null()) else {
        return Ok(no(""));
    };
    if raw["People"].get(&key).map_or(Ok(0), |m| n(m, "Guild"))? <= 0 {
        return Ok(no(""));
    }
    let mut book = normalize_book(raw)?;
    if book["Applications"].is_null() {
        book["Applications"] = json!({});
    }
    let mut member = roll_member(book["People"][&key].clone(), now)?;
    let (day, week, month) = period(now)?;
    if n(&member, "Week")? > week
        || n(&member, "Month")? > month
        || n(&member, "Login")? > day
        || n(&member, "Speech")? > day
    {
        return Ok(no("请检查本机日期。"));
    }
    let group_key = n(&member, "Guild")?.to_string();
    let Some(mut group) = book["Groups"].get(&group_key).cloned() else {
        return Ok(no("请先加入公会。"));
    };
    roll_group(&mut group, now)?;
    if runtime.dungeon_id != crate::wisdom_pillar::DUNGEON
        || runtime.wisdom.is_none()
        || runtime.phase != "Dungeon"
        || !runtime.settlement_started
        || !runtime.settlement_published
        || runtime.dungeon_entered_at_ticks == 0
        || runtime.dungeon_entered_at_ticks <= n(&member, "LastClear")?
        || runtime.dungeon_entered_at_ticks > ticks
    {
        return Ok(no(""));
    }
    let facts = facts()?;
    let level = if old_level > 0 { old_level } else { row.level };
    let detail = list(&facts["Levels"])?
        .iter()
        .find(|r| r["Level"].as_u64() == Some(u64::from(level)))
        .ok_or_else(invalid)?;
    let proper = detail["Recommended"].as_bool().ok_or_else(invalid)?;
    let solo = member["SoloGoal"].as_bool().ok_or_else(invalid)?
        && detail["Solo"].as_bool().ok_or_else(invalid)?;
    if !proper && !solo {
        return Ok(no(""));
    }
    let gain = 10 + if solo { n(facts, "SoloBonus")? } else { 0 };
    member["LastClear"] = json!(runtime.dungeon_entered_at_ticks);
    member["SoloGoal"] = json!(member["SoloGoal"] == true && !solo);
    for field in ["Points", "Monthly"] {
        member[field] = checked_i32(n(&member, field)?.checked_add(gain).ok_or_else(invalid)?)?;
    }
    member["Total"] = json!(n(&member, "Total")?.checked_add(gain).ok_or_else(invalid)?);
    let maximum = list(&facts["Goals"])?
        .last()
        .and_then(Value::as_i64)
        .ok_or_else(invalid)?;
    group["Xp"] = json!(maximum.min(n(&group, "Xp")? + n(detail, "Basis")?));
    group["Wins"] = checked_i32(n(&group, "Wins")?.checked_add(1).ok_or_else(invalid)?)?;
    // The original non-checked int addition precedes Math.Min.
    let crystals = i32::try_from(n(&group, "Crystals")?).map_err(|_| invalid())?;
    group["Crystals"] = json!(5000.min(crystals.wrapping_add(1)));
    let message = format!(
        "{}公会贡献 +{gain}，本周 {}，本月 {}。",
        if solo { "协作目标完成，" } else { "" },
        n(&member, "Points")?,
        n(&member, "Monthly")?
    );
    book["People"][&key] = member;
    book["Groups"][&group_key] = group;
    normalize_extensions(&mut book, &roster()?, &snapshot.globals, now)?;
    let mut globals = snapshot.globals.clone();
    globals["Guilds"] = book;
    Ok(Plan {
        globals: Some(globals),
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (NativeAccountSnapshot, CharacterRecord, RoomRuntime) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 96,
            job: 0,
            favorite_slot: 0,
            state_json: "{}".into(),
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: json!({}),
            characters: vec![row.clone()],
            account: crate::store::AccountRecord {
                id: "fixture".into(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
        };
        let runtime = RoomRuntime {
            dungeon_id: crate::wisdom_pillar::DUNGEON,
            phase: "Dungeon".into(),
            settlement_started: true,
            settlement_published: true,
            dungeon_entered_at_ticks: 639_341_826_000_000_000,
            wisdom: Some(crate::wisdom_pillar::Run::default()),
            ..Default::default()
        };
        (snapshot, row, runtime)
    }
    fn never_read() -> Result<Vec<CharacterRecord>, StoreError> {
        panic!("source rejection must not read a roster or save")
    }
    #[test]
    fn no_guild_is_zero_read_but_stale_header_is_original_feedback() {
        let (snapshot, mut row, runtime) = fixture();
        let plan = wisdom(
            &snapshot,
            &row,
            never_read,
            &runtime,
            96,
            1_798_586_600,
            runtime.dungeon_entered_at_ticks,
        )
        .unwrap();
        assert!(plan.globals.is_none() && plan.message.is_empty());
        row.name.push('x');
        let plan = wisdom(
            &snapshot,
            &row,
            never_read,
            &runtime,
            96,
            1_798_586_600,
            runtime.dungeon_entered_at_ticks,
        )
        .unwrap();
        assert!(plan.globals.is_none());
        assert_eq!(plan.message, "角色资料已更新，请重新操作。");
    }
    #[test]
    fn old_entry_receipt_and_future_member_date_do_not_read_or_commit() {
        let (mut snapshot, row, runtime) = fixture();
        let mut member = member_defaults();
        member["Guild"] = json!(1);
        member["LastClear"] = json!(runtime.dungeon_entered_at_ticks);
        let mut group = group_defaults();
        group["Id"] = json!(1);
        snapshot.globals["Guilds"] = json!({"Serial":1,"People":{"1":member},"Groups":{"1":group}});
        let at = 1_798_586_600;
        let plan = wisdom(
            &snapshot,
            &row,
            never_read,
            &runtime,
            96,
            at,
            runtime.dungeon_entered_at_ticks,
        )
        .unwrap();
        assert!(plan.globals.is_none() && plan.message.is_empty());
        snapshot.globals["Guilds"]["People"]["1"]["Login"] = json!(period(at).unwrap().0 + 1);
        let plan = wisdom(
            &snapshot,
            &row,
            never_read,
            &runtime,
            96,
            at,
            runtime.dungeon_entered_at_ticks,
        )
        .unwrap();
        assert!(plan.globals.is_none());
        assert_eq!(plan.message, "请检查本机日期。");
    }
}
