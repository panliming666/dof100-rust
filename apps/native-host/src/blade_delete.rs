//! Original fd72 legacy BladeSong restriction and roster conversion stages.
//! Deletion only reads conversion eligibility; the separate actual roster
//! stage commits an already-capped role's conversion. Neither grants an event
//! enrollment nor bypasses account-growth, identity, online or guild guards.
use crate::store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct BladeInfo {
    pub is_blade: bool,
    pub converted: bool,
    pub converted_reason: String,
    pub train_level: i32,
    pub train_exp: i64,
    pub claimed: Vec<String>,
}
pub fn parse(raw: &str) -> BladeInfo {
    let Ok(root) = serde_json::from_str::<Value>(raw) else {
        return BladeInfo::default();
    };
    let Some(blade) = root.get("blade_song").and_then(Value::as_object) else {
        return BladeInfo::default();
    };
    let int = |name: &str| {
        blade
            .get(name)
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
    };
    let long = |name: &str| blade.get(name).and_then(Value::as_i64);
    BladeInfo {
        is_blade: true,
        converted: blade.get("converted").and_then(Value::as_bool) == Some(true),
        converted_reason: blade
            .get("converted_reason")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned(),
        train_level: int("train_level")
            .or_else(|| int("trainLevel"))
            .unwrap_or(0),
        train_exp: long("train_exp").or_else(|| long("trainExp")).unwrap_or(0),
        claimed: blade
            .get("claimed")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
    }
}
pub fn restricted(raw: &str, level: i32, event_ended: bool) -> bool {
    if level >= 100 || event_ended {
        return false;
    }
    let info = parse(raw);
    info.is_blade && !info.converted
}
/// CharStore.ParseState catches failures from either integer field together;
/// its delete fallback reads the physical JSON level, not CharRow.Level.
pub fn physical_level(raw: &str) -> i32 {
    let result = || {
        let state: Value = serde_json::from_str(raw).ok()?;
        let state = state.as_object()?;
        let integer = |key: &str, missing: i32| match state.get(key) {
            None => Some(missing),
            Some(value) => value.as_i64().and_then(|n| i32::try_from(n).ok()),
        };
        let level = integer("level", 1)?;
        integer("job", 0)?;
        Some(level)
    };
    result().unwrap_or(1)
}
pub(crate) fn legacy_blocks_delete(row: &CharacterRecord) -> bool {
    // EventEnded is false in original fd72 even when the activity is paused.
    // The outer C6 header restriction and inner physical-state restriction
    // are separate guards; neither manufactures a converted marker.
    restricted(&row.state_json, i32::from(row.level), false)
        || restricted(&row.state_json, physical_level(&row.state_json), false)
}

/// One original BladeSongConvertIfNeeded candidate. Call only from the actual
/// roster/selection conversion point, independently of any deletion plan.
pub fn conversion_candidate(
    snapshot: &NativeAccountSnapshot,
    physical: &CharacterRecord,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let info = parse(&physical.state_json);
    if !info.is_blade || info.converted || physical.level < 100 {
        return Ok(None);
    }
    let mut logical = crate::selection_switch::source_selected_runtime(snapshot, physical)?;
    let mut state = logical.state()?;
    let blade = state["blade_song"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?;
    blade.insert("converted".into(), Value::Bool(true));
    blade.insert("converted_reason".into(), Value::String("level100".into()));
    blade.insert("converted_at".into(), Value::from(now));
    logical.state_json = crate::source_state_json::state(&state)?;
    let candidate = crate::selection_switch::source_selected_physical(snapshot, &logical)?;
    let mut candidate =
        crate::selection_switch::commit_projection(snapshot, physical, &candidate, now)?;
    candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
    Ok(Some(candidate))
}
pub(crate) struct RosterConversion {
    pub snapshot: NativeAccountSnapshot,
    pub changed: Vec<CharacterRecord>,
}
/// Source loops over the just-read roster, committing each role separately.
/// A rejected save keeps that role and proceeds; an uncertain commit remains
/// uncertain and stops the native transport through its existing error path.
pub(crate) fn convert_roster(
    store: &NativeMysqlStore,
    mut snapshot: NativeAccountSnapshot,
    mut clock: impl FnMut() -> Result<i64, StoreError>,
) -> Result<RosterConversion, StoreError> {
    let roster = snapshot.characters.clone();
    let mut changed = vec![];
    for before in roster {
        let info = parse(&before.state_json);
        if !info.is_blade || info.converted || before.level < 100 {
            continue;
        }
        let Some(candidate) = conversion_candidate(&snapshot, &before, clock()?)? else {
            continue;
        };
        match store.save_native_character_no_cera_delta_stage(&snapshot, &candidate) {
            Ok(saved) => {
                changed.push(saved.character);
                snapshot = saved.snapshot;
            }
            Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
            Err(_) => {}
        }
    }
    Ok(RosterConversion { snapshot, changed })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_parse_keeps_original_whole_try_fallback() {
        assert_eq!(physical_level(r#"{"level":100,"job":0}"#), 100);
        for raw in [
            r#"{"level":100,"job":"old"}"#,
            r#"{"level":null}"#,
            r#"{"level":2147483648}"#,
            "null",
            "{",
        ] {
            assert_eq!(physical_level(raw), 1);
        }
    }
    #[test]
    #[ignore = "217 actual original fd72 read-only deletion restriction inputs"]
    fn actual_fd72_blade_deletion_restriction_matches_original_api() {
        let raw = std::fs::read(std::env::var("CSHARP_BLADE_DELETE_JSON").unwrap()).unwrap();
        assert!(raw.len() <= 1_048_576);
        let source: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["Host"], false);
        assert_eq!(source["Store"], false);
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 217);
        for case in cases {
            let (raw, level) = if case["Row"].is_null() {
                ("null", 100)
            } else {
                (
                    case["Row"]["StateJson"].as_str().unwrap(),
                    case["Row"]["Level"].as_i64().unwrap() as i32,
                )
            };
            assert_eq!(
                serde_json::to_value(parse(raw)).unwrap(),
                case["Parsed"],
                "{}",
                case["Name"]
            );
            let blocked = restricted(raw, level, case["EventEnded"].as_bool().unwrap());
            assert_eq!(blocked, case["Restricted"], "{}", case["Name"]);
            assert_eq!(!blocked, case["CanDelete"], "{}", case["Name"]);
        }
        println!("NATIVE_FD72_BLADE_DELETE_GUARD_PASS cases=217 host=false store=false");
    }
}
