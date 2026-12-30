//! Detached A092 exact source free shop expected image and read-only
//! reopened display. Actual original #594 head 88a703ea5aa7f7066f561bbdbc0c48748dd224a7,
//! run52697020910/
//! job163087157027: one valid placement and later separate product.
//! This predicts only exact source placement and held-product images. No writer,
//! source import, session proof, entitlement, actual mutation, reward or route.
//! Future positive use requires newly validated real current-owner proof.
use crate::{
    festival::NativeFestivalCatalog,
    mailbox, pixel_entry,
    store::{JourneyDocument, StoreError},
};
use serde_json::{Value, json};

const REQUEST: [i32; 5] = [601, 1, 20004, 7, 9];

fn body_matches(body: &[u8]) -> bool {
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
    let mut book = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    book["Town601"]["Version"] = json!(1);
    book["Pixel"]["Day"] = json!(day);
    book["Pixel"]["Revision"] = json!(1);
    book["Pixel"]["LastConnect"] = json!(day);
    book["Pixel"]["PixelBossMask"] = json!(0);
    book["Pixel"]["Today"] = json!({"0":1,"3":0});
    book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
    let mut doc = mailbox::default_document();
    doc["Festivals"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(owner.to_owned(), book);
    Ok(Some(JourneyDocument {
        revision: 1,
        document: Some(doc),
    }))
}

fn put(out: &mut [u8], at: usize, n: i32) {
    out[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
fn coord(out: &mut [u8], at: usize, n: i16) {
    out[at..at + 2].copy_from_slice(&n.to_le_bytes());
}

/// Hypothetical expected source image for a later independently proven
/// genuine owner entry. This is not a persistence candidate or authority.
pub(crate) struct ExpectedFreeShop {
    pub(crate) document_after: Value,
    pub(crate) panel_after: Vec<u8>,
    pub(crate) ack: Vec<u8>,
}

pub(crate) fn expected_source_placement(
    prior: &JourneyDocument,
    owner: &str,
    day: i32,
    body: &[u8],
) -> Result<Option<ExpectedFreeShop>, StoreError> {
    if !body_matches(body) || prior.revision <= 0 {
        return Ok(None);
    }
    let Some(canonical) = entered_prior(owner, day)? else {
        return Ok(None);
    };
    if canonical.document != prior.document {
        return Ok(None);
    }
    let Some(mut panel) = pixel_entry::projection(prior, owner, day)? else {
        return Ok(None);
    };
    if panel.len() != pixel_entry::N1940_LEN {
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
    let mut exact_ack = [0; 45];
    exact_ack[0] = 1;
    exact_ack[1..1 + body.len()].copy_from_slice(&body);
    Ok((actual.document.as_ref() == Some(&expected.document_after)
        && expected.ack.as_slice() == exact_ack)
        .then_some(expected.panel_after))
}

/// A093 #594 pure predicted image for the single source recipe, only
/// after a later independently proven genuine current-owner free placement.
/// This is not a writer, runtime admission, a material charge or a grant.
pub(crate) struct ExpectedHeldProduct {
    pub(crate) document_after: Value,
    pub(crate) panel_after: Vec<u8>,
    pub(crate) ack: Vec<u8>,
}

const PRODUCT_REQUEST: [i32; 4] = [601, 11, 500, 1];

pub(crate) fn product_body_matches(body: &[u8]) -> bool {
    body.len() == PRODUCT_REQUEST.len() * 4
        && body
            .chunks_exact(4)
            .zip(PRODUCT_REQUEST)
            .all(|(a, b)| a == b.to_le_bytes())
}

pub(crate) fn insufficient_product_request(body: &[u8]) -> bool {
    body.len() == 16
        && body
            .chunks_exact(4)
            .zip([601i32, 11, 500, 10])
            .all(|(a, b)| a == b.to_le_bytes())
}

// For existing normalized-current archive compatibility only. Not a
// selected actor or session capability: compare the exact canonical
// source book, without relying on retained owner identity from JSON.
pub(crate) fn exact_product_archive(raw: &Value, day: i32) -> bool {
    let owner = "model_expected";
    let Ok(Some(prior)) = entered_prior(owner, day) else {
        return false;
    };
    let placement = REQUEST
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let Ok(Some(placed)) = expected_source_placement(&prior, owner, day, &placement) else {
        return false;
    };
    let placed = JourneyDocument {
        revision: 2,
        document: Some(placed.document_after),
    };
    let request = PRODUCT_REQUEST
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let Ok(Some(expected)) = expected_source_product(&placed, owner, day, &request) else {
        return false;
    };
    expected.document_after["Festivals"][owner] == *raw
}

pub(crate) fn expected_source_product(
    prior: &JourneyDocument,
    owner: &str,
    day: i32,
    body: &[u8],
) -> Result<Option<ExpectedHeldProduct>, StoreError> {
    if !product_body_matches(body) {
        return Ok(None);
    }
    // This recognizes the whole exact predicted placed-only image; it
    // cannot establish that a real authenticated current owner placed it.
    let Some(mut panel) = reopened_placed_view(prior, owner, day)? else {
        return Ok(None);
    };
    let Some(mut doc) = prior.document.clone() else {
        return Ok(None);
    };
    let book = &mut doc["Festivals"][owner];
    let town = &mut book["Town601"];
    if town["Version"].as_i64() != Some(2)
        || town["Bag"] != json!({"10":10})
        || !town["Homes"].as_array().is_some_and(|homes| {
            homes
                .iter()
                .any(|h| h == &json!({"Id":20004,"X":7,"Y":9,"Level":1}))
        })
    {
        return Ok(None);
    }
    // Actual original #594 source: recipe500 requires the genuine placed
    // script20013 level1, cost material10 x1. Only this fixed prediction.
    town["Version"] = json!(3);
    town["Bag"] = json!({"10":9,"500":1});
    book["Pixel"]["Revision"] = json!(3);
    book["Pixel"]["Today"]["2"] = json!(1);
    for key in ["6", "7", "8"] {
        book["Pixel"]["Total"][key] = json!(1);
    }
    // Exact original source stage3 display from the previously verified
    // source fixture; owned stock count and source production facts only.
    put(&mut panel, 0x1324, 2);
    put(&mut panel, 0x132c, 9);
    put(&mut panel, 0x1330, 500);
    put(&mut panel, 0x1334, 1);
    put(&mut panel, 0x343c + 8 * 2, 1);
    for i in 6..=8 {
        put(&mut panel, 0x345c + 8 * i, 1);
    }
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..1 + body.len()].copy_from_slice(body);
    Ok(Some(ExpectedHeldProduct {
        document_after: doc,
        panel_after: panel,
        ack,
    }))
}

/// Predicts the exact source Version3 display for a future independently
/// authenticated current owner; this does not establish selection authority.
pub(crate) fn reopened_product_view(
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
    let placement = REQUEST
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let Some(placed) = expected_source_placement(&prior, owner, day, &placement)? else {
        return Ok(None);
    };
    let placed = JourneyDocument {
        revision: 2,
        document: Some(placed.document_after),
    };
    let body = PRODUCT_REQUEST
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let Some(expected) = expected_source_product(&placed, owner, day, &body)? else {
        return Ok(None);
    };
    Ok(
        (actual.document.as_ref() == Some(&expected.document_after))
            .then_some(expected.panel_after),
    )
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
    fn held_recipe_expected_image_does_not_write_or_mint_authority() {
        let entered = entered_prior(OWNER, DAY).unwrap().unwrap();
        let placement = expected_source_placement(&entered, OWNER, DAY, &request())
            .unwrap()
            .unwrap();
        let placed = JourneyDocument {
            revision: 2,
            document: Some(placement.document_after),
        };
        let request = PRODUCT_REQUEST
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let retained = placed.clone();
        let e = expected_source_product(&placed, OWNER, DAY, &request)
            .unwrap()
            .unwrap();
        assert_eq!(placed, retained);
        let mut reversed = e.document_after.clone();
        let book = &mut reversed["Festivals"][OWNER];
        assert_eq!(book["Town601"]["Version"], 3);
        assert_eq!(book["Town601"]["Bag"], json!({"10":9,"500":1}));
        assert_eq!(book["Pixel"]["Revision"], 3);
        assert_eq!(book["Pixel"]["Today"]["2"], 1);
        assert_eq!(book["Pixel"]["PixelCoins"], 500);
        book["Town601"]["Version"] = json!(2);
        book["Town601"]["Bag"] = json!({"10":10});
        book["Pixel"]["Revision"] = json!(2);
        book["Pixel"]["Today"].as_object_mut().unwrap().remove("2");
        for key in ["6", "7", "8"] {
            assert_eq!(
                book["Pixel"]["Total"].as_object_mut().unwrap().remove(key),
                Some(json!(1))
            );
        }
        assert_eq!(Some(reversed), placed.document);
        assert_eq!(&e.ack[1..17], request.as_slice());
        assert_eq!(e.ack.len(), 45);
        let post = JourneyDocument {
            revision: 3,
            document: Some(e.document_after),
        };
        assert_eq!(
            reopened_product_view(&post, OWNER, DAY).unwrap(),
            Some(e.panel_after)
        );
        assert!(
            reopened_product_view(&post, "other", DAY)
                .unwrap()
                .is_none()
        );
        assert!(
            reopened_product_view(&post, OWNER, DAY + 1)
                .unwrap()
                .is_none()
        );
        assert!(
            expected_source_product(&post, OWNER, DAY, &request)
                .unwrap()
                .is_none()
        );
        assert!(
            expected_source_product(&entered, OWNER, DAY, &request)
                .unwrap()
                .is_none()
        );
        let wrong = [601_i32, 11, 500, 10]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        assert!(
            expected_source_product(&placed, OWNER, DAY, &wrong)
                .unwrap()
                .is_none()
        );
        let mut malformed = placed.clone();
        malformed.document.as_mut().unwrap()["Festivals"][OWNER]["Town601"]["Bag"] =
            json!({"10":9});
        assert!(
            expected_source_product(&malformed, OWNER, DAY, &request)
                .unwrap()
                .is_none()
        );
    }
}
