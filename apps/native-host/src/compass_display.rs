//! Ordinary own-town list 48; only projects source-known existing compass
//! copies from the authoritative selected character's state. There is no
//! acquisition, mutation, movement, trade or special-mode entry here.
use crate::store::StoreError;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};
const SOURCE: &str = "source=68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const ID_TEXT: &str = include_str!("../resources/native-entry/compass-display-ids.txt");
const RAW_LEN: usize = 153;
const RAW_TEXT_LEN: usize = 204;
const MAX_ROWS: usize = 100;
const SOURCE_ROWS: usize = 656;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn parse_catalog(text: &str) -> Option<Vec<u32>> {
    let mut lines = text.lines();
    if lines.next() != Some("schema=1")
        || lines.next() != Some(SOURCE)
        || lines.next() != Some("item")
    {
        return None;
    }
    let mut ids = Vec::with_capacity(SOURCE_ROWS);
    for line in lines {
        let id = line.parse::<u32>().ok()?;
        if id == 0
            || id == u32::MAX
            || line != id.to_string()
            || ids.last().is_some_and(|old| *old >= id)
        {
            return None;
        }
        ids.push(id);
        if ids.len() > SOURCE_ROWS {
            return None;
        }
    }
    (ids.len() == SOURCE_ROWS).then_some(ids)
}
fn catalog() -> Result<&'static [u32], StoreError> {
    static IDS: OnceLock<Option<Vec<u32>>> = OnceLock::new();
    IDS.get_or_init(|| parse_catalog(ID_TEXT))
        .as_deref()
        .ok_or_else(invalid)
}
pub(crate) fn body(state: &Value) -> Result<Vec<u8>, StoreError> {
    let state = state.as_object().ok_or_else(invalid)?;
    let Some(rows) = state.get("miang_compasses").filter(|v| !v.is_null()) else {
        return Ok(vec![48, 0, 0]);
    };
    let rows = rows
        .as_array()
        .filter(|v| v.len() <= MAX_ROWS)
        .ok_or_else(invalid)?;
    let ids = catalog()?;
    let mut items = BTreeMap::new();
    for row in rows {
        let row = row
            .as_object()
            .filter(|r| {
                r.len() == 3
                    && r.keys()
                        .all(|k| matches!(k.as_str(), "Slot" | "ItemId" | "Raw"))
            })
            .ok_or_else(invalid)?;
        let slot = row
            .get("Slot")
            .and_then(Value::as_u64)
            .and_then(|n| u16::try_from(n).ok())
            .filter(|&n| usize::from(n) < MAX_ROWS)
            .ok_or_else(invalid)?;
        let item = row
            .get("ItemId")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| ids.binary_search(n).is_ok())
            .ok_or_else(invalid)?;
        let encoded = row
            .get("Raw")
            .and_then(Value::as_str)
            .filter(|s| s.len() == RAW_TEXT_LEN)
            .ok_or_else(invalid)?;
        let mut raw = STANDARD.decode(encoded).map_err(|_| invalid())?;
        // Exact source ValidateCompass checks known item, raw length and raw item
        // identity. Canonical source JSON byte arrays and physical slot ownership
        // are checked separately. The opaque saved attributes are not interpreted.
        if raw.len() != RAW_LEN
            || STANDARD.encode(&raw) != encoded
            || raw[2..6] != item.to_le_bytes()
        {
            return Err(invalid());
        }
        // Source CompassBag copies the stored bytes before changing these two
        // display fields. Never normalize or write the persisted instance.
        raw[..2].copy_from_slice(&slot.to_le_bytes());
        raw[6..10].copy_from_slice(&1u32.to_le_bytes());
        if items.insert(slot, raw).is_some() {
            return Err(invalid());
        }
    }
    let mut out = Vec::with_capacity(3 + items.len() * RAW_LEN);
    out.push(48);
    out.extend((items.len() as u16).to_le_bytes());
    for raw in items.into_values() {
        out.extend(raw);
    }
    Ok(out)
}
// Mail replays dedicated inventories. Retain the old empty-only contract
// outside S and validate the pre-existing S rows before granting anything.
pub(crate) fn mail_projection(state: &Value) -> Option<Vec<u8>> {
    project_for_mail(state, crate::campaign86::s_profile())
}
fn project_for_mail(state: &Value, allow_compass: bool) -> Option<Vec<u8>> {
    if !state["jade_inventory"].is_null()
        && !state["jade_inventory"]
            .as_array()
            .is_some_and(Vec::is_empty)
    {
        return None;
    }
    let packet = body(state).ok()?;
    (allow_compass || packet.len() == 3).then_some(packet)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    // This is a synthetic format-only boundary fixture, not a game item or
    // acquisition simulation. Actual positive source raws come from C#.
    fn format_row(slot: i32, item: u32) -> Value {
        let mut raw = vec![0u8; RAW_LEN];
        raw[2..6].copy_from_slice(&item.to_le_bytes());
        raw[140] = 41;
        json!({"Slot":slot,"ItemId":item,"Raw":STANDARD.encode(raw)})
    }
    #[test]
    fn mail_preserves_s_compasses_and_rejects_duplicate_slots() {
        let item = format_row(96, 490015175);
        let mut state = json!({"miang_compasses":[item.clone()]});
        let prior = state.clone();
        assert_eq!(project_for_mail(&state, true), Some(body(&state).unwrap()));
        assert_eq!(state, prior);
        assert_eq!(project_for_mail(&state, false), None);
        state["miang_compasses"].as_array_mut().unwrap().push(item);
        assert_eq!(project_for_mail(&state, true), None);
        assert_eq!(
            project_for_mail(&json!({"jade_inventory":[{}]}), true),
            None
        );
        assert_eq!(project_for_mail(&json!({}), false), Some(vec![48, 0, 0]));
    }
    #[test]
    fn pinned_catalog_unique_and_strict() {
        let ids = catalog().unwrap();
        assert_eq!(ids.len(), 656);
        assert!(ids.windows(2).all(|r| r[0] < r[1]));
        assert!(ids.binary_search(&490015175).is_ok());
        assert!(ids.binary_search(&1).is_err());
        assert!(parse_catalog(&ID_TEXT.replace("schema=1", "schema=2")).is_none());
        assert!(parse_catalog(&ID_TEXT.replace(SOURCE, "source=unknown")).is_none());
        assert!(parse_catalog(&ID_TEXT.replace("item\n", "item\n1\n")).is_none());
    }
    #[test]
    fn empty_null_and_existing_empty_are_source_shape() {
        for state in [
            json!({}),
            json!({"miang_compasses":null}),
            json!({"miang_compasses":[]}),
        ] {
            assert_eq!(body(&state).unwrap(), [48, 0, 0]);
        }
    }
    #[test]
    fn source_projection_sorts_physical_slots_and_never_writes() {
        let state = json!({"miang_compasses":[format_row(99,490015175),format_row(0,490015177),format_row(42,490015180)],"marker":7});
        let before = state.clone();
        let got = body(&state).unwrap();
        assert_eq!(got.len(), 3 + 3 * RAW_LEN);
        assert_eq!(&got[..3], &[48, 3, 0]);
        for (raw, slot, item) in got[3..]
            .chunks_exact(RAW_LEN)
            .zip([(0u16, 490015177u32), (42, 490015180), (99, 490015175)])
            .map(|(r, (s, i))| (r, s, i))
        {
            assert_eq!(raw[..2], slot.to_le_bytes());
            assert_eq!(raw[2..6], item.to_le_bytes());
            assert_eq!(raw[6..10], 1u32.to_le_bytes());
            assert_eq!(raw[140], 41);
        }
        assert_eq!(state, before);
        assert_eq!(body(&state).unwrap(), got);
    }
    #[test]
    fn rejects_unknown_id_malformed_shape_or_outside_slots() {
        for rows in [
            json!([format_row(-1, 490015175)]),
            json!([format_row(100, 490015175)]),
            json!([format_row(1, 1)]),
            json!([{"Slot":1,"ItemId":490015175,"Raw":"bad"}]),
            json!({"Slot":1}),
            json!([{"Slot":1,"ItemId":490015175,"Raw":null,"extra":1}]),
        ] {
            assert!(body(&json!({"miang_compasses":rows})).is_err());
        }
    }
    #[test]
    fn rejects_duplicate_slots_and_raw_item_mismatch() {
        let a = format_row(2, 490015175);
        let b = format_row(2, 490015177);
        assert!(body(&json!({"miang_compasses":[a.clone(),b]})).is_err());
        let mut bad = a;
        bad["ItemId"] = json!(490015177);
        assert!(body(&json!({"miang_compasses":[bad]})).is_err());
    }
    #[test]
    fn bounded_full_bag_is_not_truncated() {
        let rows: Vec<_> = (0..100)
            .rev()
            .map(|slot| format_row(slot, 490015175))
            .collect();
        let got = body(&json!({"miang_compasses":rows})).unwrap();
        assert_eq!(got.len(), 3 + 100 * RAW_LEN);
        assert_eq!(&got[..3], &[48, 100, 0]);
        assert_eq!(&got[3..5], &0u16.to_le_bytes());
        assert_eq!(
            &got[3 + 99 * RAW_LEN..5 + 99 * RAW_LEN],
            &99u16.to_le_bytes()
        );
        let rows: Vec<_> = (0..101).map(|slot| format_row(slot, 490015175)).collect();
        assert!(body(&json!({"miang_compasses":rows})).is_err());
    }
    #[test]
    fn ordinary_admission_only_accepts_exact_existing_display_state() {
        use crate::store::CharacterRecord;
        let state = json!({"miang_compasses":[format_row(3,490015175)]});
        let mut row = CharacterRecord {
            id: 7,
            account_id: "synthetic".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 100,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        assert!(crate::town_entry::validate_ordinary_entry_character(&row).is_ok());
        row.state_json =
            json!({"miang_compasses":[format_row(3,490015175),format_row(3,490015177)]})
                .to_string();
        assert!(crate::town_entry::validate_ordinary_entry_character(&row).is_err());
        row.state_json = json!({"miang_compasses":[format_row(3,1)]}).to_string();
        assert!(crate::town_entry::validate_ordinary_entry_character(&row).is_err());
    }
}
