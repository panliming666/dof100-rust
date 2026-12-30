//! Source fd72 GameServer.JarWindow.cs: default 615 N2134 owner status only.
//! No purchase JarView, item eligibility, claim or book mutation.
use crate::festival::NativeFestivalCatalog;
use serde_json::Value;

/// Resolve a strictly supported current owner's default source Jars book.
/// The caller must validate the actual current owner and isolated display-only
/// schedule before using the result. An incomplete/invalid/changed unsupported
/// book is never interpreted as a usable or unclaimed purchase opportunity.
pub(crate) fn default_body(
    document: Option<&Value>,
    owner: &str,
    service_day: i32,
) -> Option<[u8; 28]> {
    if owner.is_empty() || service_day < 0 {
        return None;
    }
    let saved = match document {
        Some(document) => match document.as_object()?.get("Festivals") {
            Some(festivals) => festivals.as_object()?.get(owner),
            None => None,
        },
        None => None,
    };
    let catalog = NativeFestivalCatalog::pinned().ok()?;
    let account = catalog.normalize_account(saved).ok()?;
    // Retain the existing native unsupported-field rejection. No adjusted
    // support view, generic event/book dispatch or newly accepted record.
    catalog.require_supported(&account).ok()?;
    let default = catalog.normalize_account(None).ok()?;
    let book = account.get("Jars")?;
    if default.get("Jars") != Some(book) {
        return None;
    }
    let free_day = i32::try_from(book.get("FreeDay")?.as_i64()?).ok()?;
    let paid = i32::try_from(book.get("Paid")?.as_i64()?).ok()?;
    if free_day > service_day || paid != 0 || !book.get("Drawn")?.as_object()?.is_empty() {
        return None;
    }
    // Source JarStatus: with empty Drawn all four masks are zero. FreeDay
    // is the default -1, so the used-free byte is zero on a real service
    // day. Original positive energy thresholds make the Paid=0 mask zero.
    // Reserved bytes and the source i32 paid field retain their layout.
    let mut body = [0; 28];
    body[16] = u8::from(free_day == service_day);
    body[20..24].copy_from_slice(&paid.to_le_bytes());
    Some(body)
}

#[cfg(test)]
mod tests {
    use super::default_body;
    use serde_json::json;

    #[test]
    fn default_jar_shop_body_is_exact_read_only_current_owner_status() {
        let day = 740000;
        assert_eq!(default_body(None, "owner", day), Some([0; 28]));
        for doc in [
            json!({}),
            json!({"Festivals": {}}),
            json!({"Festivals":{"other":{"Jars":{"Paid":1}}}}),
            json!({"Festivals":{"owner":{}}}),
            json!({"Festivals":{"owner":{"Jars":{"FreeDay":-1}}}}),
            json!({"Festivals":{"owner":{"Jars":{"FreeDay":-1,"Paid":0,"Revision":0,"Drawn":{}}}}}),
        ] {
            let before = doc.clone();
            assert_eq!(default_body(Some(&doc), "owner", day), Some([0; 28]));
            assert_eq!(doc, before);
        }
        assert_eq!(default_body(None, "", day), None);
        assert_eq!(default_body(None, "owner", -1), None);
    }

    #[test]
    fn default_jar_shop_body_preserves_unsupported_and_malformed_refusal() {
        let day = 740000;
        for doc in [
            json!([]),
            json!({"Festivals":null}),
            json!({"Festivals":[]}),
            json!({"Festivals":{"owner":null}}),
            json!({"Festivals":{"owner":{"Jars":null}}}),
            json!({"Festivals":{"owner":{"Jars":[]}}}),
            json!({"Festivals":{"owner":{"Jars":{"FreeDay":"-1"}}}}),
            json!({"Festivals":{"owner":{"Jars":{"FreeDay":day}}}}),
            json!({"Festivals":{"owner":{"Jars":{"FreeDay":day+1}}}}),
            json!({"Festivals":{"owner":{"Jars":{"Paid":1}}}}),
            json!({"Festivals":{"owner":{"Jars":{"Paid":-1}}}}),
            json!({"Festivals":{"owner":{"Jars":{"Revision":1}}}}),
            json!({"Festivals":{"owner":{"Jars":{"Drawn":null}}}}),
            json!({"Festivals":{"owner":{"Jars":{"Drawn":{"0":[]}}}}}),
            json!({"Festivals":{"owner":{"Jars":{"unknown":true}}}}),
            json!({"Festivals":{"owner":{"DustCN":{"Prayers":1}}}}),
        ] {
            let before = doc.clone();
            assert_eq!(default_body(Some(&doc), "owner", day), None);
            assert_eq!(doc, before);
        }
    }
}
