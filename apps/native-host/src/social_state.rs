//! Account-scoped social privacy state and authorized block-list edits.
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SocialAccount {
    #[serde(default)]
    blocks: Option<Vec<Option<BlockedAccount>>>,
    #[serde(default)]
    standing: Option<BTreeMap<i32, i32>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BlockedAccount {
    #[serde(default)]
    account: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    group: Option<String>,
    #[serde(default)]
    note: Option<String>,
    #[serde(default)]
    job: u8,
    #[serde(default)]
    growth: u8,
    #[serde(default)]
    region: u8,
    #[serde(default)]
    added: AddedDate,
}
struct AddedDate {
    year: i32,
    month: u8,
    day: u8,
}
impl Default for AddedDate {
    fn default() -> Self {
        Self {
            year: 1,
            month: 1,
            day: 1,
        }
    }
}
impl<'de> Deserialize<'de> for AddedDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = text.as_bytes();
        let fail = || <D::Error as serde::de::Error>::custom("invalid native DateOnly");
        if bytes.len() != 10
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || bytes
                .iter()
                .enumerate()
                .any(|(i, b)| i != 4 && i != 7 && !b.is_ascii_digit())
        {
            return Err(fail());
        }
        let year = text[..4].parse::<i32>().map_err(|_| fail())?;
        let month = text[5..7].parse::<u8>().map_err(|_| fail())?;
        let day = text[8..].parse::<u8>().map_err(|_| fail())?;
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let maximum = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        if !(1..=9999).contains(&year) || day == 0 || day > maximum {
            return Err(fail());
        }
        Ok(Self { year, month, day })
    }
}
fn account(globals: &Value, owner: &str) -> Result<SocialAccount, StoreError> {
    let Some(accounts) = globals.get("SocialAccounts") else {
        return Ok(SocialAccount::default());
    };
    let accounts = accounts.as_object().ok_or_else(invalid)?;
    accounts.get(owner).filter(|v| !v.is_null()).map_or_else(
        || Ok(SocialAccount::default()),
        |v| serde_json::from_value(v.clone()).map_err(|_| invalid()),
    )
}
pub fn standing(globals: &Value, owner: &str, char_id: i32) -> Result<i32, StoreError> {
    Ok(account(globals, owner)?
        .standing
        .and_then(|v| v.get(&char_id).copied())
        .unwrap_or(0))
}
fn text(out: &mut Vec<u8>, value: Option<&str>, max: usize) -> Result<bool, StoreError> {
    let value = value.ok_or_else(invalid)?;
    if value.chars().any(char::is_control) {
        return Ok(false);
    }
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?;
    let Ok(bytes) = codec.encode_text(value) else {
        return Ok(false);
    };
    if bytes.len() > max {
        return Ok(false);
    }
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    Ok(true)
}
fn entry(row: &BlockedAccount, date: bool) -> Result<Option<Vec<u8>>, StoreError> {
    let mut out = Vec::new();
    if !text(&mut out, row.name.as_deref(), 30)? {
        return Ok(None);
    }
    if date {
        out.extend([
            (row.added.year - 1900) as u8,
            row.added.month - 1,
            row.added.day,
        ]);
    }
    out.extend([row.job, row.growth, row.region]);
    if !text(&mut out, row.group.as_deref(), 16)? || !text(&mut out, row.note.as_deref(), 40)? {
        return Ok(None);
    }
    Ok(Some(out))
}
/// None is the original Entry rejection; malformed persisted types remain errors.
pub fn block_entry_body(record: &Value, date: bool) -> Result<Option<Vec<u8>>, StoreError> {
    let row = serde_json::from_value(record.clone()).map_err(|_| invalid())?;
    entry(&row, date)
}
pub fn block_list_body(globals: &Value, owner: &str) -> Result<Vec<u8>, StoreError> {
    let records = account(globals, owner)?.blocks.unwrap_or_default();
    if records.len() > usize::from(u16::MAX) {
        return Ok(vec![0, 20, 0]);
    }
    let mut out = vec![1];
    out.extend((records.len() as u16).to_le_bytes());
    for record in records {
        let record = record.ok_or_else(invalid)?;
        let Some(bytes) = entry(&record, true)? else {
            return Ok(vec![0, 20, 0]);
        };
        out.extend(bytes);
    }
    Ok(out)
}

/// A viewer's own block list determines whether another character on the
/// same account is blocked. A speaker cannot clear a recipient's selection.
pub fn blocks_speaker(globals: &Value, viewer: &str, speaker: &str) -> Result<bool, StoreError> {
    if viewer.is_empty() || speaker.is_empty() {
        return Err(invalid());
    }
    let records = account(globals, viewer)?.blocks.unwrap_or_default();
    for record in records {
        let record = record.ok_or_else(invalid)?;
        let blocked = record
            .account
            .as_deref()
            .filter(|id| !id.is_empty())
            .ok_or_else(invalid)?;
        if blocked == speaker {
            return Ok(true);
        }
    }
    Ok(false)
}

/// This gate requires both accounts to come from server-owned current
/// sessions. No requester-supplied account identifier grants authority.
pub fn private_message_allowed(
    globals: &Value,
    current_sender: &str,
    current_recipient: &str,
) -> Result<bool, StoreError> {
    Ok(!blocks_speaker(globals, current_recipient, current_sender)?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockEdit {
    Add {
        name: String,
        group: String,
        region: u8,
    },
    Remove {
        name: String,
        group: String,
        region: u8,
    },
    Note {
        group: String,
        note: String,
    },
}

const BAD_REQUEST: &str = "名单请求不完整，请重新打开";
const BAD_NOTE: &str = "请检查备注长度，不要使用百分号或换行";
const REFRESH: &str = "请重新打开黑名单";
const NOT_FOUND: &str = "未找到对应的角色或冒险团";
const SELF_BLOCK: &str = "不能将自己账号的角色加入黑名单";
const NO_GROUP: &str = "对方尚未登记冒险团名称";
const DUPLICATE: &str = "该冒险团已在黑名单中";
const FULL: &str = "黑名单已满，请先移除不需要的记录";
const ADD_SAVE: &str = "名单信息无法保存，原名单已保留";
const BLOCK_NOT_FOUND: &str = "未找到对应的黑名单记录";
const EDIT_SAVE: &str = "黑名单更新未保存";

fn profile() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).map_err(|_| invalid())
}

fn read_text(
    codec: VerifiedNativeNameProfile,
    body: &[u8],
    offset: &mut usize,
    maximum: usize,
) -> Option<String> {
    let len = u32::from_le_bytes(body.get(*offset..offset.checked_add(4)?)?.try_into().ok()?);
    *offset = offset.checked_add(4)?;
    let len = usize::try_from(len).ok()?;
    if len > maximum {
        return None;
    }
    let end = offset.checked_add(len)?;
    let decoded = codec
        .decode_optional_text(body.get(*offset..end)?, maximum)
        .ok()?;
    *offset = end;
    Some(decoded)
}

impl BlockEdit {
    pub fn decode(opcode: u16, body: &[u8]) -> Result<Result<Self, &'static str>, StoreError> {
        let codec = profile()?;
        let mut offset = 0;
        if opcode == 1530 {
            let Some(group) = read_text(codec, body, &mut offset, 16) else {
                return Ok(Err(BAD_NOTE));
            };
            let Some(note) = read_text(codec, body, &mut offset, 40) else {
                return Ok(Err(BAD_NOTE));
            };
            if offset != body.len() || note.contains('%') {
                return Ok(Err(BAD_NOTE));
            }
            return Ok(Ok(Self::Note { group, note }));
        }
        let Some(name) = read_text(codec, body, &mut offset, 30) else {
            return Ok(Err(BAD_REQUEST));
        };
        let Some(&region) = body.get(offset) else {
            return Ok(Err(BAD_REQUEST));
        };
        offset += 1;
        let Some(group) = read_text(codec, body, &mut offset, 16) else {
            return Ok(Err(BAD_REQUEST));
        };
        if offset != body.len() {
            return Ok(Err(BAD_REQUEST));
        }
        Ok(match opcode {
            118 => Ok(Self::Add {
                name,
                group,
                region,
            }),
            119 => Ok(Self::Remove {
                name,
                group,
                region,
            }),
            _ => Err(BAD_REQUEST),
        })
    }

    fn fields(&self) -> (&str, &str, u8) {
        match self {
            Self::Add {
                name,
                group,
                region,
            }
            | Self::Remove {
                name,
                group,
                region,
            } => (name, group, *region),
            Self::Note { group, .. } => ("", group, 0),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlannedBlockEdit {
    /// The source operation returns the original block record for remove/memo,
    /// and the newly created record for add.
    pub response_record: Value,
    /// None means a same-remark no-op, which must not advance any revision.
    pub next_globals: Option<Value>,
}

fn string<'a>(row: &'a Value, field: &str) -> Result<&'a str, StoreError> {
    row.get(field).and_then(Value::as_str).ok_or_else(invalid)
}
fn group_of<'a>(globals: &'a Value, owner: &str) -> Result<&'a str, StoreError> {
    match globals.get("AdventureGroups") {
        Some(value) => {
            let groups = value.as_object().ok_or_else(invalid)?;
            match groups.get(owner) {
                Some(value) if !value.is_null() => value.as_str().ok_or_else(invalid),
                _ => Ok(""),
            }
        }
        None => Ok(""),
    }
}

fn raw_blocks(globals: &Value, owner: &str) -> Result<Vec<Value>, StoreError> {
    let Some(accounts) = globals.get("SocialAccounts") else {
        return Ok(Vec::new());
    };
    let accounts = accounts.as_object().ok_or_else(invalid)?;
    let Some(data) = accounts.get(owner).filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let data = data.as_object().ok_or_else(invalid)?;
    let Some(blocks) = data.get("Blocks").filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let rows = blocks.as_array().ok_or_else(invalid)?.clone();
    for row in &rows {
        let block: BlockedAccount = serde_json::from_value(row.clone()).map_err(|_| invalid())?;
        if block.account.as_deref().is_none_or(str::is_empty) {
            return Err(invalid());
        }
        string(row, "Group")?;
        string(row, "Name")?;
        string(row, "Note")?;
    }
    Ok(rows)
}

fn replace_blocks(globals: &Value, owner: &str, rows: Vec<Value>) -> Result<Value, StoreError> {
    let mut next = globals.clone();
    let accounts = next
        .as_object_mut()
        .ok_or_else(invalid)?
        .entry("SocialAccounts")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or_else(invalid)?;
    let data = accounts.entry(owner).or_insert(Value::Null);
    if data.is_null() {
        *data = json!({"Standing": null});
    }
    let data = data.as_object_mut().ok_or_else(invalid)?;
    data.insert("Blocks".to_owned(), Value::Array(rows));
    Ok(next)
}

fn same(codec: VerifiedNativeNameProfile, a: &str, b: &str) -> Result<bool, StoreError> {
    codec.ordinal_ignore_case_equal(a, b).map_err(|_| invalid())
}

fn date(now: i64) -> Result<String, StoreError> {
    let day = now
        .checked_add(8 * 3600)
        .ok_or_else(invalid)?
        .div_euclid(86400);
    let civil = crate::store::fatigue_day(day);
    if civil.len() != 8 || !civil.bytes().all(|b| b.is_ascii_digit()) || civil.starts_with("0000") {
        return Err(invalid());
    }
    Ok(format!("{}-{}-{}", &civil[..4], &civil[4..6], &civil[6..]))
}
fn growth(row: &CharacterRecord) -> Result<u8, StoreError> {
    let state = row.state()?;
    let value = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .ok_or_else(invalid)?;
    let value = u8::try_from(value).map_err(|_| invalid())?;
    Ok(if matches!(row.job, 9 | 10) && value & 15 == 1 {
        value & 0xf0
    } else {
        value
    })
}

/// Plan the account-scoped transition against one consistent roster and world
/// view. The gateway must provide the current owned character, never a
/// requester-supplied account or a cached foreign roster.
pub fn plan_block_edit(
    snapshot: &NativeAccountSnapshot,
    owner: &CharacterRecord,
    all: &[CharacterRecord],
    edit: &BlockEdit,
    now: i64,
) -> Result<Result<PlannedBlockEdit, &'static str>, StoreError> {
    if snapshot.account.id != owner.account_id
        || !snapshot.characters.iter().any(|r| r == owner)
        || !all.iter().any(|r| r == owner)
    {
        return Ok(Err(REFRESH));
    }
    let codec = profile()?;
    let (name, group, region) = edit.fields();
    for (value, maximum) in [(name, 30), (group, 16)] {
        if value.chars().any(char::is_control)
            || codec.encode_text(value).map_err(|_| invalid())?.len() > maximum
        {
            return Ok(Err(BAD_REQUEST));
        }
    }
    let by_name = !name.trim().is_empty();
    let by_group = !group.trim().is_empty();
    if !by_name && !by_group {
        return Ok(Err(REFRESH));
    }
    let mut current = raw_blocks(&snapshot.globals, &owner.account_id)?;
    let checked = match edit {
        BlockEdit::Add { .. } => {
            let mut candidates = Vec::new();
            for r in all {
                if (!by_name || same(codec, &r.name, name)?)
                    && (!by_group
                        || same(codec, group_of(&snapshot.globals, &r.account_id)?, group)?)
                {
                    candidates.push(r);
                }
            }
            candidates.sort_by_key(|r| r.id);
            let Some(&target) = candidates.first() else {
                return Ok(Err(NOT_FOUND));
            };
            if candidates.iter().any(|r| r.account_id != target.account_id) {
                return Ok(Err(NOT_FOUND));
            }
            if target.account_id == owner.account_id {
                return Ok(Err(SELF_BLOCK));
            }
            let target_group = group_of(&snapshot.globals, &target.account_id)?;
            if target_group.trim().is_empty() {
                return Ok(Err(NO_GROUP));
            }
            for row in &current {
                if string(row, "Account")? == target.account_id
                    || same(codec, string(row, "Group")?, target_group)?
                {
                    return Ok(Err(DUPLICATE));
                }
            }
            if current.len() >= 300 {
                return Ok(Err(FULL));
            }
            let row = json!({
                "Account":target.account_id, "Name":target.name, "Group":target_group,
                "Note":"", "Job":target.job, "Growth":growth(target)?, "Region":region, "Added":date(now)?
            });
            if block_entry_body(&row, false)?.is_none() {
                return Ok(Err(ADD_SAVE));
            }
            current.push(row.clone());
            row
        }
        BlockEdit::Remove { .. } | BlockEdit::Note { .. } => {
            let mut matching = Vec::new();
            for (index, row) in current.iter().enumerate() {
                if by_group && !same(codec, string(row, "Group")?, group)? {
                    continue;
                }
                if by_name {
                    let row_region = row.get("Region").and_then(Value::as_u64).unwrap_or(0);
                    if row_region != u64::from(region) && region != 0 && row_region != 0 {
                        continue;
                    }
                    let mut found = same(codec, string(row, "Name")?, name)?;
                    let blocked = string(row, "Account")?;
                    for r in all.iter().filter(|r| r.account_id == blocked) {
                        found |= same(codec, &r.name, name)?;
                    }
                    if !found {
                        continue;
                    }
                }
                matching.push(index);
            }
            if matching.len() != 1 {
                return Ok(Err(BLOCK_NOT_FOUND));
            }
            let index = matching[0];
            let old = current[index].clone();
            if string(&old, "Group")?.trim().is_empty() {
                return Ok(Err(BLOCK_NOT_FOUND));
            }
            let blocked = string(&old, "Account")?;
            match edit {
                BlockEdit::Note { note, .. } => {
                    if note.contains('%')
                        || note.chars().any(char::is_control)
                        || codec.encode_text(note).map_err(|_| invalid())?.len() > 40
                    {
                        return Ok(Err(BAD_NOTE));
                    }
                    if note == string(&old, "Note")? {
                        return Ok(Ok(PlannedBlockEdit {
                            response_record: old,
                            next_globals: None,
                        }));
                    }
                    for row in &mut current {
                        if string(row, "Account")? == blocked {
                            row["Note"] = json!(note);
                        }
                    }
                }
                BlockEdit::Remove { .. } => {
                    current
                        .retain(|row| row.get("Account").and_then(Value::as_str) != Some(blocked));
                }
                BlockEdit::Add { .. } => unreachable!(),
            }
            old
        }
    };
    Ok(Ok(PlannedBlockEdit {
        response_record: checked,
        next_globals: Some(replace_blocks(
            &snapshot.globals,
            &owner.account_id,
            current,
        )?),
    }))
}

pub struct BlockEditOutcome {
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<crate::town_entry::EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> crate::town_entry::EntryPacket {
    crate::town_entry::EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn ack(opcode: u16, row: &Value) -> Result<Vec<u8>, StoreError> {
    if opcode == 118 {
        let Some(entry) = block_entry_body(row, false)? else {
            return Ok(vec![0, 20, 0]);
        };
        let mut out = vec![1];
        out.extend(entry);
        Ok(out)
    } else {
        let mut out = vec![1];
        out.extend(1u32.to_le_bytes());
        if !text(&mut out, Some(string(row, "Group")?), 16)? {
            return Ok(vec![0, 20, 0]);
        }
        Ok(out)
    }
}
fn rejected(
    opcode: u16,
    snapshot: &NativeAccountSnapshot,
    reason: &str,
) -> Result<BlockEditOutcome, StoreError> {
    let mut packets = Vec::new();
    if opcode != 1530 {
        packets.push(packet(1, opcode, vec![0, 20, 0]));
    }
    packets.push(packet(
        1,
        120,
        block_list_body(&snapshot.globals, &snapshot.account.id)?,
    ));
    crate::mailbox_commands::activity(&mut packets, &format!("黑名单 · {reason}。"), true)?;
    Ok(BlockEditOutcome {
        saved: None,
        packets,
    })
}

/// The owning host already checked the active session. This function re-reads
/// the current owner and all local records from one SQL snapshot, then saves
/// only through the original revision-checked world stage.
pub fn execute_block_edit(
    store: &NativeMysqlStore,
    owner: &CharacterRecord,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> Result<BlockEditOutcome, StoreError> {
    let decoded = BlockEdit::decode(opcode, body)?;
    let (snapshot, all) = store.account_snapshot_with_all_characters(&owner.account_id)?;
    let Some(row) = snapshot.characters.iter().find(|r| r.id == owner.id) else {
        return Ok(BlockEditOutcome {
            saved: None,
            packets: Vec::new(),
        });
    };
    // Keep the owning account and character bound to the authenticated
    // caller, even if another legitimate operation updated the row.
    let edit = match &decoded {
        Ok(edit) => edit,
        Err(reason) => return rejected(opcode, &snapshot, reason),
    };
    let planned = match plan_block_edit(&snapshot, row, &all, edit, now)? {
        Ok(plan) => plan,
        Err(reason) => return rejected(opcode, &snapshot, reason),
    };
    let saved = if let Some(next) = planned.next_globals {
        match store.save_native_world_stage(&snapshot, row, &next, true) {
            Ok(saved) => Some(saved),
            Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                let fresh = store.account_snapshot(&owner.account_id)?;
                return rejected(
                    opcode,
                    &fresh,
                    if opcode == 118 { ADD_SAVE } else { EDIT_SAVE },
                );
            }
            Err(error) => return Err(error),
        }
    } else {
        None
    };
    let packets = if opcode == 1530 {
        Vec::new()
    } else {
        vec![packet(1, opcode, ack(opcode, &planned.response_record)?)]
    };
    Ok(BlockEditOutcome { saved, packets })
}
