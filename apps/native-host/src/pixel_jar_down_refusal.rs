//! Detached A099/A101 fixed original own missing-jar/no-trip refusal image.
//! Original actual #693 and #696, source fd72. Pure expected response only:
//! no current-owner authority, writer, draw, injury, recovery, asset or
//! runtime registration. A future caller must prove actual ready/closed or
//! A091 real published first-entry source witness and current before-due.
use crate::{
    mailbox, pixel_entry,
    store::{CharacterRecord, JourneyDocument, StoreError},
    town_entry::EntryPacket,
};

use serde_json::Value;

const JAR: [i32; 5] = [601, 15, 20013, 0, 1];
const DOWN: [i32; 3] = [601, 6, 10000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefusalKind {
    MissingJar,
    NoActiveTrip,
}

fn matches_fields(body: &[u8], fields: &[i32]) -> bool {
    body.len() == fields.len() * 4
        && body
            .chunks_exact(4)
            .zip(fields)
            .all(|(x, v)| x == v.to_le_bytes())
}
pub(crate) fn exact_request(body: &[u8]) -> Option<RefusalKind> {
    if matches_fields(body, &JAR) {
        Some(RefusalKind::MissingJar)
    } else if matches_fields(body, &DOWN) {
        Some(RefusalKind::NoActiveTrip)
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
        // Explicit independently verified original shape on top of the
        // existing whole canonical A091 projection; never treat other
        // valid or invalid gameplay states as rejection authority.
        if version == 1 {
            let town = &book["Town601"];
            let exact = match kind {
                RefusalKind::MissingJar => {
                    book["Pixel"]["PixelCoins"] == 500
                        && town["Homes"].as_array().is_some_and(|homes| {
                            homes.len() == 7 && homes.iter().all(|h| h["Id"] != 20013)
                        })
                }
                RefusalKind::NoActiveTrip => {
                    town["Homes"].as_array().is_some_and(|homes| {
                        homes.iter().any(|h| h["Id"] == 29000 && h["Level"] == 1)
                    }) && town["Roster"].as_object().is_some_and(|r| r.is_empty())
                        && town["NextTrip"] == 0
                }
            };
            if !exact {
                return Ok(None);
            }
        }
        version
    };
    if (active && version != 1) || (!active && !matches!(version, 0 | 1)) {
        return Ok(None);
    }
    // Both fixed original C681 refusals only emit Fail19 echo, no panel,
    // feedback, visitor or item/reward. All padding is original zeros.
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
    fn fixed_missing_jar_and_no_owned_trip_refusal_shapes() -> Result<(), StoreError> {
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
        let jar = packet(&JAR);
        let down = packet(&DOWN);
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
        assert_eq!(exact_request(&jar), Some(RefusalKind::MissingJar));
        assert_eq!(exact_request(&down), Some(RefusalKind::NoActiveTrip));
        for request in [&jar, &down] {
            assert!(refusal_packet(&absent, &row, day, true, request)?.is_none());
            for (saved, active) in [(&absent, false), (&entry, true), (&entry, false)] {
                let original = (*saved).clone();
                let p = refusal_packet(saved, &row, day, active, request)?
                    .ok_or(StoreError::InvalidRecord)?;
                assert!((p.class, p.opcode, p.compressed) == (1, 681, false));
                assert_eq!(&p.body[..3], &[0, 19, 0]);
                assert_eq!(&p.body[3..3 + request.len()], request);
                assert!(p.body[3 + request.len()..].iter().all(|b| *b == 0));
                assert_eq!(p.body.len(), 47);
                assert_eq!(*saved, original);
            }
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
        assert!(exact_request(&packet(&[601, 15, 20013, 0, 10])).is_none());
        assert!(exact_request(&packet(&[601, 6, 10001])).is_none());
        assert!(exact_request(&packet(&[601, 13, 10000, 100])).is_none());
        Ok(())
    }
}
