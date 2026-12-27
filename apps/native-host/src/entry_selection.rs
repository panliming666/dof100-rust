//! Ordinary-channel admission body preparation from the current native row.
//! The complete entry transaction and online session owner publish these bodies.
use crate::store::{CharacterRecord, StoreError, fatigue_day};
use dof100_domain::FatigueDay;
use dof100_wire::{
    OrdinarySelection4Facts, OrdinaryTownSelfFacts, PreparedOrdinaryLegacySelection4Body,
    PreparedOrdinarySelection4Body, PreparedOrdinaryTownSelf,
};
use serde_json::Value;

pub struct OrdinarySelectionBodies {
    pub reply4: Vec<u8>,
    pub fatigue36: [u8; 10],
    pub area23: Vec<u8>,
    pub self24: Vec<u8>,
}
/// Original packet getters normalize fatigue transiently even when its earlier
/// persistent daily write failed. Other fields continue to use the saved row.
pub(crate) fn source_getter_selection_bodies(
    row: &CharacterRecord,
    now: i64,
    legacy_room: bool,
) -> Result<OrdinarySelectionBodies, StoreError> {
    let mut view = row.clone();
    view.state_json = crate::daily_fatigue::normalize_fatigue(&row.state()?, now)?.to_string();
    ordinary_selection_bodies(&view, now, legacy_room)
}
pub fn ordinary_selection_bodies(
    row: &CharacterRecord,
    now: i64,
    legacy_room: bool,
) -> Result<OrdinarySelectionBodies, StoreError> {
    let invalid = || StoreError::InvalidRecord;
    if !(0..=253_402_271_999).contains(&now) {
        return Err(invalid());
    }
    let state = row.state()?;
    let today = fatigue_day(FatigueDay::from_unix_seconds(now).ordinal());
    let day = state
        .get("fatigue_day")
        .and_then(Value::as_str)
        .ok_or_else(invalid)?;
    // The store must durably reconcile an older/undated row first. A packet
    // projection cannot reset fatigue or discard its daily quest receipts.
    if day < today.as_str() || day.len() != 8 || !day.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    let limit = state
        .get("fatigue_limit")
        .map_or(Some(156), Value::as_i64)
        .and_then(|n| u16::try_from(n).ok())
        .ok_or_else(invalid)?;
    let remaining = state
        .get("fatigue")
        .map_or(Some(156), Value::as_i64)
        .ok_or_else(invalid)?
        .clamp(0, i64::from(limit)) as u16;
    let created = state
        .get("created")
        .and_then(Value::as_i64)
        .ok_or_else(invalid)?;
    let facts = OrdinarySelection4Facts {
        ordinary_channel: true,
        channel_type: 22,
        town: 38,
        area: 1,
        x: 450,
        y: 234,
        direction: 5,
        pc_room: if legacy_room { 2 } else { 0 },
        black_diamond: false,
        pending_story_restoration: false,
        role_id: u64::from(row.id),
        created_utc_seconds: created,
        fatigue_remaining: u32::from(remaining),
        fatigue_limit: u32::from(limit),
        tutorial_finished: state
            .get("tutorial_finished")
            .map_or(Some(false), Value::as_bool)
            .ok_or_else(invalid)?,
    };
    let reply4 = if legacy_room {
        PreparedOrdinaryLegacySelection4Body::new(Some(facts))
            .map_err(|_| invalid())?
            .body()
            .to_vec()
    } else {
        PreparedOrdinarySelection4Body::new(facts)
            .map_err(|_| invalid())?
            .body()
            .to_vec()
    };
    let location = PreparedOrdinaryTownSelf::new(Some(OrdinaryTownSelfFacts {
        ordinary_channel: true,
        channel_type: 22,
        role_id: u64::from(row.id),
        town: 38,
        area: 1,
        x: 450,
        y: 234,
        direction: 5,
    }))
    .map_err(|_| invalid())?;
    let mut fatigue36 = [0; 10];
    fatigue36[..2].copy_from_slice(&(limit - remaining).to_le_bytes());
    fatigue36[2..4].copy_from_slice(&limit.to_le_bytes());
    Ok(OrdinarySelectionBodies {
        reply4,
        fatigue36,
        area23: location.user_area23().to_vec(),
        self24: location.area_users_self24().to_vec(),
    })
}
