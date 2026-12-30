//! A100 detached exact source decoration image/shape model, not registered.
//! Fixed fd72 #609 same-session and #651 actual source interrupted recovery.
//! Detached source shape + future private opaque current-owner plan only.
//! No shared registration; both native actual scenarios still required.
use super::{N1940_LEN, canonical_book, coord, panel, put, with_book};
use crate::{
    game::pixel_entry_delivery::decoration_delivery::VerifiedDecoration, mailbox,
    store::StoreError, town_entry::EntryPacket,
};
use serde_json::{Value, json};

const ID: i32 = 23100;
const X: i32 = 7;
const Y: i32 = 9;
const TOOL: i32 = 20016;
const EVENT: i32 = 601;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Stage {
    Initial,
    Placed,
    Removed,
}

fn version(stage: Stage) -> i64 {
    match stage {
        Stage::Initial => 1,
        Stage::Placed => 2,
        Stage::Removed => 3,
    }
}

pub(crate) fn exact_image(day: i32, stage: Stage) -> Result<Value, StoreError> {
    // Canonical source-defined original defaults, not a runtime owner or
    // authority. The verified stage only changes the fixed source fields.
    let mut book = canonical_book(day, version(stage))?;
    let homes = book["Town601"]["Homes"]
        .as_array_mut()
        .ok_or(StoreError::InvalidRecord)?;
    if homes.len() != 7 || homes.iter().any(|h| h["Id"] == ID) {
        return Err(StoreError::InvalidRecord);
    }
    if stage == Stage::Placed {
        homes.push(json!({"Id": ID, "X": X, "Y": Y, "Level": 1}));
    }
    if book["Pixel"]["PixelCoins"] != 500 {
        return Err(StoreError::InvalidRecord);
    }
    if stage != Stage::Initial {
        book["Pixel"]["PixelCoins"] = json!(0);
    }
    Ok(book)
}

// Shape-only observation of the existing complete own document. No role,
// time/profile/packet proof or save; cannot establish placement authority.
pub(crate) fn observe_exact_image(
    raw: &Value,
    owner: &str,
    day: i32,
) -> Result<Option<Stage>, StoreError> {
    if owner.is_empty() || day <= 0 {
        return Ok(None);
    }
    let base = mailbox::default_document();
    for stage in [Stage::Initial, Stage::Placed, Stage::Removed] {
        let image = with_book(base.clone(), owner, exact_image(day, stage)?)?;
        if raw == &image {
            return Ok(Some(stage));
        }
    }
    Ok(None)
}

// This is only a pure source comparison, not a C4 registration or output
// authorization. Existing generic canonical panel remains unchanged.
pub(crate) fn expected_panel(day: i32, stage: Stage) -> Result<Vec<u8>, StoreError> {
    let mut body = panel(&canonical_book(day, 1)?)?;
    if body.len() != N1940_LEN {
        return Err(StoreError::InvalidRecord);
    }
    if stage != Stage::Initial {
        put(&mut body, 8, 0);
    }
    if stage == Stage::Placed {
        put(&mut body, 0xc, 8);
        let at = 0x10 + 12 * 7;
        put(&mut body, at, ID);
        coord(&mut body, at + 4, X as i16);
        coord(&mut body, at + 6, Y as i16);
        body[at + 8] = 1;
    }
    Ok(body)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Expected {
    Next(Stage),
    Refused,
}

// Structural C4 support clone only: source actual #609 removed and #651
// interrupted placed archive. No new placement/removal authority.
pub(crate) fn exact_reselect_image(raw: &Value, day: i32) -> bool {
    [Stage::Placed, Stage::Removed]
        .into_iter()
        .any(|stage| exact_image(day, stage).is_ok_and(|expected| &expected == raw))
}

fn wire_is(request: &[u8], fields: &[i32]) -> bool {
    request.len() == fields.len() * 4
        && request
            .chunks_exact(4)
            .zip(fields)
            .all(|(chunk, field)| chunk == field.to_le_bytes())
}

pub(crate) fn exact_request(request: &[u8]) -> bool {
    wire_is(request, &[EVENT, 1, ID, X, Y])
        || wire_is(request, &[EVENT, 3, ID, TOOL, X, Y])
        || wire_is(request, &[EVENT, 3, ID, TOOL, X + 1, Y])
}

// Only five source-observed transitions/refusals. No general build, deletion,
// coordinates, item, currency or generic request matching. Unknown means no
// modeled source result, not a fabricated error or a request permission.
pub(crate) fn expected_step(stage: Stage, request: &[u8]) -> Option<Expected> {
    let place = wire_is(request, &[EVENT, 1, ID, X, Y]);
    let remove = wire_is(request, &[EVENT, 3, ID, TOOL, X, Y]);
    let wrong = wire_is(request, &[EVENT, 3, ID, TOOL, X + 1, Y]);
    match stage {
        Stage::Initial if place => Some(Expected::Next(Stage::Placed)),
        Stage::Placed if place || wrong => Some(Expected::Refused),
        Stage::Placed if remove => Some(Expected::Next(Stage::Removed)),
        Stage::Removed if remove => Some(Expected::Refused),
        _ => None,
    }
}

pub(crate) fn expected_ack(stage: Stage, request: &[u8]) -> Option<Vec<u8>> {
    let success = matches!(expected_step(stage, request)?, Expected::Next(_));
    let mut body = vec![0; if success { 45 } else { 47 }];
    let at = if success {
        body[0] = 1;
        1
    } else {
        body[1..3].copy_from_slice(&19u16.to_le_bytes());
        3
    };
    body[at..at + request.len()].copy_from_slice(request);
    Some(body)
}

pub(crate) enum Plan {
    Refused(EntryPacket),
    Save {
        write: Box<super::PixelEntryWrite>,
        next: Stage,
        packets: Vec<EntryPacket>,
    },
}

// The only save-producing adapter. The pure image is never sufficient;
// current authenticated publication/physical proof is private to game.
// Uses the existing opaque same-owner Pixel document CAS, not a new store.
pub(crate) fn plan_current(
    proof: &VerifiedDecoration,
    request: &[u8],
) -> Result<Option<Plan>, StoreError> {
    let snapshot = proof.snapshot();
    let expected = proof.document();
    let owner = proof.owner();
    let Some(raw) = expected.document.as_ref() else {
        return Ok(None);
    };
    if expected.revision <= 0
        || snapshot.account.id != owner
        || snapshot.characters.len() != 1
        || snapshot.characters[0].account_id != owner
        || snapshot.characters[0].id != proof.role()
        || observe_exact_image(raw, owner, proof.day())? != Some(proof.stage())
    {
        return Ok(None);
    }
    let Some(outcome) = expected_step(proof.stage(), request) else {
        return Ok(None);
    };
    if !proof.permits(outcome) {
        return Ok(None);
    }
    let Some(ack) = expected_ack(proof.stage(), request) else {
        return Ok(None);
    };
    let ack = super::packet(1, 681, ack);
    match outcome {
        Expected::Refused => Ok(Some(Plan::Refused(ack))),
        Expected::Next(next) => {
            let document = with_book(
                mailbox::default_document(),
                owner,
                exact_image(proof.day(), next)?,
            )?;
            let packets = vec![
                super::packet(0, 1940, expected_panel(proof.day(), next)?),
                ack,
            ];
            Ok(Some(Plan::Save {
                write: Box::new(super::PixelEntryWrite {
                    snapshot: snapshot.clone(),
                    expected: expected.clone(),
                    next: document,
                }),
                next,
                packets,
            }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DAY: i32 = 739_900; // Synthetic pure image only, never a live clock.
    fn request(fields: &[i32]) -> Vec<u8> {
        fields.iter().copied().flat_map(i32::to_le_bytes).collect()
    }

    #[test]
    fn exact_only_paid_place_and_no_refund_images() -> Result<(), StoreError> {
        let a = exact_image(DAY, Stage::Initial)?;
        let b = exact_image(DAY, Stage::Placed)?;
        let c = exact_image(DAY, Stage::Removed)?;
        let mut expected = a.clone();
        expected["Town601"]["Version"] = json!(2);
        expected["Town601"]["Homes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"Id":23100,"X":7,"Y":9,"Level":1}));
        expected["Pixel"]["PixelCoins"] = json!(0);
        assert_eq!(b, expected);
        expected["Town601"]["Version"] = json!(3);
        expected["Town601"]["Homes"].as_array_mut().unwrap().pop();
        assert_eq!(c, expected);
        let placed = expected_panel(DAY, Stage::Placed)?;
        let removed = expected_panel(DAY, Stage::Removed)?;
        let mut expected = expected_panel(DAY, Stage::Initial)?;
        expected[8..12].copy_from_slice(&0i32.to_le_bytes());
        assert_eq!(removed, expected);
        expected[12..16].copy_from_slice(&8i32.to_le_bytes());
        let at = 0x10 + 12 * 7;
        expected[at..at + 4].copy_from_slice(&23100i32.to_le_bytes());
        expected[at + 4..at + 6].copy_from_slice(&7i16.to_le_bytes());
        expected[at + 6..at + 8].copy_from_slice(&9i16.to_le_bytes());
        expected[at + 8] = 1;
        assert_eq!(placed, expected);
        Ok(())
    }

    #[test]
    fn exact_complete_owner_image_denies_near_legacy_and_foreign() -> Result<(), StoreError> {
        let owner = "pure-fixture";
        for stage in [Stage::Initial, Stage::Placed, Stage::Removed] {
            let image = exact_image(DAY, stage)?;
            assert_eq!(exact_reselect_image(&image, DAY), stage != Stage::Initial);
            assert!(!exact_reselect_image(&image, DAY + 1));
            let full = with_book(mailbox::default_document(), owner, image)?;
            assert_eq!(observe_exact_image(&full, owner, DAY)?, Some(stage));
            assert_eq!(observe_exact_image(&full, "different", DAY)?, None);
            assert_eq!(observe_exact_image(&full, owner, DAY + 1)?, None);
            for (field, value) in [
                ("Version", json!(4)),
                ("NextTrip", json!(1)),
                ("Roster", json!({"10000":{}})),
            ] {
                let mut bad = full.clone();
                bad["Festivals"][owner]["Town601"][field] = value;
                assert_eq!(observe_exact_image(&bad, owner, DAY)?, None);
            }
            let mut bad = full.clone();
            bad["Festivals"][owner]["Pixel"]["PixelCoins"] = json!(99);
            assert_eq!(observe_exact_image(&bad, owner, DAY)?, None);
            let mut bad = full.clone();
            bad["Festivals"]["different"] = json!({});
            assert_eq!(observe_exact_image(&bad, owner, DAY)?, None);
            let mut bad = full.clone();
            bad["Mails"] = json!([{}]);
            assert_eq!(observe_exact_image(&bad, owner, DAY)?, None);
        }
        Ok(())
    }

    #[test]
    fn exact_source_five_action_outcomes_only() {
        let place = request(&[601, 1, 23100, 7, 9]);
        let remove = request(&[601, 3, 23100, 20016, 7, 9]);
        let wrong = request(&[601, 3, 23100, 20016, 8, 9]);
        for (stage, request, outcome) in [
            (Stage::Initial, &place, Expected::Next(Stage::Placed)),
            (Stage::Placed, &place, Expected::Refused),
            (Stage::Placed, &wrong, Expected::Refused),
            (Stage::Placed, &remove, Expected::Next(Stage::Removed)),
            (Stage::Removed, &remove, Expected::Refused),
        ] {
            assert!(exact_request(request));
            assert_eq!(expected_step(stage, request), Some(outcome));
            let ack = expected_ack(stage, request).unwrap();
            if matches!(outcome, Expected::Next(_)) {
                assert_eq!(ack.len(), 45);
                assert_eq!(ack[0], 1);
                assert_eq!(&ack[1..1 + request.len()], request);
            } else {
                assert_eq!(ack.len(), 47);
                assert_eq!(&ack[..3], &[0, 19, 0]);
                assert_eq!(&ack[3..3 + request.len()], request);
            }
        }
        assert_eq!(expected_step(Stage::Initial, &remove), None);
        for stage in [Stage::Initial, Stage::Placed, Stage::Removed] {
            for other in [
                request(&[601, 1, 23101, 7, 9]),
                request(&[601, 3, 23100, 0, 7, 9]),
                request(&[601, 2, 23100, 7, 9]),
                request(&[601, 14, 1]),
            ] {
                assert!(!exact_request(&other));
                assert_eq!(expected_step(stage, &other), None);
                assert_eq!(expected_ack(stage, &other), None);
            }
        }
    }
}
