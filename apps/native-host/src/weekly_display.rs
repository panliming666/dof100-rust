//! Original own-account weekly display. No dungeon admissions or rewards.
use crate::{
    adventure_account::{normalized_account, valid_weekly_dungeons_selection},
    adventure_session::AdventureSession,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn counts_failure(body: &[u8]) -> [u8; 6] {
    [
        0,
        1,
        0,
        body.first().copied().unwrap_or(0),
        body.get(1).copied().unwrap_or(28),
        0,
    ]
}

/// Source's exact named member list. Only the explicitly verified Lv<95
/// original zero-table branch is admitted; a high-level row is not empty
/// progress and must never be reported as such.
pub(crate) fn low_level_counts(
    rows: &[CharacterRecord],
    selected: &CharacterRecord,
    body: &[u8],
) -> Result<Vec<u8>, StoreError> {
    let invalid = || StoreError::InvalidRecord;
    if body.len() < 3
        || body[1] > 28
        || !(1..=14).contains(&body[2])
        || selected.account_id.is_empty()
        || rows.is_empty()
        || rows.iter().any(|row| row.account_id != selected.account_id)
        || !rows.iter().any(|row| row.id == selected.id)
    {
        return Err(invalid());
    }
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?;
    let mut members = BTreeMap::new();
    for row in rows {
        let name = codec.encode_text(&row.name).map_err(|_| invalid())?;
        if name.is_empty()
            || name.len() >= 30
            || row.name.contains('\0')
            || members.insert(name, row).is_some()
        {
            return Err(invalid());
        }
    }
    let mut offset = 3usize;
    let mut seen = BTreeSet::new();
    let mut output = vec![body[0], body[2]];
    for _ in 0..body[2] {
        let size = i32::from_le_bytes(
            body.get(offset..offset + 4)
                .ok_or_else(invalid)?
                .try_into()
                .map_err(|_| invalid())?,
        );
        if !(1..30).contains(&size) {
            return Err(invalid());
        }
        offset += 4;
        let size = usize::try_from(size).map_err(|_| invalid())?;
        let raw = body.get(offset..offset + size).ok_or_else(invalid)?;
        let row = members.get(raw).ok_or_else(invalid)?;
        if row.level >= 95 || !seen.insert(row.id) {
            return Err(invalid());
        }
        output.extend_from_slice(&(size as u32).to_le_bytes());
        output.extend_from_slice(raw);
        output.extend([0; 252]);
        offset += size;
    }
    if offset != body.len() {
        return Err(invalid());
    }
    Ok(output)
}

pub(crate) struct Preference {
    pub body: [u8; 5],
    pub saved: Option<NativeAccountSnapshot>,
}

/// Explicit display preferences only. Source null and saved-default are
/// distinct, but reselecting the same actual preference performs no write.
pub(crate) fn choose(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: &AdventureSession,
    now: i64,
    body: &[u8],
) -> Result<Option<Preference>, StoreError> {
    let Ok(selection) = <[u8; 5]>::try_from(body) else {
        return Ok(None);
    };
    if !valid_weekly_dungeons_selection(&selection)
        || crate::adventure_day::warm_owner_overview(snapshot, row, cache, now)?.is_none()
    {
        return Ok(None);
    }
    let previous = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|accounts| accounts.get(&row.account_id))
        .ok_or(StoreError::InvalidRecord)?;
    let data = normalized_account(Some(previous), now)?;
    // No implicit service-period refresh, asset change or challenge award.
    if data != *previous {
        return Ok(None);
    }
    let encoded = STANDARD.encode(selection);
    if data["WeeklyDungeons"].as_str() == Some(encoded.as_str()) {
        return Ok(Some(Preference {
            body: selection,
            saved: None,
        }));
    }
    let mut globals = snapshot.globals.clone();
    let saved_data = globals
        .get_mut("AdventureAccounts")
        .and_then(|accounts| accounts.get_mut(&row.account_id))
        .ok_or(StoreError::InvalidRecord)?;
    saved_data["WeeklyDungeons"] = json!(encoded);
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let saved = store.save_ordinary3_adventure(snapshot, physical, &globals)?;
    Ok(Some(Preference {
        body: selection,
        saved: Some(saved.snapshot),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: u16, owner: &str, name: &str, level: u8) -> CharacterRecord {
        CharacterRecord {
            id,
            account_id: owner.into(),
            slot: 0,
            favorite_slot: 0,
            name: name.into(),
            level,
            job: 0,
            state_json: "{}".into(),
            other: BTreeMap::new(),
        }
    }

    fn body(names: &[&str]) -> Vec<u8> {
        let mut output = vec![99, 28, names.len() as u8];
        for name in names {
            output.extend_from_slice(&(name.len() as u32).to_le_bytes());
            output.extend_from_slice(name.as_bytes());
        }
        output
    }

    #[test]
    fn low_table_is_not_unverified_high_level_or_other_owner_authority() {
        let own = row(1, "own", "One", 1);
        let two = row(2, "own", "Two", 94);
        let high = row(3, "own", "High", 95);
        let other = row(4, "other", "Foreign", 1);
        let ordinary = vec![own.clone(), two, high];
        let data = low_level_counts(&ordinary, &own, &body(&["Two", "One"])).unwrap();
        assert_eq!(&data[..2], &[99, 2]);
        assert_eq!(&data[2..9], &[3, 0, 0, 0, b'T', b'w', b'o']);
        assert!(data[9..261].iter().all(|&v| v == 0));
        assert!(low_level_counts(&ordinary, &own, &body(&["High"])).is_err());
        assert!(low_level_counts(&ordinary, &own, &body(&["One", "One"])).is_err());
        assert!(low_level_counts(&ordinary, &own, &body(&["Foreign"])).is_err());
        assert!(low_level_counts(&[own.clone(), other], &own, &body(&["One"])).is_err());
        assert_eq!(counts_failure(&[]), [0, 1, 0, 0, 28, 0]);
    }

    #[test]
    fn only_source_display_indices_and_repeated_empty_positions() {
        assert!(valid_weekly_dungeons_selection(&[27, 26, 19, 22, 24]));
        assert!(valid_weekly_dungeons_selection(&[255, 255, 0, 17, 27]));
        assert!(valid_weekly_dungeons_selection(&[255; 5]));
        assert!(!valid_weekly_dungeons_selection(&[0, 0, 255, 255, 255]));
        assert!(!valid_weekly_dungeons_selection(&[2, 255, 255, 255, 255]));
        assert!(!valid_weekly_dungeons_selection(&[28, 255, 255, 255, 255]));
        assert!(!valid_weekly_dungeons_selection(&[255; 4]));
    }
}
