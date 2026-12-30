//! A092 detached exact owned free placement planner.
//! Actual original #664 1e8f/run52747883985/job163257130642 and #594;
//! source actual genuine first entry then one free store and fresh V2.
//! This file is unregistered. No live apply, storage call, C4 admission,
//! visitor, product, asset grant or source fixture state import.
//! A later actual current-session wrapper must mint the private first-entry
//! witness after successful own publication and final real deadline checks.
use super::*;
use crate::game::pixel_entry_delivery::dispatch_delivery::VerifiedFirstDispatch;

const REQUEST: [i32; 5] = [601, 1, 20004, 7, 9];

pub(crate) fn exact_free_shop_request(body: &[u8]) -> bool {
    body.len() == REQUEST.len() * 4
        && body
            .chunks_exact(4)
            .zip(REQUEST)
            .all(|(a, b)| a == b.to_le_bytes())
}

fn entered_prior(owner: &str, day: i32) -> Result<Option<JourneyDocument>, StoreError> {
    if owner.is_empty() || day <= 0 {
        return Ok(None);
    }
    Ok(Some(JourneyDocument {
        revision: 1,
        document: Some(with_book(
            mailbox::default_document(),
            owner,
            canonical_book(day, 1)?,
        )?),
    }))
}

/// Source-proven exact placed-only account archive. This comparison is
/// for a future owned archive read-support fence only; raw ownerless
/// town data cannot establish current-role authorization or a write.
pub(crate) fn exact_placed_archive(raw: &Value, day: i32) -> bool {
    if day <= 0 {
        return false;
    }
    let Ok(mut expected) = canonical_book(day, 1) else {
        return false;
    };
    let Some(homes) = expected["Town601"]["Homes"].as_array_mut() else {
        return false;
    };
    if homes.len() != 7 {
        return false;
    }
    homes.push(json!({"Id":20004,"X":7,"Y":9,"Level":1}));
    expected["Town601"]["Version"] = json!(2);
    expected["Pixel"]["Revision"] = json!(2);
    *raw == expected
}

fn put(out: &mut [u8], at: usize, n: i32) {
    out[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
fn coord(out: &mut [u8], at: usize, n: i16) {
    out[at..at + 2].copy_from_slice(&n.to_le_bytes());
}

/// Hypothetical expected source image for a later independently proven
/// genuine owner entry. This is not a persistence candidate or authority.
struct ExpectedFreeShop {
    pub(crate) document_after: Value,
    pub(crate) panel_after: Vec<u8>,
    pub(crate) ack: Vec<u8>,
}

fn expected_source_placement(
    prior: &JourneyDocument,
    owner: &str,
    day: i32,
    body: &[u8],
) -> Result<Option<ExpectedFreeShop>, StoreError> {
    if !exact_free_shop_request(body) || prior.revision <= 0 {
        return Ok(None);
    }
    let Some(canonical) = entered_prior(owner, day)? else {
        return Ok(None);
    };
    if canonical.document != prior.document {
        return Ok(None);
    }
    let Some(mut panel) = projection(prior, owner, day)? else {
        return Ok(None);
    };
    if panel.len() != N1940_LEN {
        return Ok(None);
    }
    let Some(mut doc) = prior.document.clone() else {
        return Ok(None);
    };
    let book = &mut doc["Festivals"][owner];
    // Fixed exact original #594: visual instance20004→script20013, first
    // placement only, source W3/H3, cost0/material count0, Hall1, x7/y9
    // valid source ground and no overlap in this canonical seven-home layout.
    // No coordinate/house/cost or building level variant is accepted.
    if book["Pixel"]["PixelCoins"].as_i64() != Some(500) {
        return Ok(None);
    }
    let town = &mut book["Town601"];
    if town["Version"].as_i64() != Some(1)
        || town["Bag"] != json!({"10":10})
        || town["Roster"] != json!({})
        || town["NextTrip"].as_i64() != Some(0)
    {
        return Ok(None);
    }
    let homes = town["Homes"]
        .as_array_mut()
        .ok_or(StoreError::InvalidRecord)?;
    if homes.len() != 7
        || homes.iter().any(|h| h["Id"].as_i64() == Some(20004))
        || !homes
            .iter()
            .any(|h| h["Id"].as_i64() == Some(29000) && h["Level"].as_i64() == Some(1))
    {
        return Ok(None);
    }
    homes.push(json!({"Id":20004,"X":7,"Y":9,"Level":1}));
    town["Version"] = json!(2);
    // Actual source #594 only increments Pixel.Revision on this initial
    // upgrade-building source event; no fabricated mission completion/fact.
    book["Pixel"]["Revision"] = json!(2);
    if !exact_placed_archive(book, day) {
        return Ok(None);
    }
    // Original N1940 stage2: source display adds one placed structure and
    // the source unlocked displayed hero10007; durable roster remains empty.
    // This is display prediction, not a hero grant or new entitlement.
    put(&mut panel, 0xc, 8);
    let at = 0x10 + 12 * 7;
    put(&mut panel, at, 20004);
    coord(&mut panel, at + 4, 7);
    coord(&mut panel, at + 6, 9);
    panel[at + 8] = 1;
    put(&mut panel, 0xe20, 5);
    let hero = 0xe24 + 80 * 4;
    put(&mut panel, hero, 10007);
    put(&mut panel, hero + 4, 1);
    put(&mut panel, hero + 12, 156);
    put(&mut panel, hero + 32, 1000);
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..1 + body.len()].copy_from_slice(body);
    Ok(Some(ExpectedFreeShop {
        document_after: doc,
        panel_after: panel,
        ack,
    }))
}

/// Read-only recognition of the exact post-placement image, for a future
/// genuine same-owner fresh C4 display. No C4 admission or write authority
/// is minted; arbitrary/foreign/mixed/higher-version books fail closed.
pub(crate) fn reopened_placed_view(
    actual: &JourneyDocument,
    owner: &str,
    day: i32,
) -> Result<Option<Vec<u8>>, StoreError> {
    if actual.revision <= 0 {
        return Ok(None);
    }
    let Some(prior) = entered_prior(owner, day)? else {
        return Ok(None);
    };
    let body = REQUEST
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let Some(expected) = expected_source_placement(&prior, owner, day, &body)? else {
        return Ok(None);
    };
    Ok(
        (actual.document.as_ref() == Some(&expected.document_after))
            .then_some(expected.panel_after),
    )
}

/// Only the existing opaque real first-entry current-ready proof may turn
/// the exact full current source image into an owned document candidate.
/// Store CAS and all owner/day/profile/deadline/publication checks remain
/// the responsibility of the existing verified live transaction wrapper.
/// No source receipt or expected image alone creates this capability.
pub(crate) fn plan_free_shop(
    proof: &VerifiedFirstDispatch,
    body: &[u8],
) -> Result<Option<PixelEntryPlan>, StoreError> {
    if !exact_free_shop_request(body) {
        return Ok(None);
    }
    let owner = proof.owner();
    let physical = proof.snapshot();
    let role = proof.role();
    let expected = proof.document();
    if physical.account.id != owner
        || physical.characters.len() != 1
        || physical.characters[0].id != role
        || physical.characters[0].account_id != owner
        || expected.revision.checked_add(1).is_none()
    {
        return Ok(None);
    }
    let Some(out) = expected_source_placement(expected, owner, proof.day(), body)? else {
        return Ok(None);
    };
    Ok(Some(PixelEntryPlan {
        write: PixelEntryWrite {
            snapshot: physical.clone(),
            expected: expected.clone(),
            next: out.document_after,
        },
        packets: vec![packet(0, 1940, out.panel_after), packet(1, 681, out.ack)],
    }))
}

/// The actual source duplicate fixed-placement refusal. This packet
/// builder does not decide admission or ownership; successful live
/// proving of the exact placed-only image and real owner is mandatory.
pub(crate) fn exact_free_shop_refusal(body: &[u8]) -> Result<EntryPacket, StoreError> {
    if !exact_free_shop_request(body) {
        return Err(invalid());
    }
    let mut ack = vec![0; 47];
    ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    ack[3..23].copy_from_slice(body);
    Ok(packet(1, 681, ack))
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "fixture_expected";
    const DAY: i32 = 740000;
    fn request() -> Vec<u8> {
        REQUEST.into_iter().flat_map(i32::to_le_bytes).collect()
    }
    #[test]
    fn one_source_free_shop_expected_image_only() {
        let prior = entered_prior(OWNER, DAY).unwrap().unwrap();
        let retained = prior.clone();
        let e = expected_source_placement(&prior, OWNER, DAY, &request())
            .unwrap()
            .unwrap();
        assert_eq!(prior, retained);
        let mut reversed = e.document_after.clone();
        let book = &mut reversed["Festivals"][OWNER];
        assert_eq!(book["Town601"]["Version"], 2);
        assert_eq!(
            book["Town601"]["Homes"]
                .as_array_mut()
                .unwrap()
                .pop()
                .unwrap(),
            json!({"Id":20004,"X":7,"Y":9,"Level":1})
        );
        book["Town601"]["Version"] = json!(1);
        assert_eq!(book["Pixel"]["Revision"], 2);
        book["Pixel"]["Revision"] = json!(1);
        assert_eq!(Some(reversed), prior.document);
        assert_eq!(
            i32::from_le_bytes(e.panel_after[0xc..0x10].try_into().unwrap()),
            8
        );
        assert_eq!(
            i32::from_le_bytes(e.panel_after[0xe20..0xe24].try_into().unwrap()),
            5
        );
        assert_eq!(
            i32::from_le_bytes(
                e.panel_after[0xe24 + 80 * 4..0xe24 + 80 * 4 + 4]
                    .try_into()
                    .unwrap()
            ),
            10007
        );
        assert_eq!(e.ack.len(), 45);
        assert_eq!(e.ack[0], 1);
        assert_eq!(&e.ack[1..21], request().as_slice());
        let post = JourneyDocument {
            revision: 2,
            document: Some(e.document_after),
        };
        assert_eq!(
            reopened_placed_view(&post, OWNER, DAY).unwrap(),
            Some(e.panel_after)
        );
        assert!(
            expected_source_placement(&post, OWNER, DAY, &request())
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn other_or_nondefault_source_images_do_not_project() {
        let prior = entered_prior(OWNER, DAY).unwrap().unwrap();
        for request in [
            [601, 1, 20004, 16, 9],
            [601, 1, 20005, 7, 9],
            [601, 4, 20004, 7, 9],
        ] {
            let request = request
                .into_iter()
                .flat_map(i32::to_le_bytes)
                .collect::<Vec<_>>();
            assert!(
                expected_source_placement(&prior, OWNER, DAY, &request)
                    .unwrap()
                    .is_none()
            );
        }
        let e = expected_source_placement(&prior, OWNER, DAY, &request())
            .unwrap()
            .unwrap();
        let post = JourneyDocument {
            revision: 2,
            document: Some(e.document_after),
        };
        assert!(reopened_placed_view(&post, "other", DAY).unwrap().is_none());
        assert!(
            reopened_placed_view(&post, OWNER, DAY + 1)
                .unwrap()
                .is_none()
        );
        for (section, key, value) in [
            ("Town601", "Version", json!(3)),
            ("Town601", "Bag", json!({"10":9,"500":1})),
            ("Pixel", "PixelCoins", json!(501)),
            ("Pixel", "Revision", json!(3)),
        ] {
            let mut invalid = post.clone();
            invalid.document.as_mut().unwrap()["Festivals"][OWNER][section][key] = value;
            assert!(
                reopened_placed_view(&invalid, OWNER, DAY)
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[test]
    fn exact_source_duplicate_placement_packet_only() {
        let ok = request();
        let packet = exact_free_shop_refusal(&ok).unwrap();
        assert_eq!(
            (packet.class, packet.opcode, packet.compressed),
            (1, 681, false)
        );
        assert_eq!(packet.body.len(), 47);
        assert_eq!(&packet.body[..3], &[0, 19, 0]);
        assert_eq!(&packet.body[3..23], ok.as_slice());
        let wrong = [601_i32, 1, 20004, 16, 9]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        assert!(exact_free_shop_refusal(&wrong).is_err());
    }
}
