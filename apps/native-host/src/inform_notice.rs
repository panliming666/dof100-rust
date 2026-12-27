//! Original C495 second-stage notice confirmation and C4 N426 projection.
//! The duplicate path is a source read-only acknowledgement, not a save.
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn ids(row: &CharacterRecord) -> Result<BTreeSet<u8>, StoreError> {
    let state = row.state()?;
    let Some(values) = state.get("inform_notice_2nd").and_then(Value::as_array) else {
        return Ok(BTreeSet::new());
    };
    values.iter().try_fold(BTreeSet::new(), |mut out, value| {
        let id = value
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or(StoreError::InvalidRecord)?;
        if (0..255).contains(&id) {
            out.insert(id as u8);
        }
        Ok(out)
    })
}

pub fn second_body(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    let notices = ids(row)?;
    let mut body = Vec::with_capacity(notices.len() + 1);
    body.push(notices.len() as u8);
    body.extend(notices);
    Ok(body)
}

pub struct Scope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
    pub authority: Option<&'a RequestedRoster>,
}

pub enum Outcome {
    Silent,
    Duplicate(Vec<u8>),
    Saved {
        prepared: Box<PreparedSessionCommand>,
        body: Vec<u8>,
    },
}

pub fn execute(store: &NativeMysqlStore, scope: Scope<'_>) -> Result<Outcome, StoreError> {
    let Scope {
        row,
        account,
        phase,
        body,
        now,
        authority,
    } = scope;
    let (Some(row), Some(account), Ok(raw)) = (row, account, <[u8; 4]>::try_from(body)) else {
        return Ok(Outcome::Silent);
    };
    let id = u32::from_le_bytes(raw);
    if account != row.account_id || phase != "Town" || id >= 255 {
        return Ok(Outcome::Silent);
    }
    let logical = authority.map_or(row, |view| &view.row);
    let mut notices = ids(row)?;
    // MarkSecondNotice returns expected before any storage check if already
    // present. The live-owner guard belongs to the outer dispatcher.
    if !notices.insert(id as u8) {
        return Ok(Outcome::Duplicate(second_body(row)?));
    }
    let result = (|| {
        let snapshot = store.account_snapshot(account)?;
        if fixed_view_revision(&snapshot, account)? != authority.and_then(|a| a.fixed_revision) {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|r| r.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let mut state = logical.state()?;
        state["inform_notice_2nd"] = json!(notices);
        let mut next = logical.clone();
        next.state_json = state.to_string();
        let next = source_selected_physical(&snapshot, &next)?;
        let next = commit_projection(&snapshot, before, &next, now)?;
        let prepared = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        let body = second_body(&prepared.character)?;
        Ok(Outcome::Saved {
            prepared: Box::new(prepared),
            body,
        })
    })();
    match result {
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(Outcome::Silent),
        other => other,
    }
}

pub struct Cache<'a> {
    pub selected: &'a mut Option<CharacterRecord>,
    pub owner_snapshot: &'a mut Option<NativeAccountSnapshot>,
    pub roster: &'a mut [CharacterRecord],
    pub authority: &'a mut BTreeMap<u16, RequestedRoster>,
    pub accepted: &'a mut Vec<u32>,
}

/// ApplyTicketRow updates only the matching selected role. Duplicate confirms
/// retain the original hidden fixed-material view and avoid any SQL refresh.
pub fn adopt(cache: Cache<'_>, prepared: Option<PreparedSessionCommand>) -> Result<(), StoreError> {
    if let Some(prepared) = prepared {
        let row = prepared.character;
        let view = RequestedRoster::from_physical(&prepared.snapshot, &row)?;
        cache.authority.insert(row.id, view);
        *cache.selected = Some(row);
        *cache.owner_snapshot = Some(prepared.snapshot);
    }
    let row = cache.selected.as_ref().ok_or(StoreError::InvalidRecord)?;
    *cache.accepted = crate::quests::accepted_ids(&row.state()?)?;
    if let Some(cached) = cache.roster.iter_mut().find(|cached| cached.id == row.id) {
        *cached = row.clone();
    }
    Ok(())
}
