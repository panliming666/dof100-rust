//! Read-only native social-account views and the original blacklist packet.
use crate::store::StoreError;
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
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
    #[serde(default, rename = "Account")]
    _account: Option<String>,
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
