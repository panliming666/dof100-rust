//! Source-aligned legitimate guild application and decision ledger.
use super::{
    GuildView, create, invalid, map, member_defaults, n, normalize_book, normalize_extensions,
    period, roll_group, roll_member, s, view,
};
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::{Value, json};

#[derive(Clone)]
pub(crate) struct Directory {
    pub group: Value,
    pub leader: CharacterRecord,
    pub members: usize,
}
impl Directory {
    pub(crate) fn id(&self) -> Result<i64, StoreError> {
        n(&self.group, "Id")
    }
}
pub(crate) struct Outcome {
    pub saved: Option<PreparedSessionCommand>,
    pub directory: Directory,
    pub target: CharacterRecord,
    pub joined: bool,
}
fn current(snapshot: &NativeAccountSnapshot, row: &CharacterRecord) -> bool {
    snapshot.account.id == row.account_id && snapshot.characters.iter().any(|r| r == row)
}
fn book(snapshot: &NativeAccountSnapshot) -> Result<Option<Value>, StoreError> {
    snapshot
        .globals
        .get("Guilds")
        .filter(|v| !v.is_null())
        .map(normalize_book)
        .transpose()
}
fn directory(
    book: &Value,
    id: i64,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Option<Directory>, StoreError> {
    let Some(group) = book["Groups"].get(id.to_string()) else {
        return Ok(None);
    };
    let Some(leader) = roster
        .iter()
        .find(|r| n(group, "Leader") == Ok(i64::from(r.id)))
    else {
        return Ok(None);
    };
    let mut group = group.clone();
    roll_group(&mut group, now)?;
    let members = roster
        .iter()
        .filter(|r| {
            book["People"]
                .get(r.id.to_string())
                .is_some_and(|m| n(m, "Guild") == Ok(id))
        })
        .count();
    Ok(Some(Directory {
        group,
        leader: leader.clone(),
        members,
    }))
}
fn by_name(
    book: &Value,
    name: &str,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Option<Directory>, StoreError> {
    let matches = map(&book["Groups"])?
        .values()
        .filter(|g| s(g, "Name").is_ok_and(|old| create::same_name(old, name)))
        .take(2)
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return Ok(None);
    }
    directory(book, n(matches[0], "Id")?, roster, now)
}
pub(crate) fn find(
    snapshot: &NativeAccountSnapshot,
    name: &str,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Option<Directory>, StoreError> {
    let Some(book) = book(snapshot)? else {
        return Ok(None);
    };
    by_name(&book, name, roster, now)
}
fn member(book: &Value, row: &CharacterRecord, now: i64) -> Result<Value, StoreError> {
    roll_member(
        book["People"]
            .get(row.id.to_string())
            .cloned()
            .unwrap_or_else(member_defaults),
        now,
    )
}
fn authorized_group<'a>(
    book: &'a Value,
    row: &CharacterRecord,
    required: u64,
) -> Result<Option<&'a Value>, StoreError> {
    let Some(member) = book["People"].get(row.id.to_string()) else {
        return Ok(None);
    };
    let Some(group) = book["Groups"].get(n(member, "Guild")?.to_string()) else {
        return Ok(None);
    };
    if n(group, "Leader")? == i64::from(row.id) {
        return Ok(Some(group));
    }
    let ext = &group["Extension"];
    let grade = member_grade(group, row.id)?;
    let default = match grade {
        1 => 0x1FFFFE,
        2 => (1 << 4) | (1 << 5) | (1 << 7) | (1 << 10) | (1 << 14) | (1 << 15) | (1 << 18),
        3 => (1 << 5) | (1 << 14) | (1 << 15),
        4 => (1 << 14) | (1 << 15),
        5 => 1 << 14,
        _ => 0,
    };
    let permission = if grade == 1 {
        0x1FFFFE
    } else {
        ext["Permissions"]
            .get(grade.to_string())
            .map_or(Some(default), Value::as_u64)
            .filter(|mask| *mask <= u64::from(u32::MAX))
            .ok_or_else(invalid)?
    };
    Ok((permission & required == required).then_some(group))
}
fn apps_mut(book: &mut Value) -> Result<&mut serde_json::Map<String, Value>, StoreError> {
    if book["Applications"].is_null() {
        book["Applications"] = json!({});
    }
    book["Applications"].as_object_mut().ok_or_else(invalid)
}
fn remove_apps(book: &mut Value, actor: u16) -> Result<(), StoreError> {
    apps_mut(book)?.retain(|_, app| n(app, "Character") != Ok(i64::from(actor)));
    Ok(())
}
fn save(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    mut book: Value,
    now: i64,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    normalize_extensions(&mut book, roster, &snapshot.globals, now)?;
    let mut globals = snapshot.globals.clone();
    globals["Guilds"] = book;
    match store.save_native_world_stage(snapshot, row, &globals, true) {
        Ok(saved) => Ok(Some(saved)),
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(None),
        Err(error) => Err(error),
    }
}
fn join(
    book: &mut Value,
    row: &CharacterRecord,
    mut member: Value,
    guild: i64,
) -> Result<(), StoreError> {
    member["Guild"] = json!(guild);
    member["Memo"] = json!("");
    member["SoloGoal"] = json!(false);
    book["People"][row.id.to_string()] = member;
    remove_apps(book, row.id)
}
/// Source local chat alias: only the current role's own account can join
/// a guild whose actual leader is another role of that very same account.
/// This is not the ordinary cross-account application or invitation path.
pub(crate) fn account_join_chat(body: &[u8]) -> Result<Option<String>, StoreError> {
    if body.len() < 11 || !matches!(body[0], 2 | 3) {
        return Ok(None);
    }
    let mut at = 7;
    let Some(line) = read_text(body, &mut at, 154)?.filter(|_| at == body.len()) else {
        return Ok(None);
    };
    let mut parts = line.trim().splitn(2, ' ');
    Ok((parts.next().unwrap_or_default().trim() == "公会加入")
        .then(|| parts.next().unwrap_or_default().trim().to_owned()))
}

pub(crate) struct AccountJoinOutcome {
    pub saved: PreparedSessionCommand,
    pub guild: i64,
    pub name: String,
}
pub(crate) fn account_join(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    name: &str,
    now: i64,
) -> Result<Result<AccountJoinOutcome, &'static str>, StoreError> {
    const CROSS_ACCOUNT: &str = "跨账号加入请先在公会界面申请，等待会长批准。";
    if !current(snapshot, row) {
        return Ok(Err("角色资料已更新，请重新操作。"));
    }
    let existing = book(snapshot)?;
    let member = match existing.as_ref() {
        Some(book) => member(book, row, now)?,
        None => roll_member(member_defaults(), now)?,
    };
    let (day, week, month) = period(now)?;
    if n(&member, "Week")? > week
        || n(&member, "Month")? > month
        || n(&member, "Login")? > day
        || n(&member, "Speech")? > day
    {
        return Ok(Err("请检查本机日期。"));
    }
    if n(&member, "Guild")? != 0 {
        return Ok(Err("本角色已加入公会。"));
    }
    if n(&member, "Left")? >= day {
        return Ok(Err("退出公会后，次日早上 6 点才能重新加入或创建。"));
    }
    if !create::valid_name(name)? {
        return Ok(Err("名称请用 2 至 8 个汉字或 2 至 16 个字母、数字。"));
    }
    let Some(mut book) = existing else {
        return Ok(Err(CROSS_ACCOUNT));
    };
    let Some(directory) = by_name(&book, name, roster, now)? else {
        return Ok(Err(CROSS_ACCOUNT));
    };
    let id = directory.id()?;
    if directory.leader.id == row.id
        || directory.leader.account_id != row.account_id
        || !snapshot
            .characters
            .iter()
            .any(|leader| leader == &directory.leader)
        || !book["People"]
            .get(directory.leader.id.to_string())
            .is_some_and(|leader| n(leader, "Guild") == Ok(id))
    {
        return Ok(Err(CROSS_ACCOUNT));
    }
    if map(&book["People"])?
        .values()
        .filter(|member| n(member, "Guild") == Ok(id))
        .count()
        >= 300
    {
        return Ok(Err("公会人数已满。"));
    }
    // Never remove another account's malformed application even if a stale
    // record happens to carry this role ID. Normal current records all agree.
    if apps_mut(&mut book)?.values().any(|application| {
        n(application, "Character") == Ok(i64::from(row.id))
            && s(application, "Account") != Ok(row.account_id.as_str())
    }) {
        return Ok(Err("申请归属异常。"));
    }
    let name = s(&directory.group, "Name")?.to_owned();
    join(&mut book, row, member, id)?;
    let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
        return Ok(Err("存档写入失败，未扣费或发放奖励，请稍后重试。"));
    };
    Ok(Ok(AccountJoinOutcome {
        saved,
        guild: id,
        name,
    }))
}

pub(crate) fn submit(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    request: &Application,
    now: i64,
) -> Result<Result<Outcome, &'static str>, StoreError> {
    if !current(snapshot, row) {
        return Ok(Err("角色资料已更新，请重新操作。"));
    }
    if !create::valid_name(&request.name)?
        || (!request.message.is_empty()
            && (request.message.trim().is_empty()
                || request.message.chars().any(char::is_control)
                || codec()?
                    .encode_text(&request.message)
                    .map_err(|_| invalid())?
                    .len()
                    > 240))
    {
        return Ok(Err("公会名或申请留言无效。"));
    }
    let Some(mut book) = book(snapshot)? else {
        return Ok(Err("未找到该公会。"));
    };
    let Some(mut directory) = by_name(&book, &request.name, roster, now)? else {
        return Ok(Err("未找到该公会。"));
    };
    let id = directory.id()?;
    let member = member(&book, row, now)?;
    if n(&member, "Guild")? != 0 {
        return Ok(if n(&member, "Guild")? == id {
            Ok(Outcome {
                saved: None,
                directory,
                target: row.clone(),
                joined: true,
            })
        } else {
            Err("本角色已加入其他公会。")
        });
    }
    if n(&member, "Left")? >= period(now)?.0 {
        return Ok(Err("退出公会后，次日早上 6 点才能重新加入。"));
    }
    let mode = n(&directory.group, "JoinMode")?;
    if !matches!(mode, 0 | 1) {
        return Ok(Err("该公会暂不接受申请。"));
    }
    if directory.members >= 300 {
        return Ok(Err("公会人数已满。"));
    }
    if mode == 1 {
        join(&mut book, row, member, id)?;
        let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
            return Ok(Err("保存失败，本次未加入公会，请稍后重试。"));
        };
        directory.members += 1;
        return Ok(Ok(Outcome {
            saved: Some(saved),
            directory,
            target: row.clone(),
            joined: true,
        }));
    }
    let key = format!("{id}:{}", row.id);
    let applications = apps_mut(&mut book)?;
    if let Some(old) = applications.get(&key) {
        return Ok(if s(old, "Account")? == row.account_id {
            Ok(Outcome {
                saved: None,
                directory,
                target: row.clone(),
                joined: false,
            })
        } else {
            Err("申请归属异常。")
        });
    }
    if applications
        .values()
        .filter(|a| n(a, "Character") == Ok(i64::from(row.id)))
        .count()
        >= 32
    {
        return Ok(Err("待处理申请已达到上限。"));
    }
    applications.insert(key,json!({"Guild":id,"Character":row.id,"Account":row.account_id,"Message":request.message,"Group":99,"Created":now}));
    let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
        return Ok(Err("保存失败，本次未提交申请，请稍后重试。"));
    };
    Ok(Ok(Outcome {
        saved: Some(saved),
        directory,
        target: row.clone(),
        joined: false,
    }))
}
pub(crate) fn cancel(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    guild: i32,
    now: i64,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    if !current(snapshot, row) {
        return Ok(None);
    }
    let Some(mut book) = book(snapshot)? else {
        return Ok(None);
    };
    let key = format!("{guild}:{}", row.id);
    if !book["Applications"]
        .get(&key)
        .is_some_and(|a| s(a, "Account") == Ok(row.account_id.as_str()))
    {
        return Ok(None);
    }
    apps_mut(&mut book)?.remove(&key);
    save(store, snapshot, row, roster, book, now)
}
#[derive(Clone, Copy)]
pub(crate) struct Decision {
    pub actor: u16,
    pub group: u8,
    pub approve: bool,
}
pub(crate) fn decide(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    request: Decision,
    now: i64,
) -> Result<Result<Outcome, &'static str>, StoreError> {
    if !current(snapshot, row) || request.actor == row.id {
        return Ok(Err("只有会长可以处理申请。"));
    }
    let Some(mut book) = book(snapshot)? else {
        return Ok(Err("只有会长可以处理申请。"));
    };
    let Some(group) = authorized_group(&book, row, 128)? else {
        return Ok(Err("只有会长可以处理申请。"));
    };
    let id = n(group, "Id")?;
    let key = format!("{id}:{}", request.actor);
    let Some(application) = book["Applications"]
        .get(&key)
        .filter(|a| n(a, "Group") == Ok(i64::from(request.group)))
    else {
        return Ok(Err("未找到该角色的有效申请。"));
    };
    let Some(target) = roster
        .iter()
        .find(|r| r.id == request.actor && s(application, "Account") == Ok(r.account_id.as_str()))
        .cloned()
    else {
        return Ok(Err("未找到该角色的有效申请。"));
    };
    let member = member(&book, &target, now)?;
    if request.approve && (n(&member, "Guild")? != 0 || n(&member, "Left")? >= period(now)?.0) {
        return Ok(Err("该角色当前不能加入公会。"));
    }
    let mut directory = directory(&book, id, roster, now)?.ok_or_else(invalid)?;
    if request.approve && directory.members >= 300 {
        return Ok(Err("公会人数已满。"));
    }
    if request.approve {
        join(&mut book, &target, member, id)?;
        directory.members += 1;
    } else {
        apps_mut(&mut book)?.remove(&key);
    }
    let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
        return Ok(Err("保存失败，本次未处理申请，请稍后重试。"));
    };
    Ok(Ok(Outcome {
        saved: Some(saved),
        directory,
        target,
        joined: request.approve,
    }))
}
pub(crate) fn list(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
) -> Result<Option<Vec<u8>>, StoreError> {
    if !current(snapshot, row) {
        return Ok(None);
    }
    let Some(book) = book(snapshot)? else {
        return Ok(None);
    };
    let Some(group) = authorized_group(&book, row, 128)? else {
        return Ok(None);
    };
    let id = n(group, "Id")?;
    let mut applications = if book["Applications"].is_null() {
        Vec::new()
    } else {
        map(&book["Applications"])?
            .values()
            .filter(|a| n(a, "Guild") == Ok(id))
            .collect::<Vec<_>>()
    };
    applications.sort_by_key(|a| (n(a, "Created").unwrap_or(0), n(a, "Character").unwrap_or(0)));
    let mut rows = Vec::new();
    for app in applications {
        let Some(role) = roster.iter().find(|r| {
            n(app, "Character") == Ok(i64::from(r.id))
                && s(app, "Account") == Ok(r.account_id.as_str())
        }) else {
            continue;
        };
        let mut item = u32::from(role.id).to_le_bytes().to_vec();
        put_text(&mut item, &role.name, 30)?;
        let state = role.state()?;
        let mut grow = state
            .get("grow_type")
            .and_then(Value::as_u64)
            .map(u8::try_from)
            .transpose()
            .map_err(|_| invalid())?
            .unwrap_or(0);
        if matches!(role.job, 9 | 10) && grow & 15 == 1 {
            grow &= 0xF0;
        }
        item.extend([role.job, grow, role.level, 0]);
        put_text(&mut item, s(app, "Message")?, 240)?;
        item.extend((n(app, "Created")?.clamp(0, i64::from(u32::MAX)) as u32).to_le_bytes());
        item.extend([0, u8::try_from(n(app, "Group")?).map_err(|_| invalid())?]);
        rows.push(item);
        if rows.len() == 128 {
            break;
        }
    }
    let mut body = vec![1];
    body.extend((rows.len() as u32).to_le_bytes());
    for row in rows {
        body.extend(row);
    }
    Ok(Some(body))
}
fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).map_err(|_| invalid())
}
fn put_text(body: &mut Vec<u8>, value: &str, max: usize) -> Result<(), StoreError> {
    let raw = codec()?.encode_text(value).map_err(|_| invalid())?;
    if raw.len() > max || value.chars().any(char::is_control) {
        return Err(invalid());
    }
    body.extend((raw.len() as u32).to_le_bytes());
    body.extend(raw);
    Ok(())
}
fn read_text(body: &[u8], at: &mut usize, max: usize) -> Result<Option<String>, StoreError> {
    let Some(len) = body.get(*at..at.saturating_add(4)) else {
        return Ok(None);
    };
    let len = u32::from_le_bytes(len.try_into().map_err(|_| invalid())?) as usize;
    *at += 4;
    if len > max {
        return Ok(None);
    }
    let Some(raw) = body.get(*at..at.saturating_add(len)) else {
        return Ok(None);
    };
    *at += len;
    Ok(codec()?.decode_optional_text(raw, max).ok())
}
pub(crate) fn padding(body: &[u8], at: usize) -> bool {
    body.get(at..)
        .is_some_and(|r| r.len() < 16 && r.iter().all(|b| *b == 0))
}
pub(crate) fn parse_name(body: &[u8]) -> Result<Option<String>, StoreError> {
    let mut at = 0;
    Ok(read_text(body, &mut at, 49)?.filter(|name| !name.trim().is_empty() && padding(body, at)))
}
pub(crate) struct Application {
    pub name: String,
    pub message: String,
}
pub(crate) fn parse_application(body: &[u8]) -> Result<Option<Application>, StoreError> {
    let mut at = 0;
    let Some(name) = read_text(body, &mut at, 49)?.filter(|name| !name.trim().is_empty()) else {
        return Ok(None);
    };
    let message = if padding(body, at) {
        String::new()
    } else {
        let Some(message) = read_text(body, &mut at, 240)?.filter(|_| padding(body, at)) else {
            return Ok(None);
        };
        message
    };
    Ok(Some(Application { name, message }))
}
pub(crate) fn parse_decision(op: u16, body: &[u8]) -> Option<(Decision, usize)> {
    let approve = op == 350;
    let width = if approve { 5 } else { 8 };
    if body.len() < width || !padding(body, width) {
        return None;
    }
    let actor = u16::try_from(i32::from_le_bytes(body[..4].try_into().ok()?))
        .ok()
        .filter(|id| *id > 0)?;
    let group = if approve {
        body[4]
    } else {
        u8::try_from(u32::from_le_bytes(body[4..8].try_into().ok()?)).ok()?
    };
    (group == 99).then_some((
        Decision {
            actor,
            group,
            approve,
        },
        width,
    ))
}
pub(crate) fn directory_packet(directory: &Directory, opcode: u16) -> Result<Vec<u8>, StoreError> {
    let g = &directory.group;
    let mut body = vec![1];
    let id = directory.id()? as u32;
    if opcode == 737 || opcode == 348 {
        body.extend(id.to_le_bytes());
    }
    put_text(&mut body, s(g, "Name")?, 49)?;
    if opcode == 737 {
        body.extend((directory.members as u16).to_le_bytes());
    }
    put_text(&mut body, &directory.leader.name, 30)?;
    match opcode {
        347 => {
            body.extend((directory.members as u32).to_le_bytes());
            body.extend(300u32.to_le_bytes());
            body.push(n(g, "JoinMode")? as u8);
        }
        348 => {
            body.extend((directory.members as u32).to_le_bytes());
            body.push(n(g, "JoinMode")? as u8);
        }
        737 => {
            let tags = n(g, "Tags")? as u32;
            body.extend(0u32.to_le_bytes());
            let bits = (0..7)
                .filter(|bit| tags & (1u32 << bit) != 0)
                .map(|b| b as u8)
                .collect::<Vec<_>>();
            body.push(bits.len() as u8);
            body.extend(bits);
            put_text(&mut body, s(g, "Introduction")?, 240)?;
            body.push(n(g, "JoinMode")? as u8);
            body.extend(tags.to_le_bytes());
            body.extend(0u32.to_le_bytes());
            body.extend((n(g, "Created")? as u32).to_le_bytes());
            body.extend(300u32.to_le_bytes());
            body.extend(0u32.to_le_bytes());
            body.extend([1, 1]);
        }
        _ => return Err(invalid()),
    }
    Ok(body)
}

pub(crate) fn pending(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
) -> Result<Vec<u8>, StoreError> {
    if !current(snapshot, row) {
        return Ok(vec![0]);
    }
    let Some(book) = book(snapshot)? else {
        return Ok(vec![0]);
    };
    crate::guild_packets::pending(&book, row, roster)
}
pub(crate) fn view_for(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Option<GuildView>, StoreError> {
    if !current(snapshot, row) {
        return Ok(None);
    }
    let Some(book) = book(snapshot)? else {
        return Ok(None);
    };
    view(&book, row, roster, &snapshot.globals, now)
}

pub(crate) fn invite_view(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Option<GuildView>, StoreError> {
    if !current(snapshot, row) {
        return Ok(None);
    }
    let Some(book) = book(snapshot)? else {
        return Ok(None);
    };
    if authorized_group(&book, row, 32)?.is_none() {
        return Ok(None);
    }
    view(&book, row, roster, &snapshot.globals, now)
}
pub(crate) fn join_invitation(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    inviter: &CharacterRecord,
    target: &CharacterRecord,
    roster: &[CharacterRecord],
    guild: i64,
    now: i64,
) -> Result<Option<Outcome>, StoreError> {
    if !current(snapshot, inviter)
        || inviter.id == target.id
        || inviter.account_id == target.account_id
        || !roster.iter().any(|r| r == target)
    {
        return Ok(None);
    }
    let Some(mut book) = book(snapshot)? else {
        return Ok(None);
    };
    let Some(group) = authorized_group(&book, inviter, 32)? else {
        return Ok(None);
    };
    if n(group, "Id")? != guild {
        return Ok(None);
    }
    let member = member(&book, target, now)?;
    if n(&member, "Guild")? != 0 || n(&member, "Left")? >= period(now)?.0 {
        return Ok(None);
    }
    let Some(mut directory) = directory(&book, guild, roster, now)? else {
        return Ok(None);
    };
    if directory.members >= 300 {
        return Ok(None);
    }
    join(&mut book, target, member, guild)?;
    let Some(saved) = save(store, snapshot, inviter, roster, book, now)? else {
        return Ok(None);
    };
    directory.members += 1;
    Ok(Some(Outcome {
        saved: Some(saved),
        directory,
        target: target.clone(),
        joined: true,
    }))
}
pub(crate) fn parse_invite(body: &[u8]) -> Result<Option<String>, StoreError> {
    if body.len() < 5 || body[0] != 99 {
        return Ok(None);
    }
    let mut at = 1;
    Ok(read_text(body, &mut at, 30)?.filter(|name| !name.trim().is_empty() && padding(body, at)))
}
pub(crate) fn invite_packet(view: &GuildView, inviter: &str) -> Result<Vec<u8>, StoreError> {
    let group = &view.group;
    let mut body = Vec::new();
    put_text(&mut body, s(group, "Name")?, 49)?;
    put_text(&mut body, inviter, 30)?;
    put_text(&mut body, s(group, "Introduction")?, 240)?;
    body.extend(0u32.to_le_bytes());
    body.extend((view.members.len() as u16).to_le_bytes());
    let tags = n(group, "Tags")? as u32;
    let bits = (0..7)
        .filter(|bit| tags & (1u32 << bit) != 0)
        .map(|b| b as u8)
        .collect::<Vec<_>>();
    body.push(bits.len() as u8);
    body.extend(bits);
    body.extend((n(group, "Id")? as u32).to_le_bytes());
    put_text(&mut body, &view.leader.name, 30)?;
    body.extend(tags.to_le_bytes());
    body.extend(0u32.to_le_bytes());
    body.extend((n(group, "Created")? as u32).to_le_bytes());
    body.extend(300u32.to_le_bytes());
    let tier = n(group, "Tier")?;
    body.extend((tier as u32).to_le_bytes());
    let xp = n(group, "Xp")?;
    let level = (1 + crate::guild_packets::GOALS
        .iter()
        .filter(|goal| **goal <= xp)
        .count() as i64)
        .min(tier * 10);
    body.extend((level as u32).to_le_bytes());
    Ok(body)
}
pub(crate) fn invite_result(accepted: bool, target: &str) -> Result<Vec<u8>, StoreError> {
    let mut body = vec![u8::from(accepted)];
    put_text(&mut body, target, 30)?;
    Ok(body)
}

fn member_grade(group: &Value, actor: u16) -> Result<u64, StoreError> {
    if n(group, "Leader")? == i64::from(actor) {
        return Ok(1);
    }
    group["Extension"]["Grades"]
        .get(actor.to_string())
        .map_or(Some(4), Value::as_u64)
        .filter(|grade| (1..=6).contains(grade))
        .ok_or_else(invalid)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MembershipAction {
    Leave,
    Expel(String),
}
pub(crate) enum MembershipChat {
    PrepareLeave,
    ConfirmLeave(String),
    Expel(String),
}
pub(crate) fn parse_membership(
    body: &[u8],
    own: &str,
) -> Result<Option<MembershipAction>, StoreError> {
    let Some(&group) = body.first() else {
        return Ok(None);
    };
    let mut at = 1;
    let Some(name) = read_text(body, &mut at, 30)?.filter(|_| at == body.len()) else {
        return Ok(None);
    };
    if matches!(group, 0 | 99) && (name.is_empty() || name == own) {
        return Ok(Some(MembershipAction::Leave));
    }
    if group == 99 && !name.is_empty() && name != own {
        return Ok(Some(MembershipAction::Expel(name)));
    }
    Ok(None)
}
pub(crate) fn membership_chat(body: &[u8]) -> Result<Option<MembershipChat>, StoreError> {
    if body.len() < 11 || !matches!(body[0], 2 | 3) {
        return Ok(None);
    }
    let mut at = 7;
    let Some(line) = read_text(body, &mut at, 154)?.filter(|_| at == body.len()) else {
        return Ok(None);
    };
    let mut parts = line.trim().splitn(2, ' ');
    let command = parts.next().unwrap_or_default().trim();
    let argument = parts.next().unwrap_or_default().trim().to_owned();
    Ok(match command {
        "退出公会" => Some(MembershipChat::PrepareLeave),
        "确认退会" => Some(MembershipChat::ConfirmLeave(argument)),
        "公会移除" => Some(MembershipChat::Expel(argument)),
        _ => None,
    })
}
pub(crate) struct MembershipOutcome {
    pub saved: PreparedSessionCommand,
    pub guild: i64,
    pub name: String,
    pub target: CharacterRecord,
    pub self_exit: bool,
    pub message: String,
}
fn exit_member(mut member: Value, today: i64, voluntary: bool) -> Value {
    member["Guild"] = json!(0);
    if voluntary {
        member["Left"] = json!(today);
    }
    member["SoloGoal"] = json!(false);
    member["Memo"] = json!("");
    member
}
pub(crate) fn membership(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    action: MembershipAction,
    now: i64,
) -> Result<Result<MembershipOutcome, String>, StoreError> {
    let reject = |message: &str| Ok(Err(message.to_owned()));
    if !current(snapshot, row) {
        return reject("角色资料已更新，请重新操作。");
    }
    let Some(mut book) = book(snapshot)? else {
        return reject("请先加入公会。");
    };
    let actor_member = member(&book, row, now)?;
    let (day, week, month) = period(now)?;
    if n(&actor_member, "Week")? > week
        || n(&actor_member, "Month")? > month
        || n(&actor_member, "Login")? > day
        || n(&actor_member, "Speech")? > day
    {
        return reject("请检查本机日期。");
    }
    let id = n(&actor_member, "Guild")?;
    let Some(mut group) = book["Groups"].get(id.to_string()).cloned() else {
        return reject("请先加入公会。");
    };
    let owner = n(&group, "Leader")? == i64::from(row.id);
    let name = s(&group, "Name")?.to_owned();
    let people = map(&book["People"])?
        .iter()
        .filter(|(_, m)| n(m, "Guild") == Ok(id))
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let (target, self_exit, message) = match action {
        MembershipAction::Leave => {
            if owner && people.len() != 1 {
                return reject("请先转让会长或移除其他角色。");
            }
            if owner {
                return reject("会长请转让职位，或输入“解散公会 公会名”。");
            }
            book["People"][row.id.to_string()] = exit_member(actor_member, day, true);
            (
                row.clone(),
                true,
                "已退出公会，次日早上 6 点后可重新加入。".to_owned(),
            )
        }
        MembershipAction::Expel(target_name) => {
            if authorized_group(&book, row, 1 << 10)?.is_none() {
                return reject("当前职位没有该项权限。");
            }
            let Some(target) = roster
                .iter()
                .find(|r| {
                    r.id != row.id && r.name == target_name && people.contains(&r.id.to_string())
                })
                .cloned()
            else {
                return reject("请选择本公会的另一名角色。");
            };
            if member_grade(&group, row.id)? >= member_grade(&group, target.id)? {
                return reject("不能移除同级或更高职位成员。");
            }
            let target_member = member(&book, &target, now)?;
            book["People"][target.id.to_string()] = exit_member(target_member, day, false);
            book["People"][row.id.to_string()] = actor_member;
            roll_group(&mut group, now)?;
            book["Groups"][id.to_string()] = group;
            (target, false, format!("已移除 {target_name}。"))
        }
    };
    let _ = apps_mut(&mut book)?;
    let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
        return reject(create::SAVE_FAILED);
    };
    Ok(Ok(MembershipOutcome {
        saved,
        guild: id,
        name,
        target,
        self_exit,
        message,
    }))
}
pub(crate) fn exit_packet(name: &str, target: &str) -> Result<Vec<u8>, StoreError> {
    let mut body = vec![1, 99];
    put_text(&mut body, name, 30)?;
    body.push(0);
    put_text(&mut body, target, 30)?;
    Ok(body)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ManagementAction {
    Announce(String),
    Memo(String),
    Delegate(String),
    Disband,
}
pub(crate) enum ManagementChat {
    Direct(ManagementAction),
    PrepareDisband(String),
    ConfirmDisband(String),
}
pub(crate) fn parse_management(
    opcode: u16,
    body: &[u8],
) -> Result<Option<ManagementAction>, StoreError> {
    if opcode == 303 {
        return Ok(body.is_empty().then_some(ManagementAction::Disband));
    }
    let mut at = usize::from(opcode == 155);
    let maximum = if opcode == 154 { 160 } else { 30 };
    let Some(value) = read_text(body, &mut at, maximum)?.filter(|_| at == body.len()) else {
        return Ok(None);
    };
    Ok(match opcode {
        154 => Some(ManagementAction::Announce(value)),
        155 => Some(ManagementAction::Delegate(value)),
        224 => Some(ManagementAction::Memo(value)),
        _ => None,
    })
}
pub(crate) fn management_chat(body: &[u8]) -> Result<Option<ManagementChat>, StoreError> {
    if body.len() < 11 || !matches!(body[0], 2 | 3) {
        return Ok(None);
    }
    let mut at = 7;
    let Some(line) = read_text(body, &mut at, 154)?.filter(|_| at == body.len()) else {
        return Ok(None);
    };
    let mut parts = line.trim().splitn(2, ' ');
    let command = parts.next().unwrap_or_default().trim();
    let argument = parts.next().unwrap_or_default().trim().to_owned();
    Ok(match command {
        "公会公告" => Some(ManagementChat::Direct(ManagementAction::Announce(argument))),
        "公会留言" => Some(ManagementChat::Direct(ManagementAction::Memo(argument))),
        "公会转让" => Some(ManagementChat::Direct(ManagementAction::Delegate(argument))),
        "解散公会" => Some(ManagementChat::PrepareDisband(argument)),
        "确认解散" => Some(ManagementChat::ConfirmDisband(argument)),
        _ => None,
    })
}
pub(crate) struct ManagementOutcome {
    pub saved: PreparedSessionCommand,
    pub guild: i64,
    pub target: Option<CharacterRecord>,
    pub message: String,
    pub action: ManagementAction,
}
fn valid_line(value: &str, maximum: usize) -> Result<bool, StoreError> {
    Ok(!value.trim().is_empty()
        && !value.chars().any(char::is_control)
        && codec()?
            .encode_text(value)
            .is_ok_and(|raw| raw.len() <= maximum))
}
pub(crate) fn management(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    action: ManagementAction,
    now: i64,
) -> Result<Result<ManagementOutcome, String>, StoreError> {
    let reject = |message: &str| Ok(Err(message.to_owned()));
    if !current(snapshot, row) {
        return reject("角色资料已更新，请重新操作。");
    }
    let Some(mut book) = book(snapshot)? else {
        return reject("请先加入公会。");
    };
    let mut actor_member = member(&book, row, now)?;
    let (day, week, month) = period(now)?;
    if n(&actor_member, "Week")? > week
        || n(&actor_member, "Month")? > month
        || n(&actor_member, "Login")? > day
        || n(&actor_member, "Speech")? > day
    {
        return reject("请检查本机日期。");
    }
    let id = n(&actor_member, "Guild")?;
    let Some(mut group) = book["Groups"].get(id.to_string()).cloned() else {
        return reject("请先加入公会。");
    };
    let owner = n(&group, "Leader")? == i64::from(row.id);
    let people = map(&book["People"])?
        .iter()
        .filter(|(_, m)| n(m, "Guild") == Ok(id))
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let mut target = None;
    let message = match &action {
        ManagementAction::Announce(text) => {
            if authorized_group(&book, row, 1 << 4)?.is_none() || !valid_line(text, 160)? {
                return reject("需要公告权限，公告最多 80 个汉字。");
            }
            group["Notice"] = json!(text);
            "公会公告已更新。".to_owned()
        }
        ManagementAction::Memo(text) => {
            if !valid_line(text, 28)? {
                return reject("留言请控制在 14 个汉字内。");
            }
            actor_member["Memo"] = json!(text);
            "个人留言已更新。".to_owned()
        }
        ManagementAction::Delegate(name) => {
            if !owner {
                return reject("当前职位没有该项权限。");
            }
            let Some(candidate) = roster
                .iter()
                .find(|r| r.id != row.id && r.name == *name && people.contains(&r.id.to_string()))
                .cloned()
            else {
                return reject("请选择本公会的另一名角色。");
            };
            group["Leader"] = json!(candidate.id);
            target = Some(candidate);
            format!("已转让给 {name}。")
        }
        ManagementAction::Disband => {
            if !owner {
                return reject("只有会长可以解散。");
            }
            if people.len() != 1 {
                return reject("请先转让会长或移除其他角色。");
            }
            actor_member = exit_member(actor_member, day, true);
            book["Groups"]
                .as_object_mut()
                .ok_or_else(invalid)?
                .remove(&id.to_string());
            apps_mut(&mut book)?.retain(|_, application| n(application, "Guild") != Ok(id));
            "公会已解散，次日早上 6 点后可以重新建会。".to_owned()
        }
    };
    book["People"][row.id.to_string()] = actor_member;
    if !matches!(&action, ManagementAction::Disband) {
        roll_group(&mut group, now)?;
        book["Groups"][id.to_string()] = group;
    }
    let _ = apps_mut(&mut book)?;
    let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
        return reject(create::SAVE_FAILED);
    };
    Ok(Ok(ManagementOutcome {
        saved,
        guild: id,
        target,
        message,
        action,
    }))
}
pub(crate) fn management_notice(
    action: &ManagementAction,
    actor: &str,
) -> Result<Option<(u16, Vec<u8>)>, StoreError> {
    let mut body = Vec::new();
    match action {
        ManagementAction::Announce(text) => {
            put_text(&mut body, text, 255)?;
            Ok(Some((141, body)))
        }
        ManagementAction::Memo(text) => {
            put_text(&mut body, actor, 30)?;
            put_text(&mut body, text, 30)?;
            Ok(Some((197, body)))
        }
        _ => Ok(None),
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ReadOnlyChat {
    Members,
    Status,
}
pub(crate) fn readonly_chat(body: &[u8]) -> Result<Option<ReadOnlyChat>, StoreError> {
    if body.len() < 11 || !matches!(body[0], 2 | 3) {
        return Ok(None);
    }
    let mut at = 7;
    let Some(line) = read_text(body, &mut at, 154)?.filter(|_| at == body.len()) else {
        return Ok(None);
    };
    let command = line.trim().split(' ').next().unwrap_or_default();
    Ok(match command {
        "公会成员" => Some(ReadOnlyChat::Members),
        "公会信息" => Some(ReadOnlyChat::Status),
        _ => None,
    })
}

/// Source normal Town C17 donation command. Invalid amounts remain guild
/// feedback, not public chat. The first-contract service alone admits the
/// exact verified 60,000 own-founder donation.
pub(crate) fn first_contract_donation_chat(body: &[u8]) -> Result<Option<i32>, StoreError> {
    if body.len() < 11 || !matches!(body[0], 2 | 3) {
        return Ok(None);
    }
    let mut at = 7;
    let Some(line) = read_text(body, &mut at, 154)?.filter(|_| at == body.len()) else {
        return Ok(None);
    };
    let mut parts = line.trim().splitn(2, ' ');
    if parts.next().unwrap_or_default().trim() != "公会捐款" {
        return Ok(None);
    }
    Ok(Some(
        parts
            .next()
            .unwrap_or_default()
            .trim()
            .parse::<i32>()
            .unwrap_or(0),
    ))
}

/// The source hall request may complete due guild crafts. That is a
/// separate unimplemented reward/production transaction; never simulate its
/// success or deliver anything from this strictly read-only route.
pub(crate) fn hall_readonly_allowed(view: &GuildView, now: i64) -> Result<bool, StoreError> {
    hall_no_due_work(&view.group["Extension"]["Benefits"], view.character, now)
}
fn hall_no_due_work(benefits: &Value, actor: u16, now: i64) -> Result<bool, StoreError> {
    for benefit in super::list(benefits)? {
        let craft = benefit["Craft"].as_bool().ok_or_else(invalid)?;
        let character = n(benefit, "Character")?;
        let ends = n(benefit, "Ends")?;
        if craft && ends <= now && (character == 0 || character == i64::from(actor)) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) struct MemberPanel {
    pub view: GuildView,
    pub members: Vec<Value>,
}
pub(crate) fn member_panel(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Option<MemberPanel>, StoreError> {
    if !current(snapshot, row) {
        return Ok(None);
    }
    let Some(book) = book(snapshot)? else {
        return Ok(None);
    };
    let Some(view) = view(&book, row, roster, &snapshot.globals, now)? else {
        return Ok(None);
    };
    let members = view
        .members
        .iter()
        .map(|r| member(&book, r, now))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(MemberPanel { view, members }))
}

pub(crate) fn member_chat_lines(panel: &MemberPanel) -> Result<Vec<String>, StoreError> {
    if panel.members.len() != panel.view.members.len() || panel.members.len() > 300 {
        return Err(invalid());
    }
    panel
        .view
        .members
        .iter()
        .zip(&panel.members)
        .map(|(row, member)| {
            let title = if row.id == panel.view.leader.id {
                "会长"
            } else {
                "会员"
            };
            Ok(format!(
                "{title} {}，{} 级，本周贡献 {}。{}",
                row.name,
                row.level,
                n(member, "Points")?,
                s(member, "Memo")?
            ))
        })
        .collect()
}

// Source Status is a projection of existing current guild and requester
// fields. No inventory mutations, rewards, or other account holdings.
pub(crate) fn guild_status_chat(
    view: &GuildView,
    row: &CharacterRecord,
    now: i64,
) -> Result<Result<String, &'static str>, StoreError> {
    let m = &view.self_member;
    let g = &view.group;
    let (day, week, month) = period(now)?;
    if n(m, "Week")? > week
        || n(m, "Month")? > month
        || n(m, "Login")? > day
        || n(m, "Speech")? > day
    {
        return Ok(Err("请检查本机日期。"));
    }
    let tier = usize::try_from(n(g, "Tier")?).map_err(|_| invalid())?;
    let title = ["", "初级", "中级", "高级", "守护之翼", "征服之翼"]
        .get(tier)
        .ok_or_else(invalid)?;
    let xp = n(g, "Xp")?;
    let level = (tier * 10).min(
        1 + crate::guild_packets::GOALS
            .iter()
            .filter(|goal| xp >= **goal)
            .count(),
    );
    let coins = crate::inventory::rows(&row.state()?)?
        .iter()
        .filter(|(_, item, _)| *item == 490011648)
        .fold(0i64, |sum, (_, _, count)| sum.saturating_add(*count))
        .clamp(0, i64::from(i32::MAX));
    Ok(Ok(format!(
        "{} · {title} {level} 级，{} 人，会长 {}。经验 {xp}，资金 {}，晶体 {}。本周 {}，本月 {}/1100，待领硬币 {}，持有 {coins}。",
        s(g, "Name")?,
        view.members.len(),
        view.leader.name,
        n(g, "Funds")?,
        n(g, "Crystals")?,
        n(m, "Points")?,
        n(m, "Monthly")?,
        n(m, "Due")?
    )))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GradeAction {
    Assign { name: String, grade: u8 },
    Permissions { grade: u8, mask: u32 },
    Name { grade: u8, label: String },
}
pub(crate) fn parse_grade(opcode: u16, body: &[u8]) -> Result<Option<GradeAction>, StoreError> {
    Ok(match opcode {
        126 if body.len() >= 7 && body[0] == 99 => {
            let mut at = 1;
            read_text(body, &mut at, 30)?
                .filter(|_| at == body.len() - 1)
                .map(|name| GradeAction::Assign {
                    name,
                    grade: body[at],
                })
        }
        740 if body.len() == 5 => Some(GradeAction::Permissions {
            grade: body[0],
            mask: u32::from_le_bytes(body[1..].try_into().map_err(|_| invalid())?),
        }),
        741 if body.len() >= 6 => {
            let mut at = 1;
            read_text(body, &mut at, 23)?
                .filter(|_| at == body.len())
                .map(|label| GradeAction::Name {
                    grade: body[0],
                    label,
                })
        }
        _ => None,
    })
}
pub(crate) struct GradeOutcome {
    pub saved: Option<PreparedSessionCommand>,
    pub guild: i64,
    pub previous_circles: Value,
}
fn grade_mask(group: &Value, grade: u8) -> Result<u64, StoreError> {
    let default = match grade {
        1 => 0x1ffffe,
        2 => (1 << 4) | (1 << 5) | (1 << 7) | (1 << 10) | (1 << 14) | (1 << 15) | (1 << 18),
        3 => (1 << 5) | (1 << 14) | (1 << 15),
        4 => (1 << 14) | (1 << 15),
        5 => 1 << 14,
        _ => 0,
    };
    if grade == 1 {
        return Ok(default);
    }
    group["Extension"]["Permissions"]
        .get(grade.to_string())
        .map_or(Some(default), Value::as_u64)
        .filter(|mask| *mask <= u64::from(u32::MAX))
        .ok_or_else(invalid)
}
fn grade_label(group: &Value, grade: u8) -> Result<&str, StoreError> {
    let defaults = [
        "会长",
        "副会长",
        "优秀会员",
        "普通会员",
        "新进会员",
        "临时会员",
    ];
    group["Extension"]["GradeNames"]
        .get(grade.to_string())
        .map_or(Some(defaults[usize::from(grade - 1)]), Value::as_str)
        .ok_or_else(invalid)
}
pub(crate) struct GradeRequest<'a> {
    pub action: GradeAction,
    pub receipt: &'a str,
    pub input: &'a str,
    pub now: i64,
}
pub(crate) fn grade_change(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    request: GradeRequest<'_>,
) -> Result<Result<GradeOutcome, String>, StoreError> {
    let GradeRequest {
        action,
        receipt,
        input,
        now,
    } = request;
    let reject = |message: &str| Ok(Err(message.to_owned()));
    if !current(snapshot, row) {
        return reject("公会或角色资料已变化。");
    }
    let Some(mut book) = book(snapshot)? else {
        return reject("公会或角色资料已变化。");
    };
    let Some(actor_member) = book["People"].get(row.id.to_string()) else {
        return reject("公会或角色资料已变化。");
    };
    let id = n(actor_member, "Guild")?;
    let Some(mut group) = book["Groups"].get(id.to_string()).cloned() else {
        return reject("公会或角色资料已变化。");
    };
    if receipt.is_empty() || receipt.len() > 160 || input.len() > 4096 {
        return reject("请求编号无效。");
    }
    let previous_circles = group["Extension"]["Circles"].clone();
    if let Some(replay) = group["Extension"]["Receipts"].get(receipt) {
        return if s(replay, "Input")? == input {
            Ok(Ok(GradeOutcome {
                saved: None,
                guild: id,
                previous_circles,
            }))
        } else {
            reject("请求编号已用于其他操作。")
        };
    }
    super::advance(&mut group, now)?;
    let grade = match &action {
        GradeAction::Assign { grade, .. }
        | GradeAction::Permissions { grade, .. }
        | GradeAction::Name { grade, .. } => *grade,
    };
    if !(2..=5).contains(&grade) {
        return reject("职位编号无效。");
    }
    match action {
        GradeAction::Assign { name, grade } => {
            let people = map(&book["People"])?;
            let Some(target) = roster.iter().find(|r| {
                r.name == name
                    && people
                        .get(&r.id.to_string())
                        .is_some_and(|m| n(m, "Guild") == Ok(id))
            }) else {
                return reject("当前职位没有任命权限。");
            };
            let actor_grade = member_grade(&group, row.id)?;
            if authorized_group(&book, row, 1 << 11)?.is_none()
                || i64::from(target.id) == n(&group, "Leader")?
                || target.id == row.id
                || actor_grade >= u64::from(grade)
                || actor_grade >= member_grade(&group, target.id)?
            {
                return reject("当前职位没有任命权限。");
            }
            group["Extension"]["Grades"][target.id.to_string()] = json!(grade);
            group["Extension"]["Circles"]
                .as_object_mut()
                .ok_or_else(invalid)?
                .retain(|_, circle| n(circle, "Leader") != Ok(i64::from(target.id)));
        }
        GradeAction::Permissions { grade, mask } => {
            if n(&group, "Leader")? != i64::from(row.id) {
                return reject("仅会长可以修改职位设置。");
            }
            if ((u64::from(mask) ^ grade_mask(&group, grade)?) & !0x1fdcb2) != 0 {
                return reject("包含不可编辑的权限。");
            }
            group["Extension"]["Permissions"][grade.to_string()] = json!(mask);
        }
        GradeAction::Name { grade, label } => {
            if n(&group, "Leader")? != i64::from(row.id) {
                return reject("仅会长可以修改职位设置。");
            }
            if !valid_line(&label, 23)? {
                return reject("职位名为空、过长或重复。");
            }
            for other in 1..=5 {
                if other != grade && grade_label(&group, other)? == label {
                    return reject("职位名为空、过长或重复。");
                }
            }
            group["Extension"]["GradeNames"][grade.to_string()] = json!(label);
        }
    }
    let revision = n(&group["Extension"], "Revision")?;
    let Some(revision) = revision.checked_add(1) else {
        return reject("本次操作未保存，请刷新后重试。");
    };
    group["Extension"]["Revision"] = json!(revision);
    group["Extension"]["Receipts"][receipt] =
        json!({"Input":input,"Message":"职位设置已保存。","Value":0});
    book["Groups"][id.to_string()] = group;
    let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
        return reject("本次操作未保存，请刷新后重试。");
    };
    Ok(Ok(GradeOutcome {
        saved: Some(saved),
        guild: id,
        previous_circles,
    }))
}

pub(crate) fn grade_display(view: &GuildView) -> Result<u8, StoreError> {
    u8::try_from(member_grade(&view.group, view.character)?).map_err(|_| invalid())
}
pub(crate) fn scene_identity(view: &GuildView) -> Result<(u32, u32), StoreError> {
    let circle = map(&view.group["Extension"]["Circles"])?
        .values()
        .find(|c| {
            c["Members"].as_array().is_some_and(|ids| {
                ids.iter()
                    .any(|id| id.as_u64() == Some(u64::from(view.character)))
            })
        })
        .map(|c| n(c, "Id"))
        .transpose()?
        .unwrap_or(0);
    Ok((
        u32::try_from(n(&view.group, "Id")?).map_err(|_| invalid())?,
        u32::try_from(circle).map_err(|_| invalid())?,
    ))
}

pub(crate) struct EnvelopeView {
    pub view: GuildView,
    pub taken: u32,
    pub spent: u32,
}
pub(crate) fn envelope_view(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Option<EnvelopeView>, StoreError> {
    if !current(snapshot, row) {
        return Ok(None);
    }
    let Some(book) = book(snapshot)? else {
        return Ok(None);
    };
    let Some(view) = view(&book, row, roster, &snapshot.globals, now)? else {
        return Ok(None);
    };
    let (day, _, _) = period(now)?;
    let start = dof100_domain::FatigueDay::from_unix_seconds(now)
        .ordinal()
        .checked_mul(86_400)
        .and_then(|value| value.checked_sub(7_200))
        .ok_or_else(invalid)?;
    let mut historical = 0u32;
    for group in map(&book["Groups"])?.values() {
        for envelope in super::list(&group["Extension"]["Envelopes"])? {
            for take in super::list(&envelope["Takes"])? {
                if s(take, "Account")? == row.account_id && n(take, "At")? >= start {
                    historical = historical.checked_add(1).ok_or_else(invalid)?;
                }
            }
        }
    }
    let (taken, spent) = if let Some(daily) = book["EnvelopeAccounts"].get(row.account_id.as_str())
    {
        let saved_day = daily
            .get("Day")
            .map_or(Some(0), Value::as_i64)
            .ok_or_else(invalid)?;
        if saved_day == day {
            let counter = |key: &str| {
                daily
                    .get(key)
                    .map_or(Some(0), Value::as_u64)
                    .and_then(|value| u32::try_from(value).ok())
                    .ok_or_else(invalid)
            };
            (counter("Taken")?, counter("Spent")?)
        } else {
            (0, 0)
        }
    } else {
        (0, 0)
    };
    Ok(Some(EnvelopeView {
        view,
        taken: historical.max(taken),
        spent,
    }))
}

/// The only contribution path here is a valid, delivered guild chat from
/// the current sender. There is no client-provided point amount.
pub(crate) fn first_chat_contribution(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    text: &str,
    now: i64,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    if !current(snapshot, row)
        || !valid_line(text, 255)?
        || crate::social_state::standing(&snapshot.globals, &row.account_id, i32::from(row.id))?
            >= 300
    {
        return Ok(None);
    }
    let Some(mut book) = book(snapshot)? else {
        return Ok(None);
    };
    let Some(view) = view(&book, row, roster, &snapshot.globals, now)? else {
        return Ok(None);
    };
    let mut actor_member = member(&book, row, now)?;
    let (day, week, month) = period(now)?;
    if n(&actor_member, "Week")? > week
        || n(&actor_member, "Month")? > month
        || n(&actor_member, "Login")? > day
        || n(&actor_member, "Speech")? >= day
    {
        return Ok(None);
    }
    actor_member["Speech"] = json!(day);
    for field in ["Points", "Monthly"] {
        actor_member[field] = super::checked_i32(
            n(&actor_member, field)?
                .checked_add(50)
                .ok_or_else(invalid)?,
        )?;
    }
    actor_member["Total"] = json!(
        n(&actor_member, "Total")?
            .checked_add(50)
            .ok_or_else(invalid)?
    );
    let id = n(&view.group, "Id")?;
    roll_group(&mut book["Groups"][id.to_string()], now)?;
    book["People"][row.id.to_string()] = actor_member;
    let _ = apps_mut(&mut book)?;
    save(store, snapshot, row, roster, book, now)
}

pub(crate) struct CircleCommand {
    pub id: u32,
    pub action: u32,
    name: String,
    description: String,
    code: String,
    target: u16,
    secret: bool,
}
fn circle_field(body: &[u8], start: usize, width: usize) -> Result<Option<String>, StoreError> {
    let bytes = &body[start..start + width];
    let end = bytes.iter().position(|&byte| byte == 0).unwrap_or(width);
    Ok(codec()?.decode_optional_text(&bytes[..end], width).ok())
}
pub(crate) fn parse_circle(body: &[u8]) -> Result<Option<CircleCommand>, StoreError> {
    if body.len() != 118 {
        return Ok(None);
    }
    let id = u32::from_le_bytes(body[13..17].try_into().map_err(|_| invalid())?);
    let action = u32::from_le_bytes(body[114..118].try_into().map_err(|_| invalid())?);
    if action == 11 {
        return Ok(Some(CircleCommand {
            id,
            action,
            name: String::new(),
            description: String::new(),
            code: String::new(),
            target: 0,
            secret: false,
        }));
    }
    let Ok(target) = u16::try_from(u32::from_le_bytes(
        body[109..113].try_into().map_err(|_| invalid())?,
    )) else {
        return Ok(None);
    };
    let (Some(name), Some(description), Some(code)) = (
        circle_field(body, 23, 30)?,
        circle_field(body, 53, 51)?,
        circle_field(body, 104, 5)?,
    ) else {
        return Ok(None);
    };
    Ok(Some(CircleCommand {
        id,
        action,
        name,
        description,
        code,
        target,
        secret: body[18] == 1,
    }))
}
fn circle_code_valid(code: &str) -> bool {
    (1..=4).contains(&code.len()) && code.bytes().all(|byte| byte.is_ascii_alphanumeric())
}
fn circle_code_matches(code: &str, stored: &str) -> Result<bool, StoreError> {
    use subtle::ConstantTimeEq;
    if stored.is_empty() {
        return Ok(code.is_empty());
    }
    if !circle_code_valid(code) {
        return Ok(false);
    }
    if stored.starts_with("pbkdf2-sha256$") {
        return crate::auth::check_csharp_password(code, Some(stored));
    }
    // Existing source records are accepted only in the actual source legacy
    // short-code shape. Never emit or duplicate their stored access value.
    Ok(circle_code_valid(stored) && bool::from(stored.as_bytes().ct_eq(code.as_bytes())))
}
fn circle_new_code(code: &str, old: Option<&str>) -> Result<String, StoreError> {
    if let Some(old) = old.filter(|old| old.starts_with("pbkdf2-sha256$"))
        && circle_code_matches(code, old)?
    {
        return Ok(old.to_owned());
    }
    crate::auth::hash_csharp_password(code)
}
fn circle_description_valid(value: &str) -> Result<bool, StoreError> {
    Ok(!value.chars().any(char::is_control)
        && codec()?
            .encode_text(value)
            .is_ok_and(|bytes| bytes.len() <= 50))
}
fn in_circle(circle: &Value, actor: u16) -> bool {
    circle["Members"]
        .as_array()
        .is_some_and(|rows| rows.iter().any(|id| id.as_u64() == Some(u64::from(actor))))
}
pub(crate) struct CircleRequest<'a> {
    pub command: CircleCommand,
    pub receipt: &'a str,
    pub fingerprint: &'a str,
    pub now: i64,
}
pub(crate) fn circle_change(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    request: CircleRequest<'_>,
    mut permit_private: impl FnMut() -> Result<bool, StoreError>,
) -> Result<Result<GradeOutcome, String>, StoreError> {
    let CircleRequest {
        command,
        receipt,
        fingerprint,
        now,
    } = request;
    let reject = |message: &str| Ok(Err(message.to_owned()));
    if !current(snapshot, row) {
        return reject("公会或角色资料已变化。");
    }
    let Some(mut book) = book(snapshot)? else {
        return reject("公会或角色资料已变化。");
    };
    let Some(view) = view(&book, row, roster, &snapshot.globals, now)? else {
        return reject("公会或角色资料已变化。");
    };
    let guild_id = n(&view.group, "Id")?;
    let Some(mut group) = book["Groups"].get(guild_id.to_string()).cloned() else {
        return reject("公会或角色资料已变化。");
    };
    if receipt.is_empty()
        || receipt.len() > 160
        || !fingerprint.starts_with("circle-v1$")
        || fingerprint.len() > 128
    {
        return reject("请求编号无效。");
    }
    let previous_circles = group["Extension"]["Circles"].clone();
    if let Some(replay) = group["Extension"]["Receipts"].get(receipt) {
        return if s(replay, "Input")? == fingerprint {
            Ok(Ok(GradeOutcome {
                saved: None,
                guild: guild_id,
                previous_circles,
            }))
        } else {
            reject("请求编号已用于其他操作。")
        };
    }
    super::advance(&mut group, now)?;
    let mut circles = map(&group["Extension"]["Circles"])?.clone();
    let guild_owner = n(&group, "Leader")? == i64::from(row.id);
    let is_member = |actor: u16| {
        roster.iter().any(|member| member.id == actor)
            && book["People"]
                .get(actor.to_string())
                .is_some_and(|m| n(m, "Guild") == Ok(guild_id))
    };
    let CircleCommand {
        mut id,
        action,
        name,
        description,
        code,
        target,
        secret,
    } = command;
    if action == 1 {
        if authorized_group(&book, row, 1 << 14)?.is_none()
            || circles.values().any(|circle| in_circle(circle, row.id))
            || circles.len() >= 10
            || !valid_line(&name, 29)?
            || circles
                .values()
                .any(|circle| s(circle, "Name") == Ok(name.as_str()))
            || !circle_description_valid(&description)?
            || secret && !circle_code_valid(&code)
        {
            return reject("小组名称、人数或权限不符合要求。");
        }
        let stored = if secret {
            if !permit_private()? {
                return reject("小组名称、人数或权限不符合要求。");
            }
            circle_new_code(&code, None)?
        } else {
            String::new()
        };
        id = u32::try_from(n(&group["Extension"], "NextCircle")?).map_err(|_| invalid())?;
        if id == 0 || circles.contains_key(&id.to_string()) {
            return reject("本次操作未保存，请刷新后重试。");
        }
        let Some(next) = id.checked_add(1) else {
            return reject("本次操作未保存，请刷新后重试。");
        };
        group["Extension"]["NextCircle"] = json!(next);
        circles.insert(id.to_string(), json!({"Id":id,"Name":name,"Description":description,"Password":stored,"Leader":row.id,"Members":[row.id]}));
    } else {
        let Some(mut circle) = circles.get(&id.to_string()).cloned() else {
            return reject("小组已不存在。");
        };
        let leader = n(&circle, "Leader")?;
        let authorized = guild_owner || leader == i64::from(row.id);
        match action {
            7 | 9 => {
                let actor = if action == 7 { row.id } else { target };
                if !is_member(actor)
                    || circles.values().any(|c| in_circle(c, actor))
                    || super::list(&circle["Members"])?.len() >= 300
                    || action == 9 && !authorized
                {
                    return reject("成员、小组口令或邀请权限不符合要求。");
                }
                if action == 7 {
                    let stored = s(&circle, "Password")?;
                    if (!stored.is_empty() && !permit_private()?)
                        || !circle_code_matches(&code, stored)?
                    {
                        return reject("成员、小组口令或邀请权限不符合要求。");
                    }
                }
                circle["Members"]
                    .as_array_mut()
                    .ok_or_else(invalid)?
                    .push(json!(actor));
                circles.insert(id.to_string(), circle);
            }
            8 | 10 => {
                let actor = if action == 8 { row.id } else { target };
                if !is_member(actor)
                    || !in_circle(&circle, actor)
                    || action == 10 && (!authorized || i64::from(actor) == leader)
                    || action == 8
                        && i64::from(actor) == leader
                        && super::list(&circle["Members"])?.len() > 1
                {
                    return reject("请先委任组长，或确认成员移除权限。");
                }
                let members = super::list(&circle["Members"])?
                    .iter()
                    .filter_map(|value| value.as_u64().and_then(|id| u16::try_from(id).ok()))
                    .filter(|member| *member != actor && is_member(*member))
                    .collect::<Vec<_>>();
                if members.is_empty() {
                    circles.remove(&id.to_string());
                } else {
                    if i64::from(actor) == leader {
                        circle["Leader"] = json!(members[0]);
                    }
                    circle["Members"] = json!(members);
                    circles.insert(id.to_string(), circle);
                }
            }
            _ => {
                if !authorized {
                    return reject("仅小组组长或会长可操作。");
                }
                match action {
                    2 => {
                        circles.remove(&id.to_string());
                    }
                    3 => {
                        if !in_circle(&circle, target) || !is_member(target) {
                            return reject("新组长不在小组中。");
                        }
                        circle["Leader"] = json!(target);
                        circles.insert(id.to_string(), circle);
                    }
                    4 => {
                        if !valid_line(&name, 29)?
                            || circles.values().any(|c| {
                                n(c, "Id") != Ok(i64::from(id)) && s(c, "Name") == Ok(name.as_str())
                            })
                        {
                            return reject("小组名称无效或重复。");
                        }
                        circle["Name"] = json!(name);
                        circles.insert(id.to_string(), circle);
                    }
                    5 => {
                        if !circle_description_valid(&description)? {
                            return reject("小组说明过长。");
                        }
                        circle["Description"] = json!(description);
                        circles.insert(id.to_string(), circle);
                    }
                    6 => {
                        if secret && !circle_code_valid(&code) {
                            return reject("小组口令无效。");
                        }
                        let stored = if secret {
                            if !permit_private()? {
                                return reject("小组口令无效。");
                            }
                            circle_new_code(&code, Some(s(&circle, "Password")?))?
                        } else {
                            String::new()
                        };
                        circle["Password"] = json!(stored);
                        circles.insert(id.to_string(), circle);
                    }
                    _ => return reject("小组操作无效。"),
                }
            }
        }
    }
    let Some(revision) = n(&group["Extension"], "Revision")?.checked_add(1) else {
        return reject("本次操作未保存，请刷新后重试。");
    };
    let Ok(value) = i32::try_from(id) else {
        return reject("本次操作未保存，请刷新后重试。");
    };
    group["Extension"]["Circles"] = Value::Object(circles);
    group["Extension"]["Revision"] = json!(revision);
    group["Extension"]["Receipts"][receipt] =
        json!({"Input":fingerprint,"Message":"小组状态已保存。","Value":value});
    book["Groups"][guild_id.to_string()] = group;
    let Some(saved) = save(store, snapshot, row, roster, book, now)? else {
        return reject("本次操作未保存，请刷新后重试。");
    };
    Ok(Ok(GradeOutcome {
        saved: Some(saved),
        guild: guild_id,
        previous_circles,
    }))
}

#[cfg(test)]
mod readonly_chat_tests {
    use super::*;

    fn request(mode: u8, text: &str) -> Vec<u8> {
        let data = codec().unwrap().encode_text(text).unwrap();
        let mut body = vec![mode, 0, 0, 0, 0, 0, 0];
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(data);
        body
    }

    #[test]
    fn guild_readonly_chat_source_shape_and_reserved_fallback() {
        assert!(matches!(
            readonly_chat(&request(2, "公会成员")).unwrap(),
            Some(ReadOnlyChat::Members)
        ));
        assert!(matches!(
            readonly_chat(&request(3, "公会信息  不使用参数")).unwrap(),
            Some(ReadOnlyChat::Status)
        ));
        assert!(readonly_chat(&request(0, "公会成员")).unwrap().is_none());
        assert!(readonly_chat(&request(6, "公会信息")).unwrap().is_none());
        assert!(readonly_chat(&request(2, "公会领奖")).unwrap().is_none());
        let mut padded = request(2, "公会成员");
        padded.push(0);
        assert!(readonly_chat(&padded).unwrap().is_none());
        assert!(
            crate::private_chat::public_request(&padded)
                .unwrap()
                .unwrap()
                .reserved_command
        );
    }
}

#[cfg(test)]
mod account_join_chat_tests {
    use super::*;

    fn request(mode: u8, text: &str) -> Vec<u8> {
        let data = codec().unwrap().encode_text(text).unwrap();
        let mut body = vec![mode, 0, 0, 0, 0, 0, 0];
        body.extend((data.len() as u32).to_le_bytes());
        body.extend(data);
        body
    }

    #[test]
    fn guild_account_join_chat_source_shape() {
        assert_eq!(
            account_join_chat(&request(2, "公会加入 青云Guild1")).unwrap(),
            Some("青云Guild1".to_owned())
        );
        assert_eq!(
            account_join_chat(&request(3, "公会加入")).unwrap(),
            Some(String::new())
        );
        assert!(
            account_join_chat(&request(0, "公会加入 青云Guild1"))
                .unwrap()
                .is_none()
        );
        let mut padded = request(2, "公会加入 青云Guild1");
        padded.push(0);
        assert!(account_join_chat(&padded).unwrap().is_none());
        assert!(
            account_join_chat(&request(2, "公会成员"))
                .unwrap()
                .is_none()
        );
    }
}

#[cfg(test)]
mod hall_readonly_tests {
    use super::*;

    #[test]
    fn guild_hall_readonly_due_boundary() {
        assert!(hall_no_due_work(&json!([]), 9, 100).unwrap());
        assert!(
            hall_no_due_work(&json!([{"Craft":true,"Character":8,"Ends":99}]), 9, 100).unwrap()
        );
        assert!(
            hall_no_due_work(&json!([{"Craft":true,"Character":9,"Ends":101}]), 9, 100).unwrap()
        );
        assert!(
            !hall_no_due_work(&json!([{"Craft":true,"Character":9,"Ends":100}]), 9, 100).unwrap()
        );
        assert!(
            !hall_no_due_work(&json!([{"Craft":true,"Character":0,"Ends":99}]), 9, 100).unwrap()
        );
        assert!(
            hall_no_due_work(&json!([{"Craft":false,"Character":0,"Ends":99}]), 9, 100).unwrap()
        );
        assert!(hall_no_due_work(&json!([{"Character":0,"Ends":99}]), 9, 100).is_err());
    }
}
