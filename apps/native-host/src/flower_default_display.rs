//! A055 exact default-only source fd72 Flower attendance N1198.
//! Read-only projection; no event admission or task, claim, reward,
//! currency, mail, or persisted FlowerTasks03.At(day).
use crate::{
    festival::NativeFestivalCatalog,
    flower_panel::{self, FlowerPanelContext, StoredFlowerProgress},
};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum FlowerDefaultProfile {
    #[default]
    Unsupported,
    Closed,
    Active,
}
impl FlowerDefaultProfile {
    pub(crate) fn from_snapshot(raw: &crate::activity_control::ActivitySnapshot) -> Self {
        let Some(entry) = raw.events.iter().find(|e| e.id == 2370) else {
            return Self::Unsupported;
        };
        if entry.start_utc.is_some()
            || entry.end_utc.is_some()
            || !raw.events.iter().any(|e| e.id == 2403 && !e.enabled)
            || raw.events.iter().any(|e| e.enabled && e.id != 2370)
        {
            return Self::Unsupported;
        }
        match (raw.master_enabled, entry.enabled) {
            (false, false) => Self::Closed,
            (true, true) => Self::Active,
            _ => Self::Unsupported,
        }
    }
}

/// Project only existing fixed default Flower fields in an actual indexed
/// current owner's read-only Festival projection, with the real service day.
/// The caller separately proves selected owner and current closed-to-ready
/// lifecycle. A partial or nondefault stored Flower book is not authority.
pub(crate) fn default_body(
    document: Option<&Value>,
    owner: &str,
    character: u16,
    service_day: i32,
) -> Option<[u8; 37]> {
    if owner.is_empty() || character == 0 || service_day <= 0 {
        return None;
    }
    let saved = match document {
        Some(document) => match document.as_object()?.get("Festivals") {
            Some(festivals) => {
                let values = festivals.as_object()?;
                if !values.is_empty() && (values.len() != 1 || !values.contains_key(owner)) {
                    return None;
                }
                values.get(owner)
            }
            None => return None,
        },
        None => None,
    };
    let catalog = NativeFestivalCatalog::pinned().ok()?;
    let account = catalog.normalize_account(saved).ok()?;
    catalog.require_supported(&account).ok()?;
    let default = catalog.normalize_account(None).ok()?;
    for key in ["FlowerDay", "FlowerCount", "Flower03"] {
        if account.get(key)? != default.get(key)? {
            return None;
        }
    }
    let progress = StoredFlowerProgress::read_normalized(&account).ok()?;
    if progress != StoredFlowerProgress::default() {
        return None;
    }
    let id = u64::from(character);
    let body = flower_panel::observe(
        FlowerPanelContext {
            current_player: true,
            selected_owner: id,
            session_owner: id,
            owner_document: id,
            visible_together: true,
            mysql_path: true,
            day: service_day,
        },
        &progress,
    )?
    .display_body();
    // Original actual Lv1 canonical default body and no level>=17 hint.
    let mut expected = [0_u8; 37];
    expected[..4].copy_from_slice(&2370_i32.to_le_bytes());
    (body == expected).then_some(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_own_default_flowers_exact_37_bytes() {
        let mut expected = [0u8; 37];
        expected[..4].copy_from_slice(&2370_i32.to_le_bytes());
        let day = 739_979;
        let actual = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        for document in [
            None,
            Some(json!({"Festivals": {}})),
            Some(json!({"Festivals": {"owner": actual}})),
        ] {
            assert_eq!(
                default_body(document.as_ref(), "owner", 1, day),
                Some(expected)
            );
        }
    }

    #[test]
    fn unsupported_owner_progress_and_day_are_not_default() {
        let day = 739_979;
        for document in [
            json!({"Festivals":{"other":{}}}),
            json!({"Festivals":{"owner":null}}),
            json!({"Festivals":{"owner":{"FlowerCount":1}}}),
            json!({"Festivals":{"owner":{"Flower03":{"Proper":1}}}}),
            json!({"Festivals":{"owner":{"FlowerDay":day}}}),
            json!({"Festivals":{"owner":{"Flower03":{"DailyRecipient":1}}}}),
            json!({"Festivals":{"owner":{"Flower03":{"BouquetRecipients":[1,0,0,0]}}}}),
            json!({"Festivals":{"owner":{"Flower03":{"Paid":0}}}}),
            json!({"Festivals":{"owner":{},"other":{}}}),
            json!({}),
        ] {
            assert_eq!(default_body(Some(&document), "owner", 1, day), None);
        }
        assert_eq!(default_body(None, "", 1, day), None);
        assert_eq!(default_body(None, "owner", 0, day), None);
        assert_eq!(default_body(None, "owner", 1, 0), None);
    }
}
