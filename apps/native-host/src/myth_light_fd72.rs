//! Source fd72 native MythLight classification. This single-template supplement
//! leaves the historical 68 catalog and mail allow-list pinned and unchanged.
use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError};
use serde_json::Value;
pub const ITEM: i64 = 490023249;
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_str(include_str!(
        "../resources/native-entry/myth-light-fd72.json"
    ))
    .map_err(|_| StoreError::InvalidRecord)
}
pub(crate) fn plain() -> Option<crate::plain_material_catalog::PlainMaterial> {
    static ROW: std::sync::OnceLock<Option<crate::plain_material_catalog::PlainMaterial>> =
        std::sync::OnceLock::new();
    *ROW.get_or_init(|| {
        let v = metadata().ok()?;
        if v["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || v["Schema"] != 1
            || v["FactoryBindings"] != 0
            || v["Profile"] != "isolated-original-factory-no-mod-overrides"
            || v["Item"] != ITEM
            || v["Start"] != 121
            || v["End"] != 176
            || v["Capacity"] != i32::MAX
            || v["Binding"] != "[account]"
            || v["SealedAllowed"] != true
            || v["UnsealedAllowed"] != true
            || v["VoucherDays"] != 0
            || v["Durability"] != 0
            || [
                "Separate",
                "SharedStone",
                "Raid",
                "Daily",
                "Special",
                "Monday",
                "Monthly",
                "Adventure",
                "Gift",
            ]
            .iter()
            .any(|key| v[key] != false)
        {
            return None;
        }
        Some(crate::plain_material_catalog::PlainMaterial {
            start: 121,
            capacity: i64::from(i32::MAX),
        })
    })
}
/// Source character commits compare the selected raw view and hidden fixed
/// pool token, retaining old role headers when the raw authority still matches.
pub fn authorized_physical(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    requested: &crate::selection_session::RequestedRoster,
) -> Result<Option<CharacterRecord>, StoreError> {
    if requested.row.id != selected.id
        || requested.row.account_id != selected.account_id
        || requested.fixed_revision
            != crate::selection_session::fixed_view_revision(snapshot, &selected.account_id)?
        || requested.row.state_json != selected.state_json
    {
        return Ok(None);
    }
    let Some(current) = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
    else {
        return Ok(None);
    };
    if crate::ordinary3_card_session::selected_matches_current(snapshot, selected)? {
        let mut physical = selected.clone();
        physical.state_json = current.state_json.clone();
        return Ok(Some(physical));
    }
    // ReplaceFixedRows preserves cached fixed-row positions at equal counts.
    // Require exact trusted raw input and exact stripped physical bytes.
    let mut state = selected.state()?;
    if crate::source_state_json::state(&state)? != selected.state_json {
        return Ok(None);
    }
    if crate::selection_story_hunt::physical(&mut state, snapshot, &selected.account_id).is_err()
        || crate::source_state_json::state(&state)? != current.state_json
    {
        return Ok(None);
    }
    let mut physical = selected.clone();
    physical.state_json = current.state_json.clone();
    Ok(Some(physical))
}

pub fn request(body: &[u8]) -> bool {
    let value = |from: usize| {
        body.get(from..from + 4)
            .and_then(|bytes| <[u8; 4]>::try_from(bytes).ok())
            .map(u32::from_le_bytes)
            .map(i64::from)
    };
    if crate::account_cargo_moves::parse_request(body).is_some()
        || crate::personal_cargo::parse_personal_request(body).is_some()
    {
        return value(3) == Some(ITEM);
    }
    crate::main_bag_moves::parse_request(body).is_some()
        && (value(3) == Some(ITEM) || value(14) == Some(ITEM))
}

/// Stale item-code replies are still routed by the old selected holding,
/// without replacing that view with a freshly read database inventory.
pub fn request_for(
    body: &[u8],
    selected: Option<&CharacterRecord>,
    now: i64,
) -> Result<bool, StoreError> {
    if request(body) {
        return Ok(true);
    }
    if crate::main_bag_moves::parse_request(body).is_none() {
        return Ok(false);
    }
    let Some(selected) = selected else {
        return Ok(false);
    };
    let first = i32::from(u16::from_le_bytes(
        body[1..3]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    ));
    let second = i32::from(u16::from_le_bytes(
        body[12..14]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    ));
    Ok(crate::tutorial_flags::inventory(&selected.state()?, now)
        .iter()
        .any(|row| row.1 == ITEM && (row.0 == first || row.0 == second)))
}

/// Original PlanMythLight checks the old selected holding, then stages one
/// relocation at a time. A failed placement discards only that local attempt.
pub fn needs_repair(row: &CharacterRecord, now: i64) -> Result<bool, StoreError> {
    Ok(crate::tutorial_flags::inventory(&row.state()?, now)
        .iter()
        .any(|row| row.1 == ITEM && (3..=120).contains(&row.0)))
}

pub fn plan_repair(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if !needs_repair(row, now)? {
        return Ok(None);
    }
    let state = crate::selection_switch::commit_view(snapshot, row)?;
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let old: Vec<_> = bag
        .iter()
        .copied()
        .filter(|item| item.1 == ITEM && (3..=120).contains(&item.0))
        .collect();
    if old.is_empty() {
        return Ok(None);
    }
    let end = 152 + crate::tutorial_flags::expansion(&state);
    let maximum = i64::from(i32::MAX);
    let mut changed = false;
    for item in old {
        if crate::tutorial_flags::locked(&state, item.0) || item.2 > maximum {
            continue;
        }
        let mut staged = bag.clone();
        let Some(at) = staged.iter().position(|row| *row == item) else {
            continue;
        };
        staged.remove(at);
        if let Some(at) = staged.iter().position(|row| {
            row.1 == ITEM
                && row.2 <= maximum - item.2
                && !crate::tutorial_flags::locked(&state, row.0)
                && (121..=end).contains(&row.0)
        }) {
            staged[at].2 += item.2;
        } else {
            let used: std::collections::BTreeSet<_> = staged.iter().map(|row| row.0).collect();
            if used.len() != staged.len() {
                continue;
            }
            let Some(slot) = (121..=end)
                .find(|slot| !used.contains(slot) && !crate::tutorial_flags::locked(&state, *slot))
            else {
                continue;
            };
            staged.push((slot, ITEM, item.2));
        }
        bag = staged;
        changed = true;
    }
    if !changed {
        return Ok(None);
    }
    // Retained unrelated copies use the original writer path unchanged; only
    // the newly placed native MythLight template needs a durability answer.
    let mut runtime = row.clone();
    runtime.state_json = state.to_string();
    let Some(received) =
        crate::tutorial_flags::write_received_untimed(&runtime, state, &bag, now, |item| {
            (item == ITEM).then_some(0)
        })?
    else {
        return Ok(None);
    };
    let physical = crate::selection_switch::source_selected_physical(snapshot, &received)?;
    crate::selection_switch::commit_projection(snapshot, row, &physical, now).map(Some)
}
