//! Detached A098 fixed source own missing gear / unearned point refusal.
//! Source #685 actual, fd72; pure expected response only. No authority,
//! state mutation, live registration, writer or publication.
use crate::{
    mailbox, pixel_entry,
    store::{CharacterRecord, JourneyDocument, StoreError},
    town_entry::EntryPacket,
};

use serde_json::Value;

const GEAR: [i32; 5] = [601, 5, 10000, 0, 1000];
const POINT: [i32; 5] = [601, 9, 10000, 0, 1];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefusalKind {
    MissingGear,
    UnearnedPoint,
}

fn matches_fields(body: &[u8], fields: &[i32]) -> bool {
    body.len() == fields.len() * 4
        && body
            .chunks_exact(4)
            .zip(fields)
            .all(|(x, v)| x == v.to_le_bytes())
}
pub(crate) fn exact_request(body: &[u8]) -> Option<RefusalKind> {
    if matches_fields(body, &GEAR) {
        Some(RefusalKind::MissingGear)
    } else if matches_fields(body, &POINT) {
        Some(RefusalKind::UnearnedPoint)
    } else {
        None
    }
}
fn ordinary(row: &CharacterRecord) -> Result<bool, StoreError> {
    Ok(row.id != 0
        && !row.account_id.is_empty()
        && row.slot == 0
        && row.level == 1
        && row.job == 2
        && row.state()?.get("grow_type").and_then(Value::as_u64) == Some(1))
}
/// Pure shape compare. Exact full canonical documentary prior only. This
/// does not establish current active profile, owner or actual packet route.
pub(crate) fn refusal_packet(
    saved: &JourneyDocument,
    row: &CharacterRecord,
    day: i32,
    active: bool,
    body: &[u8],
) -> Result<Option<EntryPacket>, StoreError> {
    let Some(kind) = exact_request(body) else {
        return Ok(None);
    };
    if !ordinary(row)?
        || day <= 0
        || pixel_entry::projection(saved, &row.account_id, day)?.is_none()
    {
        return Ok(None);
    }
    let base = mailbox::default_document();
    let version = if saved.document.as_ref().is_none_or(|v| v == &base) {
        0
    } else {
        let Some(book) = saved
            .document
            .as_ref()
            .and_then(|d| d.get("Festivals"))
            .and_then(|v| v.get(&row.account_id))
        else {
            return Ok(None);
        };
        let Some(version) = book["Town601"]["Version"].as_i64() else {
            return Ok(None);
        };
        version
    };
    // Exact full canonical projection already excludes every held gear,
    // earned point, and mixed/foreign state. Closed actual prior only v0.
    if (active && version != 1) || (!active && (version != 0 || kind != RefusalKind::MissingGear)) {
        return Ok(None);
    }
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
    use crate::festival::NativeFestivalCatalog;
    use serde_json::json;

    fn packet(fields: &[i32]) -> Vec<u8> {
        fields.iter().copied().flat_map(i32::to_le_bytes).collect()
    }
    #[test]
    fn fixed_missing_gear_and_unearned_point_refusal_shapes() -> Result<(), StoreError> {
        // Pure source-shaped expected images only, not actual owner state.
        let row = CharacterRecord {
            id: 1,
            account_id: "pure-refusal-owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let day = 700000;
        let gear = packet(&GEAR);
        let point = packet(&POINT);
        let absent = JourneyDocument {
            revision: 0,
            document: None,
        };
        let mut book = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        book["Town601"]["Version"] = json!(1);
        book["Pixel"]["Day"] = json!(day);
        book["Pixel"]["Revision"] = json!(1);
        book["Pixel"]["LastConnect"] = json!(day);
        book["Pixel"]["PixelBossMask"] = json!(0);
        book["Pixel"]["Today"] = json!({"0":1,"3":0});
        book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        let mut doc = mailbox::default_document();
        doc["Festivals"][row.account_id.as_str()] = book;
        let entry = JourneyDocument {
            revision: 1,
            document: Some(doc),
        };
        assert_eq!(exact_request(&gear), Some(RefusalKind::MissingGear));
        assert_eq!(exact_request(&point), Some(RefusalKind::UnearnedPoint));
        for request in [&gear, &point] {
            assert!(refusal_packet(&absent, &row, day, true, request)?.is_none());
            assert!(refusal_packet(&entry, &row, day, false, request)?.is_none());
            let original = entry.clone();
            let p = refusal_packet(&entry, &row, day, true, request)?
                .ok_or(StoreError::InvalidRecord)?;
            assert!((p.class, p.opcode, p.compressed) == (1, 681, false));
            assert_eq!(&p.body[..3], &[0, 19, 0]);
            assert_eq!(&p.body[3..23], request);
            assert!(p.body[23..].iter().all(|b| *b == 0));
            assert_eq!(p.body.len(), 47);
            assert_eq!(entry, original);
            let mut repeat = entry.clone();
            repeat.document.as_mut().unwrap()["Festivals"][row.account_id.as_str()]["Town601"]["Version"] =
                json!(2);
            assert!(refusal_packet(&repeat, &row, day, true, request)?.is_none());
            assert!(refusal_packet(&entry, &row, day + 1, true, request)?.is_none());
            let mut wrong = row.clone();
            wrong.account_id = "other".into();
            assert!(refusal_packet(&entry, &wrong, day, true, request)?.is_none());
            let mut mixed = entry.clone();
            mixed.document.as_mut().unwrap()["Festivals"][row.account_id.as_str()]["Pixel"]["PixelCoins"] =
                json!(1000);
            assert!(refusal_packet(&mixed, &row, day, true, request)?.is_none());
            assert!(
                refusal_packet(&entry, &row, day, true, &request[..request.len() - 1])?.is_none()
            );
        }
        let closed =
            refusal_packet(&absent, &row, day, false, &gear)?.ok_or(StoreError::InvalidRecord)?;
        assert!((closed.class, closed.opcode, closed.compressed) == (1, 681, false));
        assert_eq!(&closed.body[..3], &[0, 19, 0]);
        assert_eq!(&closed.body[3..23], &gear);
        assert!(closed.body[23..].iter().all(|b| *b == 0));
        assert_eq!(closed.body.len(), 47);
        assert!(refusal_packet(&absent, &row, day, false, &point)?.is_none());
        assert!(exact_request(&packet(&[601, 5, 10000, 1, 1000])).is_none());
        assert!(exact_request(&packet(&[601, 9, 10000, 0, 2])).is_none());
        Ok(())
    }
}
