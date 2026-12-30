//! C# GuildFor/GuildDo(Login): durable ledger changes and late entry packets.
use crate::{
    adventure::{team_balance, team_level},
    inventory,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) fn n(v: &Value, k: &str) -> Result<i64, StoreError> {
    v.get(k).and_then(Value::as_i64).ok_or_else(invalid)
}
pub(crate) fn s<'a>(v: &'a Value, k: &str) -> Result<&'a str, StoreError> {
    v.get(k).and_then(Value::as_str).ok_or_else(invalid)
}
pub(crate) fn map(v: &Value) -> Result<&serde_json::Map<String, Value>, StoreError> {
    v.as_object().ok_or_else(invalid)
}
pub(crate) fn list(v: &Value) -> Result<&Vec<Value>, StoreError> {
    v.as_array().ok_or_else(invalid)
}
pub(crate) fn defaults(mut value: Value, base: Value) -> Result<Value, StoreError> {
    let target = value.as_object_mut().ok_or_else(invalid)?;
    for (k, v) in map(&base)? {
        target.entry(k.clone()).or_insert_with(|| v.clone());
    }
    Ok(value)
}
pub fn member_defaults() -> Value {
    json!({"Guild":0,"Left":-1,"Login":-1,"Speech":-1,"Week":-1,"Points":0,"Month":0,"Monthly":0,"ClaimedMonth":0,"Due":0,"LastClear":0,"SoloGoal":false,"Memo":"","Bought":null,"ScrollDay":-1,"Scrolls":null,"ElixirUntil":0,"ElixirNext":0,"HallDay":-1,"Timed":null,"Total":0})
}
pub fn group_defaults() -> Value {
    json!({"Id":0,"Name":"","Leader":0,"Created":0,"Notice":"","Xp":0,"Funds":0,"Crystals":0,"Tier":1,"Promotion":0,"Wins":0,"Introduction":"","JoinMode":0,"Tags":0,"Extension":{"Revision":0,"Permissions":{},"GradeNames":{},"Grades":{},"Facilities":{},"Circles":{},"Envelopes":[],"Benefits":[],"Receipts":{},"NextCircle":1,"NextEnvelope":1,"RankMonth":0,"LastRank":[0,0,0,0,0,0],"MonthScores":[0,0,0,0,0,0],"PreviousRank":0,"Trainer":{}}})
}
pub fn book_defaults() -> Value {
    json!({"Serial":0,"Groups":{},"People":{},"Applications":null,"EnvelopeAccounts":{}})
}
pub fn normalize_book(value: &Value) -> Result<Value, StoreError> {
    let mut book = defaults(value.clone(), book_defaults())?;
    for member in book["People"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .values_mut()
    {
        *member = defaults(member.clone(), member_defaults())?;
    }
    for group in book["Groups"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .values_mut()
    {
        *group = defaults(group.clone(), group_defaults())?;
        group["Extension"] = defaults(
            group["Extension"].clone(),
            group_defaults()["Extension"].clone(),
        )?;
    }
    Ok(book)
}
pub(crate) fn period(now: i64) -> Result<(i64, i64, i64), StoreError> {
    let day = dof100_domain::FatigueDay::from_unix_seconds(now).ordinal();
    let date = crate::store::fatigue_day(day)
        .parse::<i64>()
        .map_err(|_| invalid())?;
    Ok((day + 719162, day / 7, date / 100))
}
fn weekly(points: i64) -> i64 {
    match points {
        ..=0 => 0,
        1..=1000 => 300,
        1001..=3000 => 500,
        3001..=5000 => 700,
        5001..=8000 => 1000,
        8001..=10000 => 1500,
        10001..=15000 => 2000,
        _ => 2500,
    }
}
fn checked_i32(value: i64) -> Result<Value, StoreError> {
    Ok(json!(i32::try_from(value).map_err(|_| invalid())?))
}
fn roll_member(mut m: Value, now: i64) -> Result<Value, StoreError> {
    let (day, week, month) = period(now)?;
    m["Total"] = json!(n(&m, "Total")?.max(n(&m, "Points")?).max(n(&m, "Monthly")?));
    if week > n(&m, "Week")? {
        m["Week"] = json!(week);
        m["Due"] = checked_i32(n(&m, "Due")? + weekly(n(&m, "Points")?))?;
        m["Points"] = json!(0);
        m["Bought"] = Value::Null;
    }
    if month > n(&m, "Month")? {
        m["Month"] = json!(month);
        m["Monthly"] = json!(0);
    }
    if day > n(&m, "ScrollDay")? {
        m["ScrollDay"] = json!(day);
        m["Scrolls"] = Value::Null;
    }
    Ok(m)
}
fn roll_group(g: &mut Value, now: i64) -> Result<(), StoreError> {
    if n(g, "Promotion")? > 0 && now >= n(g, "Promotion")? && n(g, "Tier")? < 5 {
        g["Tier"] = json!(n(g, "Tier")? + 1);
        g["Promotion"] = json!(0);
    }
    Ok(())
}
fn advance(g: &mut Value, now: i64) -> Result<(), StoreError> {
    let tier = n(g, "Tier")?;
    let fs = g["Extension"]["Facilities"]
        .as_object_mut()
        .ok_or_else(invalid)?;
    for (key, f) in fs.iter_mut() {
        if n(f, "Upgrade")? > 0 && n(f, "Upgrade")? <= now {
            f["Level"] = json!((n(f, "Level")? + 1).min(
                if key.parse::<u32>().map_err(|_| invalid())? >= 400001064 {
                    4
                } else {
                    5
                }
            ));
            f["Upgrade"] = json!(0);
        }
    }
    if let Some(f) = fs.get_mut("400001060") {
        f["Level"] = json!(n(f, "Level")?.max(tier));
        g["Tier"] = f["Level"].clone();
    }
    Ok(())
}
fn previous_ranks(book: &Value) -> Result<Vec<(i64, i64)>, StoreError> {
    let mut rows = Vec::new();
    for g in map(&book["Groups"])?.values() {
        let score = list(&g["Extension"]["LastRank"])?
            .iter()
            .try_fold(0i64, |sum, v| {
                sum.checked_add(v.as_i64().ok_or_else(invalid)?)
                    .ok_or_else(invalid)
            })?;
        if score > 0 {
            rows.push((n(g, "Id")?, score));
        }
    }
    rows.sort_by_key(|(id, score)| (-score, *id));
    Ok(rows)
}
fn statistics(
    g: &mut Value,
    book: &Value,
    roster: &[CharacterRecord],
    globals: &Value,
    now: i64,
) -> Result<(), StoreError> {
    let (day, _, month) = period(now)?;
    let id = n(g, "Id")?;
    let week_start = day - (day - 719162) % 7;
    let members = map(&book["People"])?
        .iter()
        .filter(|(_, m)| n(m, "Guild") == Ok(id))
        .collect::<Vec<_>>();
    let mut monthly = 0i64;
    let mut active = 0;
    for (_, m) in &members {
        if n(m, "Login")? >= week_start {
            active += 1;
        }
        if n(m, "Month")? == month {
            monthly = monthly.checked_add(n(m, "Monthly")?).ok_or_else(invalid)?;
        }
    }
    let accounts = roster
        .iter()
        .filter(|r| members.iter().any(|(key, _)| **key == r.id.to_string()))
        .map(|r| r.account_id.as_str())
        .collect::<BTreeSet<_>>();
    let mut levels = 0i64;
    for a in accounts {
        levels += i64::from(team_level(team_balance(globals, a, roster)?));
    }
    let e = &mut g["Extension"];
    let old = n(e, "RankMonth")?;
    if old != 0 && month > old {
        e["LastRank"] = e["MonthScores"].clone();
        e["PreviousRank"] = json!(
            previous_ranks(book)?
                .iter()
                .position(|(other, _)| *other == id)
                .map_or(0, |i| i + 1)
        );
    }
    e["RankMonth"] = json!(month);
    e["MonthScores"] = json!([
        members.len().min(100),
        active.min(90),
        monthly.min(1000),
        0,
        levels.min(9450),
        0
    ]);
    Ok(())
}
struct RankingRow<'a> {
    group: Value,
    members: usize,
    leader: &'a str,
    score: u32,
}

fn ranking_rows<'a>(
    book: &Value,
    globals: &Value,
    roster: &'a [CharacterRecord],
    now: i64,
    previous: bool,
) -> Result<Vec<RankingRow<'a>>, StoreError> {
    let mut rankings = Vec::new();
    for original in map(&book["Groups"])?.values() {
        let mut group = original.clone();
        // Unlike GuildFor, GuildRankingRows does not advance facilities
        // or the group's promotion before constructing its ranking row.
        statistics(&mut group, book, roster, globals, now)?;
        let score = ranking_score(&group, previous)?;
        if previous && score == 0 {
            continue;
        }
        let id = n(&group, "Id")?;
        let count = map(&book["People"])?
            .values()
            .filter(|m| n(m, "Guild") == Ok(id))
            .count();
        let leader = roster
            .iter()
            .find(|r| i64::from(r.id) == n(&group, "Leader").unwrap_or(-1))
            .map_or("", |r| r.name.as_str());
        rankings.push(RankingRow {
            group,
            members: count,
            leader,
            score,
        });
    }
    rankings.sort_by_key(|r| {
        (
            std::cmp::Reverse(r.score),
            n(&r.group, "Id").unwrap_or_default(),
        )
    });
    Ok(rankings)
}

fn ranking_values(group: &Value, previous: bool) -> Result<[u32; 6], StoreError> {
    let values = list(&group["Extension"][if previous { "LastRank" } else { "MonthScores" }])?;
    let mut result = [0; 6];
    if values.len() < result.len() {
        return Err(invalid());
    }
    for (i, v) in values.iter().take(result.len()).enumerate() {
        result[i] = u32::try_from(v.as_i64().ok_or_else(invalid)?).map_err(|_| invalid())?;
    }
    Ok(result)
}

fn ranking_score(group: &Value, previous: bool) -> Result<u32, StoreError> {
    list(&group["Extension"][if previous { "LastRank" } else { "MonthScores" }])?
        .iter()
        .try_fold(0u32, |sum, v| {
            sum.checked_add(u32::try_from(v.as_i64().ok_or_else(invalid)?).map_err(|_| invalid())?)
                .ok_or_else(invalid)
        })
}

/// Actual source pre-dispatch TryExtendedGuildAsync intercepts C1499 before
/// its obsolete empty-list switch arm. Previous-month scores use only the
/// rolled settlement snapshot, never the current contributions.
pub fn ranking_search(
    globals: &Value,
    roster: &[CharacterRecord],
    now: i64,
    current_town_owner: bool,
    body: &[u8],
) -> Result<Vec<u8>, StoreError> {
    if !current_town_owner || body.len() != 4 || body[0] > 1 || body[1] > 1 {
        return Ok(vec![0, 34, 0]);
    }
    let page = usize::from(u16::from_le_bytes([body[2], body[3]])).max(1);
    let previous = body[1] == 1;
    let rankings = if let Some(raw) = globals.get("Guilds").filter(|v| !v.is_null()) {
        ranking_rows(&normalize_book(raw)?, globals, roster, now, previous)?
    } else {
        Vec::new()
    };
    let rows: Vec<_> = rankings.iter().skip((page - 1) * 20).take(20).collect();
    let mut out = vec![1, body[0]];
    out.extend((rankings.len().div_ceil(20) as u16).to_le_bytes());
    out.extend((rows.len() as u16).to_le_bytes());
    for (i, r) in rows.into_iter().enumerate() {
        out.extend((n(&r.group, "Id")? as u32).to_le_bytes());
        out.extend((((page - 1) * 20 + i + 1) as u32).to_le_bytes());
        out.extend((r.score as f32).to_le_bytes());
        out.extend(1u32.to_le_bytes());
        out.extend(0u32.to_le_bytes());
        crate::guild_packets::fixed(&mut out, s(&r.group, "Name")?, 23, true)?;
        crate::guild_packets::fixed(&mut out, r.leader, 30, true)?;
        out.push(0);
        out.extend((r.members as u16).to_le_bytes());
        out.push(n(&r.group, "Tier")? as u8);
        out.extend([0; 3]);
    }
    Ok(out)
}

/// C1498 requires the source GuildFor read view. No current member or no
/// legal body is a rejection, not a fabricated zero-score detail packet.
pub fn ranking_detail(
    globals: &Value,
    roster: &[CharacterRecord],
    row: Option<&CharacterRecord>,
    now: i64,
    current_town_owner: bool,
    body: &[u8],
) -> Result<Vec<u8>, StoreError> {
    let fail = || Ok(vec![0, 34, 0]);
    if !current_town_owner || body.len() != 2 {
        return fail();
    }
    let Some(row) = row else {
        return fail();
    };
    let Some(raw) = globals.get("Guilds").filter(|v| !v.is_null()) else {
        return fail();
    };
    let book = normalize_book(raw)?;
    let Some(view) = view(&book, row, roster, globals, now)? else {
        return fail();
    };
    let id = n(&view.group, "Id")?;
    let rank = |previous| -> Result<u32, StoreError> {
        let rows = ranking_rows(&book, globals, roster, now, previous)?;
        Ok(rows
            .iter()
            .position(|r| n(&r.group, "Id") == Ok(id))
            .map_or(0, |i| (i + 1) as u32))
    };
    let current = ranking_values(&view.group, false)?;
    let previous = ranking_values(&view.group, true)?;
    let current_score = ranking_score(&view.group, false)?;
    let previous_score = ranking_score(&view.group, true)?;
    let mut out = vec![1];
    for field in [
        (id as u32).to_le_bytes(),
        rank(false)?.to_le_bytes(),
        (current_score as f32).to_le_bytes(),
        rank(true)?.to_le_bytes(),
        (previous_score as f32).to_le_bytes(),
        (n(&view.group["Extension"], "PreviousRank")? as u32).to_le_bytes(),
        0f32.to_le_bytes(),
    ] {
        out.extend(field);
    }
    for scores in [current, previous] {
        for index in [0, 1, 3] {
            out.extend((scores[index] as f32).to_le_bytes());
        }
        out.extend([0; 12]);
    }
    for scores in [current, previous] {
        for index in [4, 5] {
            out.extend((scores[index] as f32).to_le_bytes());
        }
        out.extend([0; 8]);
        out.extend((scores[2] as f32).to_le_bytes());
    }
    Ok(out)
}

/// Both ranking responses share one read-only publication boundary.
pub struct RankingRequest<'a> {
    pub globals: &'a Value,
    pub roster: &'a [CharacterRecord],
    pub row: Option<&'a CharacterRecord>,
    pub now: i64,
    pub current_town_owner: bool,
    pub opcode: u16,
    pub body: &'a [u8],
}
pub fn publish_ranking(
    request: RankingRequest<'_>,
    mut send: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let body = match request.opcode {
        1498 => ranking_detail(
            request.globals,
            request.roster,
            request.row,
            request.now,
            request.current_town_owner,
            request.body,
        ),
        1499 => ranking_search(
            request.globals,
            request.roster,
            request.now,
            request.current_town_owner,
            request.body,
        ),
        _ => Err(invalid()),
    }
    .map_err(std::io::Error::other)?;
    send(&body)
}

pub struct GuildView {
    pub character: u16,
    pub group: Value,
    pub self_member: Value,
    pub leader: CharacterRecord,
    pub members: Vec<CharacterRecord>,
}
fn view(
    book: &Value,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    globals: &Value,
    now: i64,
) -> Result<Option<GuildView>, StoreError> {
    let Some(m) = book["People"].get(row.id.to_string()) else {
        return Ok(None);
    };
    let Some(g) = book["Groups"].get(n(m, "Guild")?.to_string()) else {
        return Ok(None);
    };
    let id = n(g, "Id")?;
    let mut members = roster
        .iter()
        .filter(|r| {
            book["People"]
                .get(r.id.to_string())
                .is_some_and(|m| n(m, "Guild") == Ok(id))
        })
        .cloned()
        .collect::<Vec<_>>();
    let leader = members
        .iter()
        .find(|r| i64::from(r.id) == n(g, "Leader").unwrap_or(-1))
        .cloned();
    let Some(leader) = leader.filter(|_| {
        members
            .iter()
            .any(|r| r.id == row.id && r.account_id == row.account_id)
    }) else {
        return Ok(None);
    };
    members.sort_by_key(|r| (r.id != leader.id, r.slot));
    let mut group = g.clone();
    roll_group(&mut group, now)?;
    advance(&mut group, now)?;
    statistics(&mut group, book, roster, globals, now)?;
    Ok(Some(GuildView {
        character: row.id,
        group,
        self_member: roll_member(m.clone(), now)?,
        leader,
        members,
    }))
}
fn normalize_extensions(
    book: &mut Value,
    roster: &[CharacterRecord],
    globals: &Value,
    now: i64,
) -> Result<(), StoreError> {
    let ranks = previous_ranks(book)?;
    let (_, _, month) = period(now)?;
    let groups = map(&book["Groups"])?.clone();
    for (key, mut g) in groups {
        let id = n(&g, "Id")?;
        let old = n(&g["Extension"], "RankMonth")?;
        let circles = map(&g["Extension"]["Circles"])?.clone();
        let mut kept = serde_json::Map::new();
        for (_, mut c) in circles {
            let mut ids = BTreeSet::new();
            let mut members = Vec::new();
            for actor in list(&c["Members"])? {
                let actor = actor.as_i64().ok_or_else(invalid)?;
                if book["People"]
                    .get(actor.to_string())
                    .is_some_and(|m| n(m, "Guild") == Ok(id))
                    && ids.insert(actor)
                {
                    members.push(json!(actor));
                }
            }
            if ids.contains(&n(&c, "Leader")?) {
                c["Members"] = json!(members);
                kept.insert(n(&c, "Id")?.to_string(), c);
            }
        }
        g["Extension"]["Circles"] = Value::Object(kept);
        advance(&mut g, now)?;
        statistics(&mut g, book, roster, globals, now)?;
        if old != 0 && month > old {
            g["Extension"]["PreviousRank"] = json!(
                ranks
                    .iter()
                    .position(|(other, _)| *other == id)
                    .map_or(0, |i| i + 1)
            );
        }
        book["Groups"][key] = g;
    }
    Ok(())
}
fn expire(row: &mut CharacterRecord, code: i64, number: i64, now: i64) -> Result<bool, StoreError> {
    let mut state = row.state()?;
    let mut bag = inventory::rows_at(&state, now)?;
    let held = number.min(
        bag.iter()
            .filter(|(_, id, _)| *id == code)
            .map(|(_, _, count)| count)
            .sum::<i64>(),
    );
    if held < 1 {
        return Ok(true);
    }
    let locked = |slot: i32| {
        ["equipment_lock", "inventory_locks", "sort_lock"]
            .iter()
            .any(|key| {
                state.get(*key).is_some_and(|m| {
                    !m.is_null() && (!m.is_object() || m.get(slot.to_string()).is_some())
                })
            })
    };
    let mut left = held;
    bag.sort_by_key(|(slot, _, _)| *slot);
    let mut removed = Vec::new();
    for (slot, id, count) in &mut bag {
        if *id != code || *count < 1 || locked(*slot) {
            continue;
        }
        let take = left.min(*count);
        if take < 1 {
            break;
        }
        if *slot < 3 || take > i64::from(i32::MAX) {
            return Ok(false);
        }
        *count -= take;
        left -= take;
        if *count == 0 {
            removed.push(*slot);
        }
    }
    if left != 0 {
        return Ok(false);
    }
    for slot in removed {
        for key in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            if let Some(m) = state.get_mut(key).filter(|v| !v.is_null()) {
                m.as_object_mut()
                    .ok_or_else(invalid)?
                    .remove(&slot.to_string());
            }
        }
    }
    bag.retain(|(_, _, count)| *count > 0);
    state = crate::period_inventory::write_remaining_inventory(&state, &bag, now)?;
    if state != row.state()? {
        row.state_json = state.to_string();
    }
    Ok(true)
}
#[derive(Default)]
pub struct GuildRuntime {
    pub online: BTreeSet<u16>,
    pub circles: Value,
}
pub struct NativeGuildEntry {
    pub scene_guild: u32,
    pub scene_circle: u32,
    pub packets: Vec<EntryPacket>,
    pub book: Option<Value>,
    pub row: CharacterRecord,
    pub circles: Value,
}
impl NativeGuildEntry {
    pub fn prepare(
        globals: &Value,
        row: &CharacterRecord,
        roster: &[CharacterRecord],
        now: i64,
        runtime: &GuildRuntime,
    ) -> Result<Self, StoreError> {
        Self::prepare_outcome(globals, row, roster, now, runtime, false)
    }

    /// The original GuildDo returns the unchanged member view when its
    /// independent SaveFile is definitively rejected.
    pub(crate) fn rejected_save(
        globals: &Value,
        row: &CharacterRecord,
        roster: &[CharacterRecord],
        now: i64,
        runtime: &GuildRuntime,
    ) -> Result<Self, StoreError> {
        Self::prepare_outcome(globals, row, roster, now, runtime, true)
    }

    fn prepare_outcome(
        globals: &Value,
        row: &CharacterRecord,
        roster: &[CharacterRecord],
        now: i64,
        runtime: &GuildRuntime,
        rejected_save: bool,
    ) -> Result<Self, StoreError> {
        let mut out = Self {
            scene_guild: 0,
            scene_circle: 0,
            packets: Vec::new(),
            book: None,
            row: row.clone(),
            circles: runtime.circles.clone(),
        };
        let Some(raw) = globals.get("Guilds").filter(|v| !v.is_null()) else {
            out.packets = crate::guild_packets::no_guild(row)?;
            return Ok(out);
        };
        let mut book = normalize_book(raw)?;
        let pending = crate::guild_packets::pending(&book, row, roster)?;
        let Some(before) = view(&book, row, roster, globals, now)? else {
            out.packets = crate::guild_packets::no_guild(row)?;
            out.packets[0].body = pending;
            return Ok(out);
        };
        out.scene_guild = n(&before.group, "Id")? as u32;
        out.scene_circle = map(&before.group["Extension"]["Circles"])?
            .values()
            .find(|c| {
                c["Members"]
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|id| id.as_u64() == Some(u64::from(row.id))))
            })
            .map(|c| n(c, "Id"))
            .transpose()?
            .unwrap_or(0) as u32;
        let mut m = before.self_member.clone();
        let (day, week, month) = period(now)?;
        let mut message = "";
        if rejected_save {
            message = "存档写入失败，未扣费或发放奖励，请稍后重试。";
        } else if n(&m, "Week")? > week
            || n(&m, "Month")? > month
            || n(&m, "Login")? > day
            || n(&m, "Speech")? > day
        {
            message = "请检查本机日期。";
        } else {
            if n(&m, "ElixirUntil")? > 0
                && n(&m, "ElixirUntil")? <= now
                && expire(&mut out.row, 10153528, 1, now)?
            {
                m["ElixirUntil"] = json!(0);
                m["ElixirNext"] = json!(0);
            }
            if !m["Timed"].is_null() {
                let mut kept = map(&m["Timed"])?.clone();
                for (key, expiry) in map(&m["Timed"])? {
                    if n(expiry, "Week")? < week
                        && expire(
                            &mut out.row,
                            key.parse().map_err(|_| invalid())?,
                            n(expiry, "Count")?,
                            now,
                        )?
                    {
                        kept.remove(key);
                    }
                }
                m["Timed"] = Value::Object(kept);
            }
            let first = n(&m, "Login")? < day;
            if first || out.row != *row {
                if first {
                    m["Login"] = json!(day);
                    for field in ["Points", "Monthly"] {
                        m[field] = checked_i32(n(&m, field)? + 100)?;
                    }
                    m["Total"] = json!(n(&m, "Total")?.checked_add(100).ok_or_else(invalid)?);
                    message = "今日首次登录，贡献度 +100。";
                } else {
                    message = "已清理过期公会物品。";
                }
                let guild = n(&m, "Guild")?.to_string();
                roll_group(&mut book["Groups"][&guild], now)?;
                book["People"][row.id.to_string()] = m;
                if book["Applications"].is_null() {
                    book["Applications"] = json!({});
                }
                normalize_extensions(&mut book, roster, globals, now)?;
                out.book = Some(book.clone());
            }
        }
        let after = view(&book, &out.row, roster, globals, now)?.ok_or_else(invalid)?;
        out.packets =
            crate::guild_packets::login(row, &out.row, &after, pending, message, now, runtime)?;
        out.circles = after.group["Extension"]["Circles"].clone();
        Ok(out)
    }
}

#[path = "guild_create.rs"]
pub(crate) mod create;

#[path = "guild_applications.rs"]
pub(crate) mod application;

#[path = "guild_clear.rs"]
pub(crate) mod clear;

#[path = "guild_facility.rs"]
pub mod facility;

#[path = "guild_week_claim.rs"]
pub mod week_claim;

#[path = "guild_envelope_send.rs"]
pub(crate) mod envelope_send;
