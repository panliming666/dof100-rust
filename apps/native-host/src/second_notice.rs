//! Current-character informational second-notice markers (C495 / N426).
//! This set is display state, never a reward, entitlement or other event fact.
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use dof100_wire::PreparedInformNotices426;
use serde_json::{Value, json};
use std::collections::BTreeSet;
const KEY: &str = "inform_notice_2nd";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn ids(state: &Value) -> Result<Vec<u8>, StoreError> {
    let state = state.as_object().ok_or_else(invalid)?;
    let Some(rows) = state.get(KEY).filter(|v| !v.is_null()) else {
        return Ok(Vec::new());
    };
    let rows = rows.as_array().ok_or_else(invalid)?;
    // Original GetSecondNotices accepts integer values, filters out-of-range
    // IDs and returns a distinct sorted set. Unknown malformed state is not
    // silently interpreted as a complete valid list.
    let mut result = BTreeSet::new();
    for value in rows {
        let n = value
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(invalid)?;
        if (0..255).contains(&n) {
            result.insert(n as u8);
        }
    }
    Ok(result.into_iter().collect())
}
fn encode(ids: &[u8]) -> Result<Vec<u8>, StoreError> {
    Ok(PreparedInformNotices426::new(Some(ids))
        .map_err(|_| invalid())?
        .encode_body())
}
pub(crate) fn body(state: &Value) -> Result<Vec<u8>, StoreError> {
    encode(&ids(state)?)
}
fn request_id(body: &[u8]) -> Option<u8> {
    let notice = u32::from_le_bytes(body.try_into().ok()?);
    u8::try_from(notice).ok().filter(|n| *n < 255)
}
struct Plan {
    body: Vec<u8>,
    next: Option<CharacterRecord>,
}
fn plan(row: &CharacterRecord, id: u8) -> Result<Plan, StoreError> {
    let mut state = row.state()?;
    let mut known = ids(&state)?;
    match known.binary_search(&id) {
        Ok(_) => Ok(Plan {
            body: encode(&known)?,
            next: None,
        }),
        Err(index) => {
            known.insert(index, id);
            state[KEY] = json!(known);
            let mut next = row.clone();
            next.state_json = state.to_string();
            Ok(Plan {
                body: encode(&known)?,
                next: Some(next),
            })
        }
    }
}
pub(crate) struct Outcome {
    pub(crate) body: Vec<u8>,
    pub(crate) saved: Option<PreparedSessionCommand>,
}
fn known_failure(e: &StoreError) -> bool {
    matches!(
        e,
        StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord
    )
}
/// Only actual current legitimate Town owner and host-cached role/fixed pool
/// are accepted for even an idempotent readback. Request bytes never supply
/// owner identity. No state other than this role's notice markers may change.
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    expected: Option<&NativeAccountSnapshot>,
    ordinary: bool,
    input: &[u8],
    now: i64,
) -> Result<Option<Outcome>, StoreError> {
    let Some((selected, expected)) = selected.zip(expected).filter(|_| ordinary) else {
        return Ok(None);
    };
    let Some(id) = request_id(input) else {
        return Ok(None);
    };
    if expected.account.id != selected.account_id {
        return Ok(None);
    }
    let attempt = (|| {
        let live = store.account_snapshot(&selected.account_id)?;
        if live.account.id != selected.account_id {
            return Ok(None);
        }
        let physical = crate::quest_shared_cube::physical_selected(expected, &live, selected)?;
        let runtime = crate::selection_switch::source_selected_runtime(&live, &physical)?;
        let planned = plan(&runtime, id)?;
        let Some(next) = planned.next else {
            return Ok(Some(Outcome {
                body: planned.body,
                saved: None,
            }));
        };
        let marker = next.state()?[KEY].clone();
        let next =
            crate::selection_switch::source_selected_physical(&live, &next).and_then(|row| {
                crate::selection_switch::commit_projection(&live, &physical, &row, now)
            })?;
        let mut expected_state = physical.state()?;
        let next_state = next.state()?;
        expected_state[KEY] = marker;
        if next_state != expected_state || body(&next_state)? != planned.body {
            return Ok(None);
        }
        let saved = store.save_native_character_no_cera_delta_stage(&live, &next)?;
        Ok(Some(Outcome {
            body: planned.body,
            saved: Some(saved),
        }))
    })();
    match attempt {
        Err(e) if known_failure(&e) => Ok(None),
        other => other,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 7,
            account_id: "synthetic".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 100,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    #[test]
    fn reads_source_distinct_sorted_and_range_filter() {
        let state = json!({KEY:[9,3,9,-1,255,0,254],"marker":7});
        let before = state.clone();
        assert_eq!(body(&state).unwrap(), [4, 0, 3, 9, 254]);
        assert_eq!(state, before);
    }
    #[test]
    fn missing_null_and_empty_are_empty() {
        for state in [json!({}), json!({KEY:null}), json!({KEY:[]})] {
            assert_eq!(body(&state).unwrap(), [0]);
        }
    }
    #[test]
    fn source_maximum_complete_set_fits_one_count_byte() {
        let state = json!({KEY:(0..255).rev().collect::<Vec<_>>()});
        let out = body(&state).unwrap();
        assert_eq!(out.len(), 256);
        assert_eq!(out[0], 255);
        assert!(out[1..].iter().copied().eq(0..=254));
    }
    #[test]
    fn request_format_and_bounds_are_exact() {
        assert_eq!(request_id(&0u32.to_le_bytes()), Some(0));
        assert_eq!(request_id(&254u32.to_le_bytes()), Some(254));
        for bad in [
            255u32.to_le_bytes().as_slice(),
            u32::MAX.to_le_bytes().as_slice(),
            &[1, 0, 0][..],
            &[],
        ] {
            assert_eq!(request_id(bad), None);
        }
    }
    #[test]
    fn duplicate_preserves_legacy_physical_bytes_and_no_save() {
        let r = row(json!({KEY:[9,3,3,255,-1],"other":"unchanged"}));
        let p = plan(&r, 3).unwrap();
        assert!(p.next.is_none());
        assert_eq!(p.body, [2, 3, 9]);
    }
    #[test]
    fn new_marker_only_changes_role_notice_set_and_is_idempotent() {
        let r = row(json!({KEY:[9,3,9,255,-1],"other":{"keep":7}}));
        let p = plan(&r, 0).unwrap();
        assert_eq!(p.body, [3, 0, 3, 9]);
        let n = p.next.unwrap();
        assert_eq!(n.id, r.id);
        assert_eq!(n.account_id, r.account_id);
        assert_eq!(n.state().unwrap(), json!({KEY:[0,3,9],"other":{"keep":7}}));
        assert!(plan(&n, 0).unwrap().next.is_none());
        let physical = row(json!({"inventory":[],"equipment":[],KEY:[3],"other":7}));
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            account: crate::store::AccountRecord {
                id: physical.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![physical.clone()],
            globals: json!({"AccountFixedMaterials":{"synthetic":{"Version":1,"Revision":1,"Counts":[0,0,0,0,25,0,0,0,0,0,0,0]}}}),
        };
        let logical =
            crate::selection_switch::source_selected_runtime(&snapshot, &physical).unwrap();
        let marked = plan(&logical, 9).unwrap().next.unwrap();
        let actual = crate::selection_switch::source_selected_physical(&snapshot, &marked)
            .and_then(|r| crate::selection_switch::commit_projection(&snapshot, &physical, &r, 0))
            .unwrap();
        assert_eq!(
            actual.state().unwrap(),
            json!({"inventory":[],"equipment":[],KEY:[3,9],"other":7})
        );
        let mut stale = snapshot.clone();
        stale.globals["AccountFixedMaterials"]["synthetic"]["Revision"] = json!(2);
        assert!(crate::quest_shared_cube::physical_selected(&snapshot, &stale, &logical).is_err());
    }
    #[test]
    fn admission_rejects_malformed_notices_instead_of_fake_empty() {
        for bad in [
            json!({"value":1}),
            json!([1, "2"]),
            json!([1, 2147483648i64]),
            json!([1.5]),
        ] {
            let r = row(json!({KEY:bad}));
            assert!(body(&r.state().unwrap()).is_err());
            assert!(crate::town_entry::validate_ordinary_entry_character(&r).is_err());
        }
        assert!(
            crate::town_entry::validate_ordinary_entry_character(&row(json!({KEY:[9,3,3,255,-1]})))
                .is_ok()
        );
    }
}
