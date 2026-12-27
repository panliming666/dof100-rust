//! Original C135 ordinary existing-qualification rename. This never grants
//! or purchases a rename ticket and does not change a character's identity.
use crate::store::{CharacterRecord, StoreError};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RenameRequest {
    pub index: u8,
    pub old: String,
    pub new: NativeEncodedRoleName,
    pub reason: u8,
}
impl RenameRequest {
    pub(crate) fn read(body: &[u8]) -> Option<Self> {
        if body.len() < 12 {
            return None;
        }
        let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).ok()?;
        let mut at = 1;
        let mut counted = |limit: usize| {
            let count = u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?) as usize;
            at += 4;
            if count == 0 || count > limit {
                return None;
            }
            let raw = body.get(at..at.checked_add(count)?)?;
            at += count;
            Some(raw)
        };
        // The original decoder accepts an old imported name up to 30 bytes.
        // Only the already supported canonical ordinary roster name (<=12)
        // is admitted here, not unverified long-name archives.
        let old = profile.decode_nonblank_text(counted(12)?, 12).ok()?;
        let new = NativeEncodedRoleName::new(profile, counted(12)?).ok()?;
        if !new.valid_rename_name().ok()? {
            return None;
        }
        let reason = *body.get(at)?;
        if !matches!(reason, 1 | 2)
            || body.len() - at - 1 > 15
            || body[at + 1..].iter().any(|&b| b != 0)
        {
            return None;
        }
        Some(Self {
            index: body[0],
            old,
            new,
            reason,
        })
    }
}
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Entitlement {
    source: u32,
    granted: i64,
    next_allowed: i64,
    reserved: BTreeMap<String, i64>,
}
fn state(value: &Value) -> Result<Entitlement, StoreError> {
    let record: Entitlement = match value.get("character_rename").filter(|v| !v.is_null()) {
        Some(v) => serde_json::from_value(v.clone()).map_err(|_| StoreError::InvalidRecord)?,
        None => Entitlement::default(),
    };
    if !matches!(record.source, 0 | 2660698 | 2682290)
        || record.next_allowed < 0
        || (record.source == 0 && record.granted != 0)
        || (record.source != 0 && record.granted <= 0)
    {
        return Err(StoreError::InvalidRecord);
    }
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)?;
    for (name, until) in &record.reserved {
        if *until <= 0 || NativeEncodedRoleName::from_decoded(profile, name).is_err() {
            return Err(StoreError::InvalidRecord);
        }
    }
    Ok(record)
}
/// The already implemented ordinary canonical rename archive is inert at C4.
/// It must not bypass admission of any unknown social or entitlement system.
pub(crate) fn validate_archive(row: &Value) -> Result<(), StoreError> {
    state(row).map(|_| ())
}
fn imported(name: &str) -> bool {
    name.split_once('_').is_some_and(|(prefix, rest)| {
        !prefix.is_empty() && !rest.is_empty() && prefix.bytes().all(|b| b.is_ascii_digit())
    })
}
pub(crate) fn plan(
    row: &CharacterRecord,
    request: &RenameRequest,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if row.name != request.old || now <= 0 {
        return Ok(None);
    }
    let mut raw = row.state()?;
    let old = state(&raw)?;
    let forced = old.source == 0 && imported(&row.name);
    if !forced
        && (!matches!(old.source, 2660698 | 2682290) || now < old.granted || now < old.next_allowed)
    {
        return Ok(None);
    }
    let mut reserved: BTreeMap<_, _> = old
        .reserved
        .into_iter()
        .filter(|(_, expiry)| *expiry > now)
        .collect();
    reserved.insert(
        row.name.clone(),
        now.checked_add(180 * 86400)
            .ok_or(StoreError::InvalidRecord)?,
    );
    let next = Entitlement {
        source: 0,
        granted: 0,
        next_allowed: now
            .checked_add(90 * 86400)
            .ok_or(StoreError::InvalidRecord)?,
        reserved,
    };
    raw["character_rename"] = serde_json::to_value(next).map_err(|_| StoreError::InvalidRecord)?;
    let mut renamed = row.clone();
    renamed.name = request.new.decoded().to_owned();
    renamed.state_json = raw.to_string();
    Ok(Some(renamed))
}
#[derive(Clone, Debug)]
pub(crate) struct Replay {
    pub owner: String,
    pub request: RenameRequest,
}
