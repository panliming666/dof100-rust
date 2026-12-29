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
        return crate::selection_switch::source_selected_physical(snapshot, selected).map(Some);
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

/// Commit returns Updated at an unchanged token, retaining untouched fixed
/// rows in WithInventory's original sequence rather than re-appending them.
pub(crate) fn runtime_after_move(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    physical: &CharacterRecord,
    touched: &[i32],
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let mut state = physical.state()?;
    let next = crate::period_inventory::effective_inventory(&state, now);
    let before = crate::period_inventory::effective_inventory(&selected.state()?, now);
    if !before.iter().any(|row| (363..=374).contains(&row.0)) {
        return crate::selection_switch::source_selected_runtime(snapshot, physical);
    }
    let mut bag = before
        .into_iter()
        .filter(|row| !touched.contains(&row.0))
        .collect::<Vec<_>>();
    bag.extend(next.into_iter().filter(|row| touched.contains(&row.0)));
    state["inventory"] = serde_json::to_value(bag).map_err(|_| StoreError::InvalidRecord)?;
    let mut check = state.clone();
    crate::selection_story_hunt::physical(&mut check, snapshot, &selected.account_id)?;
    if crate::source_state_json::state(&check)? != physical.state_json {
        return Err(StoreError::InvalidRecord);
    }
    let mut runtime = physical.clone();
    runtime.state_json = crate::source_state_json::state(&state)?;
    Ok(runtime)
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
