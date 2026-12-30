//! Detached A092/A093 read-only refusal projection. Only the exact source
//! occupied church footprint and missing recipe shop on a genuine entered
//! default Version1 archive. No placement, production, inventory, reward,
//! eligibility or new live route.
use crate::{
    pixel_entry,
    store::{JourneyDocument, StoreError},
    town_entry::EntryPacket,
};

const OCCUPIED: [i32; 5] = [601, 1, 20004, 16, 9];
const MISSING: [i32; 4] = [601, 11, 500, 1];

fn exact_fields(body: &[u8], fields: &[i32]) -> bool {
    body.len() == fields.len() * 4
        && body
            .chunks_exact(4)
            .zip(fields)
            .all(|(raw, expected)| raw == expected.to_le_bytes())
}

pub(crate) fn exact_request(body: &[u8]) -> bool {
    exact_fields(body, &OCCUPIED) || exact_fields(body, &MISSING)
}

/// Full current own canonical archive only, not an authorization proof.
/// Existing A091 projection requires the exact complete document envelope,
/// excluding another owner, nondefault history, or a source imported body.
pub(crate) fn default_entered_view(
    document: &JourneyDocument,
    owner: &str,
    day: i32,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some(book) = document
        .document
        .as_ref()
        .and_then(|d| d.get("Festivals"))
        .and_then(|fs| fs.get(owner))
    else {
        return Ok(None);
    };
    if book["Town601"]["Version"].as_i64() != Some(1)
        || !pixel_entry::exact_entered_archive(book, day)
    {
        return Ok(None);
    }
    let Some(homes) = book["Town601"]["Homes"].as_array() else {
        return Ok(None);
    };
    let church = homes
        .iter()
        .filter(|h| h["Id"].as_i64() == Some(29001))
        .collect::<Vec<_>>();
    if church.len() != 1
        || church[0]["X"].as_i64() != Some(16)
        || church[0]["Y"].as_i64() != Some(9)
        || church[0]["Level"].as_i64() != Some(1)
        || homes.len() != 7
        || homes.iter().any(|h| h["Id"].as_i64() == Some(20004))
        || book["Town601"]["Bag"] != serde_json::json!({"10":10})
    {
        return Ok(None);
    }
    pixel_entry::projection(document, owner, day)
}

pub(crate) fn refused(
    body: &[u8],
    document: &JourneyDocument,
    owner: &str,
    day: i32,
) -> Result<Option<EntryPacket>, StoreError> {
    if !exact_request(body) || default_entered_view(document, owner, day)?.is_none() {
        return Ok(None);
    }
    // Source ReplyActivity03Async: rejected C681 47 bytes, Fail19 followed
    // by exact original request echo. No N1940 or other output.
    let mut ack = vec![0; 47];
    ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    ack[3..3 + body.len()].copy_from_slice(body);
    Ok(Some(EntryPacket {
        class: 1,
        opcode: 681,
        body: ack,
        compressed: false,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{festival::NativeFestivalCatalog, mailbox};
    use serde_json::{Value, json};
    const DAY: i32 = 740000;
    const OWNER: &str = "fixture_a092";
    fn body(fields: &[i32]) -> Vec<u8> {
        fields.iter().flat_map(|v| v.to_le_bytes()).collect()
    }
    fn fixture() -> JourneyDocument {
        let mut book = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        book["Town601"]["Version"] = json!(1);
        book["Pixel"]["Day"] = json!(DAY);
        book["Pixel"]["Revision"] = json!(1);
        book["Pixel"]["LastConnect"] = json!(DAY);
        book["Pixel"]["PixelBossMask"] = json!(0);
        book["Pixel"]["Today"] = json!({"0":1,"3":0});
        book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        let mut doc = mailbox::default_document();
        doc["Festivals"]
            .as_object_mut()
            .unwrap()
            .insert(OWNER.to_owned(), book);
        JourneyDocument {
            revision: 1,
            document: Some(doc),
        }
    }
    #[test]
    fn exact_default_refusals_are_read_only() {
        let original = fixture();
        assert!(
            default_entered_view(&original, OWNER, DAY)
                .unwrap()
                .is_some()
        );
        for fields in [&OCCUPIED[..], &MISSING[..]] {
            let request = body(fields);
            let p = refused(&request, &original, OWNER, DAY).unwrap().unwrap();
            assert_eq!((p.class, p.opcode, p.compressed), (1, 681, false));
            let mut expected = vec![0; 47];
            expected[1..3].copy_from_slice(&19u16.to_le_bytes());
            expected[3..3 + request.len()].copy_from_slice(&request);
            assert_eq!(p.body, expected);
        }
        assert_eq!(original, fixture());
    }
    #[test]
    fn other_request_or_archive_fails_closed() {
        let original = fixture();
        for bad in [
            body(&[601, 1, 20004, 7, 9]),
            body(&[601, 1, 20005, 16, 9]),
            body(&[601, 11, 500, 2]),
            body(&[601, 11, 501, 1]),
            body(&[601, 14, 1]),
            vec![],
        ] {
            assert!(refused(&bad, &original, OWNER, DAY).unwrap().is_none());
        }
        let request = body(&MISSING);
        assert!(
            refused(&request, &original, "other", DAY)
                .unwrap()
                .is_none()
        );
        assert!(
            refused(&request, &original, OWNER, DAY + 1)
                .unwrap()
                .is_none()
        );
        let changes: [(&str, &str, Value); 3] = [
            ("Town601", "Version", json!(2)),
            ("Town601", "Bag", json!({"10":9,"500":1})),
            ("Pixel", "Revision", json!(2)),
        ];
        for (section, key, value) in changes {
            let mut bad = original.clone();
            bad.document.as_mut().unwrap()["Festivals"][OWNER][section][key] = value;
            assert!(refused(&request, &bad, OWNER, DAY).unwrap().is_none());
        }
        let mut extra = original.clone();
        extra.document.as_mut().unwrap()["Festivals"]["unrelated"] = json!({});
        assert!(refused(&request, &extra, OWNER, DAY).unwrap().is_none());
    }
}
