//! Fixed fd72 source GameServer.JewelWorkshop03.PublishJewel03Async:
//! strictly default own N1198 panel, no crafting, socket, grant, equipment
//! effect, visibility or activity admission. Detached until the real ready
//! ordinary current-owner wrapper and exclusive source 4181 profile are
//! independently verified. Source implicit 4179 is output only.
//! Actual original default source #605 (52701787160) is the wire reference.
use crate::{
    festival::NativeFestivalCatalog,
    store::{CharacterRecord, JourneyDocument, NativeAccountSnapshot},
};

/// Only a verified default source owner record can create this body. The
/// private marker carries no arbitrary statistics or user-supplied values.
/// Its caller must supply the actual current authenticated owner's fresh
/// physical row; this helper itself does not admit an event or a connection.
pub(crate) struct DefaultJewelPanel {
    _sealed: (),
}
impl DefaultJewelPanel {
    pub(crate) fn from_current(
        snapshot: &NativeAccountSnapshot,
        physical: &CharacterRecord,
        saved: &JourneyDocument,
    ) -> Option<Self> {
        // Exact scope of original #605 ordinary newborn fixture only.
        if physical.id == 0
            || physical.account_id.is_empty()
            || snapshot.account.id != physical.account_id
            || snapshot.characters.as_slice() != std::slice::from_ref(physical)
            || physical.level != 1
            || physical.job != 2
            || physical.state().ok()?.get("grow_type")?.as_u64() != Some(1)
        {
            return None;
        }
        let own = match (saved.revision, saved.document.as_ref()) {
            (0, None) => None,
            (r, Some(document)) if r > 0 => document
                .as_object()?
                .get("Festivals")?
                .as_object()?
                .get(&physical.account_id)
                .filter(|v| !v.is_null()),
            _ => return None,
        };
        let catalog = NativeFestivalCatalog::pinned().ok()?;
        let account = catalog.normalize_account(own).ok()?;
        // Keep all pre-existing unsupported field checks. No exception for
        // nondefault ring, current effects, album or other event records.
        catalog.require_supported(&account).ok()?;
        let defaults = catalog.normalize_account(None).ok()?;
        if account
            .as_object()?
            .keys()
            .any(|key| !defaults.as_object().is_some_and(|a| a.contains_key(key)))
        {
            return None;
        }
        if account.get("FoundSets")?.as_u64() != Some(0) || !account.get("ActiveRing")?.is_null() {
            return None;
        }
        Some(Self { _sealed: () })
    }

    /// Original 37 byte packet: 4179 output event ID, then zero default
    /// mask, 64-bit album, remaining, expiry and reserved values.
    pub(crate) fn body(&self) -> [u8; 37] {
        let mut body = [0u8; 37];
        body[..4].copy_from_slice(&4179i32.to_le_bytes());
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::{Value, json};

    fn fixture() -> (NativeAccountSnapshot, CharacterRecord) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture-jewel-owner".into(),
            slot: 0,
            name: "JewelFixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        (snapshot, row)
    }
    fn document(owner: &str, book: Value) -> JourneyDocument {
        let mut value = json!({"Festivals":{}});
        value["Festivals"][owner] = book;
        JourneyDocument {
            revision: 1,
            document: Some(value),
        }
    }

    #[test]
    fn source_default_37_bytes_and_no_mutation() {
        let (snapshot, row) = fixture();
        let absent = JourneyDocument {
            revision: 0,
            document: None,
        };
        let mut expected = [0u8; 37];
        expected[..4].copy_from_slice(&[0x53, 0x10, 0, 0]);
        assert_eq!(
            DefaultJewelPanel::from_current(&snapshot, &row, &absent)
                .unwrap()
                .body(),
            expected
        );
        let default = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        let saved = document(&row.account_id, default);
        let prior = saved.clone();
        assert_eq!(
            DefaultJewelPanel::from_current(&snapshot, &row, &saved)
                .unwrap()
                .body(),
            expected
        );
        assert_eq!(saved, prior);
        // Original ReadFestival's absent own record reads a new default;
        // unrelated owners' album/effects are never copied or disclosed.
        let mut foreign_book = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        foreign_book["FoundSets"] = json!(17);
        let foreign = document("fixture-other", foreign_book);
        assert_eq!(
            DefaultJewelPanel::from_current(&snapshot, &row, &foreign)
                .unwrap()
                .body(),
            expected
        );
        let own_null = document(&row.account_id, Value::Null);
        assert_eq!(
            DefaultJewelPanel::from_current(&snapshot, &row, &own_null)
                .unwrap()
                .body(),
            expected
        );
    }

    #[test]
    fn source_scope_and_nondefault_fail_closed() {
        let (snapshot, row) = fixture();
        let absent = JourneyDocument {
            revision: 0,
            document: None,
        };
        let mut wrong = row.clone();
        wrong.account_id = "fixture-other".into();
        assert!(DefaultJewelPanel::from_current(&snapshot, &wrong, &absent).is_none());
        let mut wrong = row.clone();
        wrong.job = 0;
        assert!(DefaultJewelPanel::from_current(&snapshot, &wrong, &absent).is_none());
        let mut stale = row.clone();
        stale.state_json = json!({"grow_type":1,"favorite_slot":2}).to_string();
        assert!(DefaultJewelPanel::from_current(&snapshot, &stale, &absent).is_none());
        let mut peers = snapshot.clone();
        peers.characters.push(row.clone());
        assert!(DefaultJewelPanel::from_current(&peers, &row, &absent).is_none());
        for book in [
            json!({"FoundSets":1}),
            json!({"FoundSets":"0"}),
            json!({"FoundSets":null}),
            json!({"ActiveRing":{"Set":11}}),
            json!({"ActiveRing":0}),
            json!({"Jars":{"Paid":1}}),
            json!({"UnknownJewelField":1}),
            json!([]),
        ] {
            assert!(
                DefaultJewelPanel::from_current(&snapshot, &row, &document(&row.account_id, book))
                    .is_none()
            );
        }
        for malformed in [
            JourneyDocument {
                revision: 1,
                document: None,
            },
            JourneyDocument {
                revision: 0,
                document: Some(json!({"Festivals":{}})),
            },
            JourneyDocument {
                revision: 1,
                document: Some(json!({"Festivals":null})),
            },
            JourneyDocument {
                revision: 1,
                document: Some(json!({"Festivals":[]})),
            },
        ] {
            assert!(DefaultJewelPanel::from_current(&snapshot, &row, &malformed).is_none());
        }
    }
}
