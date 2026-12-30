//! A127 narrow detached pure source-image comparison only.
//! fd72 GameServer.ElfForest.cs::PublishForestAsync, real original #670
//! run52752105336/job163271373115: paired visibility first display,
//! one owner document initialization and same-day retained readback.
//! No listener, actual selection, ownership, visibility registration, store
//! write, Town156 entry, dungeon, chance spend, claim or reward authority.
use crate::{
    festival::NativeFestivalCatalog,
    journey::{NativeJourneyCatalog, service_day},
    store::{CharacterRecord, JourneyDocument, StoreError},
};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FirstDisplayImage {
    // Merely a proposed exact whole-document image. A later live caller
    // must prove current owner/row/config/day and perform a real CAS.
    Initial(Value),
    SameDay,
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn first_forest(default: &Value, day: i32) -> Value {
    let mut next = default.clone();
    next["Day"] = json!(day);
    next["Chances"] = json!(1);
    next
}

// This is the exact fixture's 24-byte source packet body, not an
// emission instruction or a general forest progress projection.
pub(crate) fn first_body() -> [u8; 24] {
    let mut body = [0; 24];
    body[20..].copy_from_slice(&1_i32.to_le_bytes());
    body
}

pub(crate) fn image(
    saved: &JourneyDocument,
    owner: &str,
    day: i32,
    portal_visible: bool,
    forest_visible: bool,
) -> Result<Option<FirstDisplayImage>, StoreError> {
    if owner.is_empty()
        || day <= 0
        || !portal_visible
        || !forest_visible
        || saved.revision < 0
        || (saved.revision == 0) != saved.document.is_none()
    {
        return Ok(None);
    }
    let default_doc = NativeJourneyCatalog::pinned()?.document(None)?;
    let mut doc = saved
        .document
        .clone()
        .unwrap_or_else(|| default_doc.clone());
    let Some(festivals) = doc
        .as_object_mut()
        .and_then(|fields| fields.insert("Festivals".into(), json!({})))
    else {
        return Ok(None);
    };
    if doc != default_doc {
        return Ok(None);
    }
    let Some(owners) = festivals.as_object() else {
        return Ok(None);
    };
    if owners.keys().any(|key| key != owner) {
        return Ok(None);
    }
    let catalog = NativeFestivalCatalog::pinned()?;
    let default_festival = catalog.normalize_account(None)?;
    let default_forest = default_festival.get("Forest").ok_or_else(invalid)?;
    if default_forest.get("Day") != Some(&json!(-1))
        || default_forest.get("Revision") != Some(&json!(0))
        || default_forest.get("Chances") != Some(&json!(0))
        || default_forest.get("Cleared") != Some(&json!(0))
        || default_forest.get("FirstSent") != Some(&json!(0))
        || default_forest.get("LastRun") != Some(&json!("00000000-0000-0000-0000-000000000000"))
    {
        return Ok(None);
    }
    let mut book = owners
        .get(owner)
        .cloned()
        .unwrap_or_else(|| default_festival.clone());
    let Some(stored) = book
        .as_object_mut()
        .and_then(|fields| fields.insert("Forest".into(), default_forest.clone()))
    else {
        return Ok(None);
    };
    if book != default_festival {
        return Ok(None);
    }
    catalog.require_supported(&book)?;
    let first = first_forest(default_forest, day);
    if stored == first {
        return Ok(Some(FirstDisplayImage::SameDay));
    }
    if stored != *default_forest {
        return Ok(None);
    }
    book["Forest"] = first;
    doc["Festivals"][owner] = book;
    Ok(Some(FirstDisplayImage::Initial(doc)))
}

/// Exact existing same-day source archive support clone only. This is a
/// read-only ordinary selection compatibility check, never a Forest entry,
/// visibility, chance spend or document-write proof. The actual stored
/// Forest and all unrelated fields remain unchanged.
pub(crate) fn exact_reselect_archive(
    row: &CharacterRecord,
    raw: &Value,
    normalized: &Value,
    now: i64,
) -> bool {
    if row.id == 0
        || row.account_id.is_empty()
        || row.slot != 0
        || row.level != 1
        || row.job != 2
        || row
            .state()
            .ok()
            .as_ref()
            .and_then(|state| state.get("grow_type"))
            .and_then(Value::as_u64)
            != Some(1)
        || raw != normalized
    {
        return false;
    }
    let Ok(day) = service_day(now) else {
        return false;
    };
    if day <= 0 {
        return false;
    }
    let Ok(mut expected) = NativeFestivalCatalog::pinned().and_then(|c| c.normalize_account(None))
    else {
        return false;
    };
    let Some(default) = expected.get("Forest") else {
        return false;
    };
    expected["Forest"] = first_forest(default, day);
    raw == &expected
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "pure_fixture_owner";
    const DAY: i32 = 739_981;

    fn absent() -> JourneyDocument {
        JourneyDocument {
            revision: 0,
            document: None,
        }
    }

    #[test]
    fn exact_source_first_image_and_same_day_readback() -> Result<(), StoreError> {
        let Some(FirstDisplayImage::Initial(next)) = image(&absent(), OWNER, DAY, true, true)?
        else {
            return Err(invalid());
        };
        let mut expected = NativeJourneyCatalog::pinned()?.document(None)?;
        let mut owner = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        owner["Forest"]["Day"] = json!(DAY);
        owner["Forest"]["Chances"] = json!(1);
        expected["Festivals"][OWNER] = owner;
        assert_eq!(next, expected);
        let mut default = NativeJourneyCatalog::pinned()?.document(None)?;
        default["Festivals"][OWNER] = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        let existing_default = JourneyDocument {
            revision: 1,
            document: Some(default),
        };
        assert_eq!(
            image(&existing_default, OWNER, DAY, true, true)?,
            Some(FirstDisplayImage::Initial(expected))
        );
        let saved = JourneyDocument {
            revision: 1,
            document: Some(next),
        };
        let before = saved.clone();
        assert_eq!(
            image(&saved, OWNER, DAY, true, true)?,
            Some(FirstDisplayImage::SameDay)
        );
        assert_eq!(image(&saved, OWNER, DAY, true, false)?, None);
        assert_eq!(image(&saved, OWNER, DAY, false, true)?, None);
        assert_eq!(saved, before);
        assert_eq!(&first_body()[..20], &[0; 20]);
        assert_eq!(&first_body()[20..], &1_i32.to_le_bytes());
        Ok(())
    }

    #[test]
    fn exact_visibility_and_unsupported_archives() -> Result<(), StoreError> {
        for (portal, forest) in [(false, false), (true, false), (false, true)] {
            assert_eq!(image(&absent(), OWNER, DAY, portal, forest)?, None);
        }
        assert_eq!(image(&absent(), "", DAY, true, true)?, None);
        assert_eq!(image(&absent(), OWNER, 0, true, true)?, None);
        let Some(FirstDisplayImage::Initial(next)) = image(&absent(), OWNER, DAY, true, true)?
        else {
            return Err(invalid());
        };
        let saved = JourneyDocument {
            revision: 1,
            document: Some(next.clone()),
        };
        assert_eq!(image(&saved, OWNER, DAY + 1, true, true)?, None);
        assert_eq!(image(&saved, OWNER, DAY - 1, true, true)?, None);
        assert_eq!(image(&saved, "other", DAY, true, true)?, None);
        for (key, value) in [
            ("Chances", json!(2)),
            ("Cleared", json!(1)),
            ("Revision", json!(1)),
            ("FirstSent", json!(1)),
            ("LastRun", json!("11111111-1111-1111-1111-111111111111")),
        ] {
            let mut doc = next.clone();
            doc["Festivals"][OWNER]["Forest"][key] = value;
            let saved = JourneyDocument {
                revision: 1,
                document: Some(doc),
            };
            assert_eq!(image(&saved, OWNER, DAY, true, true)?, None);
        }
        let mut doc = next;
        doc["Mails"] = json!([{}]);
        let saved = JourneyDocument {
            revision: 1,
            document: Some(doc),
        };
        assert_eq!(image(&saved, OWNER, DAY, true, true)?, None);
        Ok(())
    }

    #[test]
    fn exact_same_day_selection_archive_only() -> Result<(), StoreError> {
        const NOW: i64 = 1_798_598_400;
        let day = service_day(NOW)?;
        let row = CharacterRecord {
            id: 1,
            account_id: OWNER.to_owned(),
            slot: 0,
            name: "pure".to_owned(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let mut book = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        book["Forest"]["Day"] = json!(day);
        book["Forest"]["Chances"] = json!(1);
        assert!(exact_reselect_archive(&row, &book, &book, NOW));
        let mut wrong = row.clone();
        wrong.job = 9;
        assert!(!exact_reselect_archive(&wrong, &book, &book, NOW));
        assert!(!exact_reselect_archive(&row, &book, &book, NOW + 86400));
        let mut changed = book.clone();
        changed["Forest"]["Chances"] = json!(2);
        assert!(!exact_reselect_archive(&row, &changed, &changed, NOW));
        assert!(!exact_reselect_archive(&row, &book, &changed, NOW));
        Ok(())
    }
}
