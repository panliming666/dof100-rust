//! Source-backed default N2110 projection only. No session authority,
//! activity configuration, login fact, task update, claim, or persistence.
//!
//! Fixed C# fd72: GameServer.WeeklyWindow.cs::WeeklyMissionView and
//! GameServer.FestivalWeek.cs::WeeklyFacts; FestivalWeek.Pvf.cs has eight
//! rows (IDs 1..=8), five point tiers, and three weekly character slots.
//! The actual source-only #583 ready-owner activation run52694089044 /
//! job163077578634 observed exact default N2110 twice and zero durable
//! mutations. The source enabled *login* is a different path (task 8).
use crate::{festival::NativeFestivalCatalog, store::StoreError};
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

/// Only a source-default current owner's weekly book is supported.
/// No role or endpoint is selected here: the eventual caller must already
/// prove the authoritative owner and the real closed→enabled ready boundary.
pub(crate) fn default_body(document: Option<&Value>, owner: &str) -> Result<[u8; 225], StoreError> {
    if owner.is_empty() || owner.trim() != owner {
        return Err(invalid());
    }
    let saved = match document {
        None => None,
        Some(root) => match root.as_object().ok_or_else(invalid)?.get("Festivals") {
            None => None,
            Some(festivals) => festivals.as_object().ok_or_else(invalid)?.get(owner),
        },
    };
    let catalog = NativeFestivalCatalog::pinned()?;
    let account = catalog.normalize_account(saved)?;
    catalog.require_supported(&account)?;
    let default = catalog.normalize_account(None)?;
    let default_weekly = default.get("Weekly").ok_or_else(invalid)?;
    // A raw missing Weekly field is the original typed default. Present
    // malformed or nondefault field remains unsupported; do not normalize
    // a real old/current/future week, progress, receipt, or claim to zero.
    if let Some(raw) = saved.and_then(|value| value.get("Weekly"))
        && raw != default_weekly
    {
        return Err(invalid());
    }
    if account.get("Weekly") != Some(default_weekly) {
        return Err(invalid());
    }
    let mut body = [0; 225];
    for id in 1i32..=8 {
        let at = 9 + 12 * (id as usize - 1);
        body[at..at + 4].copy_from_slice(&id.to_le_bytes());
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// #583 fixed original actual default observation, no login fact/claim.
    /// Compare every output byte against the source layout independently of
    /// the 8-row builder loop. Source rows occupy offsets 9,21,...93.
    #[test]
    fn original_default_is_exact_225_bytes() {
        let mut source = [0u8; 225];
        for (offset, id) in [
            (9, 1),
            (21, 2),
            (33, 3),
            (45, 4),
            (57, 5),
            (69, 6),
            (81, 7),
            (93, 8),
        ] {
            source[offset] = id;
        }
        let default = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        for document in [
            None,
            Some(json!({})),
            Some(json!({"Festivals":{}})),
            Some(json!({"Festivals":{"fixture_owner":{}}})),
            Some(json!({"Festivals":{"fixture_owner":default}})),
        ] {
            assert_eq!(
                default_body(document.as_ref(), "fixture_owner").unwrap(),
                source
            );
        }
    }

    #[test]
    fn nondefault_or_malformed_owner_book_is_not_zeroed() {
        let default = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        let base = default["Weekly"].clone();
        for (field, value) in [
            ("Week", json!(105000)),
            ("LastLogin", json!(700000)),
            ("Counts", json!([0, 0, 0, 0, 0, 0, 0, 1])),
            ("Counts", json!([0, 0, 0, 0, 0, 0, 0])),
            ("Counts", json!([0, 0, 0, 0, 0, 0, 0, -1])),
            ("Claimed", json!({"1": 1})),
            ("ClaimNames", json!({"1": "fixture"})),
            ("Receipts", json!({"1": [1,0]})),
            ("MiangReceipts", json!({"1": 1})),
            ("RaidReceipts", json!({"1": 1})),
            ("LastClear", json!({"1": 1})),
            ("UnknownWeeklyField", json!(0)),
        ] {
            let mut weekly = base.clone();
            weekly[field] = value;
            let doc = json!({"Festivals":{"fixture_owner":{"Weekly":weekly}}});
            assert!(
                default_body(Some(&doc), "fixture_owner").is_err(),
                "{field}"
            );
        }
        for doc in [
            json!(null),
            json!([]),
            json!({"Festivals":null}),
            json!({"Festivals":[]}),
            json!({"Festivals":{"fixture_owner":null}}),
            json!({"Festivals":{"fixture_owner":{"Weekly":null}}}),
            json!({"Festivals":{"fixture_owner":{"Weekly":{}}}}),
        ] {
            assert!(default_body(Some(&doc), "fixture_owner").is_err());
        }
    }

    #[test]
    fn exact_owner_projection_does_not_read_or_reset_other_owner() {
        // A sibling is not used to infer current own weekly progress.
        let doc = json!({"Festivals":{"fixture_peer":{"Weekly":{"Counts":[1,2,3,4,5,6,7,8]}}}});
        let before = doc.clone();
        assert_eq!(
            default_body(Some(&doc), "fixture_owner").unwrap(),
            default_body(None, "fixture_owner").unwrap()
        );
        assert!(default_body(Some(&doc), "fixture_peer").is_err());
        assert_eq!(doc, before);
        assert!(default_body(None, "").is_err());
        assert!(default_body(None, " fixture_owner").is_err());
    }
}
