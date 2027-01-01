//! Legitimate, role-owned guild creation intent and one source SaveFile boundary.
use super::{
    GuildRuntime, book_defaults, group_defaults, invalid, map, member_defaults, n, normalize_book,
    normalize_extensions, period, roll_member, view,
};
use crate::{
    online_delivery::OwnerBinding,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use icu_properties::{CodePointMapData, props::GeneralCategory};
use serde_json::{Value, json};

const COST: i64 = 300_000;
const INVALID_NAME: &str = "名称请用 2 至 8 个汉字或 2 至 16 个字母、数字。";
pub(crate) const BAD_FORM: &str = "请重新填写会名。";
pub(crate) const SAVE_FAILED: &str = "存档写入失败，未扣费或发放奖励，请稍后重试。";

fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).map_err(|_| invalid())
}
fn text(body: &[u8], at: usize, max: usize) -> Result<Option<String>, StoreError> {
    let Some(raw_len) = body.get(at..at + 4) else {
        return Ok(None);
    };
    let len = u32::from_le_bytes(raw_len.try_into().map_err(|_| invalid())?) as usize;
    if len > max || body.len() != at + 4 + len {
        return Ok(None);
    }
    Ok(codec()?.decode_optional_text(&body[at + 4..], max).ok())
}
pub(crate) fn native_name(opcode: u16, body: &[u8]) -> Result<Option<String>, StoreError> {
    text(body, usize::from(opcode == 733), 30)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ChatCommand {
    Check(String),
    Confirm(String),
    Cancel,
}
pub(crate) fn chat(body: &[u8]) -> Result<Option<ChatCommand>, StoreError> {
    if body.len() < 11 || !matches!(body[0], 2 | 3) {
        return Ok(None);
    }
    let Some(line) = text(body, 7, 154)? else {
        return Ok(None);
    };
    let mut parts = line.trim().splitn(2, ' ');
    let command = parts.next().unwrap_or_default().trim();
    let arg = parts.next().unwrap_or_default().trim().to_owned();
    Ok(match command {
        "创建公会" => Some(ChatCommand::Check(arg)),
        "确认建会" => Some(ChatCommand::Confirm(arg)),
        "取消建会" => Some(ChatCommand::Cancel),
        _ => None,
    })
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Action {
    Native,
    Chat,
    LeaveChat,
    DisbandChat,
}
#[derive(Default)]
pub(crate) struct Intent(Option<PreparedIntent>);
struct PreparedIntent {
    binding: OwnerBinding,
    name: String,
    action: Action,
    deadline: i64,
}
impl Intent {
    pub(crate) fn clear(&mut self) {
        self.0 = None;
    }
    pub(crate) fn prepare(
        &mut self,
        binding: OwnerBinding,
        name: String,
        action: Action,
        tick: i64,
    ) {
        self.0 = Some(PreparedIntent {
            binding,
            name,
            action,
            deadline: tick.saturating_add(60_000),
        });
    }
    pub(crate) fn matches(
        &self,
        binding: &OwnerBinding,
        action: Action,
        tick: i64,
        name: &str,
    ) -> bool {
        self.0.as_ref().is_some_and(|i| {
            &i.binding == binding && i.action == action && i.deadline >= tick && i.name == name
        })
    }
    pub(crate) fn take(
        &mut self,
        binding: &OwnerBinding,
        action: Action,
        tick: i64,
    ) -> Option<String> {
        self.0
            .take()
            .filter(|i| &i.binding == binding && i.action == action && i.deadline >= tick)
            .map(|i| i.name)
    }
}
pub(super) fn valid_name(name: &str) -> Result<bool, StoreError> {
    let map = CodePointMapData::<GeneralCategory>::new();
    Ok((2..=16).contains(&name.encode_utf16().count())
        && name.chars().all(|ch| {
            ch.len_utf16() == 1
                && matches!(
                    map.get(ch),
                    GeneralCategory::UppercaseLetter
                        | GeneralCategory::LowercaseLetter
                        | GeneralCategory::TitlecaseLetter
                        | GeneralCategory::ModifierLetter
                        | GeneralCategory::OtherLetter
                        | GeneralCategory::DecimalNumber
                )
        })
        && codec()?.encode_text(name).is_ok_and(|raw| raw.len() <= 16))
}
fn upper(ch: char) -> char {
    let mut upper = ch.to_uppercase();
    let first = upper.next().unwrap_or(ch);
    if upper.next().is_none() { first } else { ch }
}
pub(super) fn same_name(a: &str, b: &str) -> bool {
    a.chars().map(upper).eq(b.chars().map(upper))
}
fn gold(row: &CharacterRecord) -> Result<i64, StoreError> {
    Ok(row
        .state()?
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0) as i64)
}
struct Validation {
    book: Value,
    member: Value,
}
fn validate(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    name: &str,
    now: i64,
) -> Result<Result<Validation, &'static str>, StoreError> {
    if snapshot.account.id != row.account_id || !snapshot.characters.iter().any(|r| r == row) {
        return Ok(Err("角色资料已更新，请重新操作。"));
    }
    let current = snapshot.globals.get("Guilds").filter(|v| !v.is_null());
    let mut book = match current {
        Some(v) => normalize_book(v)?,
        None => book_defaults(),
    };
    if current.is_some() && book["Applications"].is_null() {
        book["Applications"] = json!({});
    }
    let member = roll_member(
        book["People"]
            .get(row.id.to_string())
            .cloned()
            .unwrap_or_else(member_defaults),
        now,
    )?;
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
    if !valid_name(name)? {
        return Ok(Err(INVALID_NAME));
    }
    if row.level < 10 {
        return Ok(Err("角色满 10 级后才能建会。"));
    }
    if map(&book["Groups"])?
        .values()
        .any(|g| g["Name"].as_str().is_some_and(|old| same_name(old, name)))
    {
        return Ok(Err("公会名称已使用。"));
    }
    if gold(row)? < COST {
        return Ok(Err("建会需要 30 万金币，余额不足。"));
    }
    Ok(Ok(Validation { book, member }))
}
pub(crate) fn check(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    name: &str,
    now: i64,
) -> Result<Result<(), &'static str>, StoreError> {
    Ok(validate(snapshot, row, name, now)?.map(|_| ()))
}
pub(crate) struct Created {
    pub saved: PreparedSessionCommand,
    pub packets: Vec<EntryPacket>,
    pub guild_id: u32,
    pub circles: Value,
}
pub(crate) fn create(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    name: &str,
    now: i64,
    runtime: &GuildRuntime,
) -> Result<Result<Created, &'static str>, StoreError> {
    let mut valid = match validate(snapshot, row, name, now)? {
        Ok(v) => v,
        Err(message) => return Ok(Err(message)),
    };
    let id = i32::try_from(n(&valid.book, "Serial")?)
        .map_err(|_| invalid())?
        .checked_add(1)
        .ok_or_else(invalid)?;
    if id <= 0 || valid.book["Groups"].get(id.to_string()).is_some() {
        return Err(invalid());
    }
    valid.book["Serial"] = json!(id);
    let mut group = group_defaults();
    group["Id"] = json!(id);
    group["Name"] = json!(name);
    group["Leader"] = json!(row.id);
    group["Created"] = json!(i32::try_from(now).map_err(|_| invalid())?);
    valid.book["Groups"][id.to_string()] = group;
    valid.member["Guild"] = json!(id);
    valid.member["Memo"] = json!("");
    valid.member["SoloGoal"] = json!(false);
    valid.book["People"][row.id.to_string()] = valid.member;
    let mut next = row.clone();
    let mut state = row.state()?;
    state["gold"] = json!(gold(row)? - COST);
    next.state_json = state.to_string();
    normalize_extensions(&mut valid.book, roster, &snapshot.globals, now)?;
    let mut globals = snapshot.globals.clone();
    globals["Guilds"] = valid.book;
    let prepared_view =
        view(&globals["Guilds"], &next, roster, &globals, now)?.ok_or_else(invalid)?;
    let mut packets = crate::guild_packets::created(&next, &prepared_view, now, runtime)?;
    let message = format!("已创建 {name}，扣除 30 万金币。输入“公会帮助”查看操作。");
    packets.extend(feedback(&message, true)?);
    let saved = match store.save_native_world_stage(snapshot, &next, &globals, true) {
        Ok(v) => v,
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => return Ok(Err(SAVE_FAILED)),
        Err(error) => return Err(error),
    };
    Ok(Ok(Created {
        saved,
        packets,
        guild_id: id as u32,
        circles: prepared_view.group["Extension"]["Circles"].clone(),
    }))
}
pub(crate) fn feedback(message: &str, short: bool) -> Result<Vec<EntryPacket>, StoreError> {
    let data = codec()?.encode_text(message).map_err(|_| invalid())?;
    if data.len() > 1000 {
        return Err(invalid());
    }
    let mut body = vec![2];
    body.extend((data.len() as u32).to_le_bytes());
    body.extend(data);
    let mut out = vec![EntryPacket {
        class: 0,
        opcode: 488,
        body: body.clone(),
        compressed: false,
    }];
    if short {
        body[0] = 3;
        out.push(EntryPacket {
            class: 0,
            opcode: 488,
            body,
            compressed: false,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod read_only_name_boundary_tests {
    use super::valid_name;

    #[test]
    fn fixed_source_guild_name_text_length_and_byte_limits() {
        // GuildCN.ValidName: 2..=16 UTF-16 code units, every code unit
        // a letter or decimal digit, and at most 16 GB18030 bytes.
        // Detached display strings only, never create or query a guild.
        for (text, expected) in [
            ("A", false),
            ("A1", true),
            ("abcdefghijklmnop", true),
            ("abcdefghijklmnopq", false),
            ("汉", false),
            ("汉字", true),
            ("甲乙丙丁戊己庚辛", true),
            ("甲乙丙丁戊己庚辛壬", false),
            ("abcdefghijklmn汉", true),
            ("abcdefghijklmno汉", false),
            ("Ａ１", true),
            ("甲1", true),
            ("A B", false),
            ("AB-", false),
            ("AB\0", false),
            ("A\tB", false),
            ("AⅣ", false),
            ("𠀀甲", false),
        ] {
            assert_eq!(valid_name(text).unwrap(), expected);
        }
    }
}
