//! A104 detached pure exact original #614 formation comparison.
//! Fixed fd72 original actual 25ceff6f/run52706521982/job163118171347.
//! Future private child of airship_first_fleet, not registered.
//! The existing A103 real current owner first fleet must be independently
//! established. This model never creates a fleet, chooses random sites,
//! commits a document, emits packets, grants a ship, or admits an action.

use super::*;

const EVENT: i32 = 2557;
const ACTION: i32 = 4;
const OWN_FIRST: [i32; 5] = [0, -1, -1, -1, -1];
const UNOWNED: [i32; 5] = [1, -1, -1, -1, -1];
const DUPLICATE: [i32; 5] = [0, 0, -1, -1, -1];
const EMPTY: [i32; 5] = [-1; 5];
const DECK_BYTES: usize = 0xd0;

pub(crate) fn exact_request(body: &[u8]) -> bool {
    request_slots(body).is_some()
}
fn request_slots(body: &[u8]) -> Option<[i32; 5]> {
    if body.len() != 28 || body[..4] != EVENT.to_le_bytes() || body[4..8] != ACTION.to_le_bytes() {
        return None;
    }
    let mut slots = [0; 5];
    for (slot, bytes) in slots.iter_mut().zip(body[8..].chunks_exact(4)) {
        *slot = i32::from_le_bytes(bytes.try_into().ok()?);
    }
    [OWN_FIRST, UNOWNED, DUPLICATE, EMPTY]
        .contains(&slots)
        .then_some(slots)
}
fn expected_ack(success: bool) -> Vec<u8> {
    let mut ack = vec![0; if success { 45 } else { 47 }];
    ack[0] = u8::from(success);
    let offset = if success { 1 } else { 3 };
    if !success {
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    }
    ack[offset..offset + 4].copy_from_slice(&EVENT.to_le_bytes());
    ack[offset + 4..offset + 8].copy_from_slice(&ACTION.to_le_bytes());
    ack
}
struct ExactImages {
    initial: Value,
    formed: Value,
    initial_body: [u8; AIRSHIP_BODY_LEN],
    formed_body: [u8; AIRSHIP_BODY_LEN],
}

/// Pure source shape comparison for only the already existing A103 exact
/// source own fleet. Site values are read from the independently stored
/// current own image and checked against original pools, never resampled.
fn exact_images(
    saved: &JourneyDocument,
    owner: &str,
    day: i32,
    anchor: i32,
) -> Result<Option<ExactImages>, StoreError> {
    if owner.is_empty()
        || day <= 0
        || anchor != crate::journey::service_day(0)?
        || anchor <= 0
        || anchor > day
        || saved.revision <= 0
    {
        return Ok(None);
    }
    let Some(actual) = saved.document.as_ref() else {
        return Ok(None);
    };
    let Some(sites) = actual
        .get("Festivals")
        .and_then(|owners| owners.get(owner))
        .and_then(|book| book.get("Air2557"))
        .and_then(Sites::from_fleet)
    else {
        return Ok(None);
    };
    let mut initial = NativeJourneyCatalog::pinned()?.document(None)?;
    let catalog = NativeFestivalCatalog::pinned()?;
    let mut book = catalog.normalize_account(None)?;
    catalog.require_supported(&book)?;
    book["Air2557"] = exact_fleet(&book["Air2557"], day, &sites);
    book["Ship"] = exact_side(&book["Ship"], day);
    let fleet = &book["Air2557"];
    if fleet["Ships"]
        .as_array()
        .is_none_or(|ships| ships.len() != 1)
        || fleet["Ships"][0]["Number"] != 1
        || fleet["Ships"][0]["Model"] != 205
        || fleet["Ships"][0]["Level"] != 1
        || fleet["Using"] != json!([])
        || fleet["Formations"] != 2
        || fleet["Endurance"] != 0
    {
        return Ok(None);
    }
    initial["Festivals"][owner] = book;
    let mut formed = initial.clone();
    let fleet = &mut formed["Festivals"][owner]["Air2557"];
    fleet["Version"] = json!(2);
    fleet["Using"] = json!([1]);
    fleet["Formations"] = json!(1);
    fleet["Endurance"] = json!(13);
    let initial_body = body((day - anchor).rem_euclid(49), &sites);
    let mut formed_body = initial_body;
    for (offset, value) in [
        (0x28, 1),
        (0x30, 13),
        (0x38, 13),
        (0x3c, 50),
        (0x40, 3),
        (0x44, 0),
    ] {
        formed_body[offset..offset + 4].copy_from_slice(&i32::to_le_bytes(value));
    }
    formed_body[0x60] = 1;
    // Full default/formed document equality checks all other asset, side
    // fact, cargo, random site and owner state, not just a few counters.
    if actual != &initial && actual != &formed {
        return Ok(None);
    }
    Ok(Some(ExactImages {
        initial,
        formed,
        initial_body,
        formed_body,
    }))
}
pub(crate) enum ExpectedFormation {
    Refusal {
        full_panel: Vec<u8>,
        ack: Vec<u8>,
    },
    First {
        next_document: Value,
        dock: Vec<u8>,
        ack: Vec<u8>,
    },
}

/// The source actual tested four exact choices from initial owner state.
/// A caller must later independently prove the actual current owner,
/// source-visible dock, profile, day, prior emitted panel and CAS boundary.
/// Even a valid repeated selection after form2 would spend another
/// allowance in original source; it is outside this model, not denied.
pub(crate) fn expected_formation(
    saved: &JourneyDocument,
    owner: &str,
    day: i32,
    anchor: i32,
    request: &[u8],
) -> Result<Option<ExpectedFormation>, StoreError> {
    let Some(slots) = request_slots(request) else {
        return Ok(None);
    };
    let Some(images) = exact_images(saved, owner, day, anchor)? else {
        return Ok(None);
    };
    if saved.document.as_ref() != Some(&images.initial) {
        return Ok(None);
    }
    if slots != OWN_FIRST {
        return Ok(Some(ExpectedFormation::Refusal {
            full_panel: images.initial_body.to_vec(),
            ack: expected_ack(false),
        }));
    }
    if saved.revision.checked_add(1).is_none() {
        return Ok(None);
    }
    Ok(Some(ExpectedFormation::First {
        next_document: images.formed,
        dock: images.formed_body[..DECK_BYTES].to_vec(),
        ack: expected_ack(true),
    }))
}

/// Read-only expected retained same-day formed N2072. This does not
/// grant fresh C4 support, mutate the archive or mint action authority.
pub(crate) fn retained_formed_body(
    saved: &JourneyDocument,
    owner: &str,
    day: i32,
    anchor: i32,
) -> Result<Option<Vec<u8>>, StoreError> {
    let Some(images) = exact_images(saved, owner, day, anchor)? else {
        return Ok(None);
    };
    Ok((saved.document.as_ref() == Some(&images.formed)).then_some(images.formed_body.to_vec()))
}

/// Exact same-day formed own archive for ordinary selection support
/// clone only. No current action proof, mutation, generic ledger or
/// cross-day permission. Raw whole source owner must match normalized.
pub(crate) fn exact_formed_archive(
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
        || raw != normalized
        || row
            .state()
            .ok()
            .and_then(|state| state.get("grow_type").and_then(Value::as_u64))
            != Some(1)
    {
        return false;
    }
    let Ok(today) = service_day(now) else {
        return false;
    };
    let Some(day) = raw["Air2557"]["Day"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
    else {
        return false;
    };
    if day <= 0 || day != today {
        return false;
    }
    let Ok(catalog) = NativeFestivalCatalog::pinned() else {
        return false;
    };
    let Ok(mut defaults) = catalog.normalize_account(None) else {
        return false;
    };
    if catalog.require_supported(&defaults).is_err() {
        return false;
    }
    let Some(sites) = Sites::from_fleet(&raw["Air2557"]) else {
        return false;
    };
    defaults["Air2557"] = exact_fleet(&defaults["Air2557"], day, &sites);
    defaults["Ship"] = exact_side(&defaults["Ship"], day);
    defaults["Air2557"]["Version"] = json!(2);
    defaults["Air2557"]["Using"] = json!([1]);
    defaults["Air2557"]["Formations"] = json!(1);
    defaults["Air2557"]["Endurance"] = json!(13);
    &defaults == raw
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWNER: &str = "pure_fixture_owned_formation";
    const DAY: i32 = 740000;

    fn request(slots: [i32; 5]) -> Vec<u8> {
        [EVENT, ACTION]
            .into_iter()
            .chain(slots)
            .flat_map(i32::to_le_bytes)
            .collect()
    }
    fn initial_for(day: i32) -> Result<JourneyDocument, StoreError> {
        // Pure static synthetic image only, never a runtime/source fixture.
        // Values come from fixed source membership, not a sampled outcome.
        let sites = Sites {
            boxes: BOXES[..10].try_into().map_err(|_| invalid())?,
            treasures: [TREASURES[0][0], TREASURES[1][0], TREASURES[2][0]],
        };
        let mut doc = NativeJourneyCatalog::pinned()?.document(None)?;
        let mut book = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        book["Air2557"] = exact_fleet(&book["Air2557"], day, &sites);
        book["Ship"] = exact_side(&book["Ship"], day);
        doc["Festivals"][OWNER] = book;
        Ok(JourneyDocument {
            revision: 1,
            document: Some(doc),
        })
    }
    #[test]
    fn source_initial_formation_exact_one_image_and_retained_display() -> Result<(), StoreError> {
        let saved = initial_for(DAY)?;
        let anchor = crate::journey::service_day(0)?;
        let before = saved.clone();
        let images = exact_images(&saved, OWNER, DAY, anchor)?.ok_or_else(invalid)?;
        for slots in [UNOWNED, DUPLICATE, EMPTY] {
            let Some(ExpectedFormation::Refusal { full_panel, ack }) =
                expected_formation(&saved, OWNER, DAY, anchor, &request(slots))?
            else {
                return Err(invalid());
            };
            assert_eq!(full_panel, images.initial_body);
            assert_eq!(&ack[..3], &[0, 19, 0]);
            assert_eq!(
                &ack[3..11],
                &[EVENT.to_le_bytes(), ACTION.to_le_bytes()].concat()
            );
        }
        let Some(ExpectedFormation::First {
            next_document,
            dock,
            ack,
        }) = expected_formation(&saved, OWNER, DAY, anchor, &request(OWN_FIRST))?
        else {
            return Err(invalid());
        };
        assert_eq!(saved, before);
        assert_eq!(dock.len(), DECK_BYTES);
        assert_eq!(dock, images.formed_body[..DECK_BYTES]);
        assert_eq!(&ack[..1], &[1]);
        assert_eq!(
            &ack[1..9],
            &[EVENT.to_le_bytes(), ACTION.to_le_bytes()].concat()
        );
        let mut undo = next_document.clone();
        let fleet = &mut undo["Festivals"][OWNER]["Air2557"];
        fleet["Version"] = json!(1);
        fleet["Using"] = json!([]);
        fleet["Formations"] = json!(2);
        fleet["Endurance"] = json!(0);
        assert_eq!(Some(undo), saved.document);
        let formed = JourneyDocument {
            revision: 2,
            document: Some(next_document),
        };
        assert_eq!(
            retained_formed_body(&formed, OWNER, DAY, anchor)?,
            Some(images.formed_body.to_vec())
        );
        assert!(expected_formation(&formed, OWNER, DAY, anchor, &request(OWN_FIRST))?.is_none());
        Ok(())
    }
    #[test]
    fn unsupported_owner_day_slots_and_other_state_do_not_project() -> Result<(), StoreError> {
        let saved = initial_for(DAY)?;
        let anchor = crate::journey::service_day(0)?;
        for (owner, day, anchor) in [
            ("other", DAY, anchor),
            (OWNER, DAY + 1, anchor),
            (OWNER, DAY, 0),
            (OWNER, DAY, anchor - 1),
        ] {
            assert!(expected_formation(&saved, owner, day, anchor, &request(OWN_FIRST))?.is_none());
        }
        assert!(
            expected_formation(&saved, OWNER, DAY, anchor, &request([2, -1, -1, -1, -1]))?
                .is_none()
        );
        assert!(expected_formation(&saved, OWNER, DAY, anchor, &[0; 27])?.is_none());
        let mut mixed = saved.clone();
        mixed.document.as_mut().ok_or_else(invalid)?["Festivals"][OWNER]["Air2557"]["Silver"] =
            json!(1001);
        assert!(expected_formation(&mixed, OWNER, DAY, anchor, &request(OWN_FIRST))?.is_none());
        assert!(retained_formed_body(&saved, OWNER, DAY, anchor)?.is_none());
        Ok(())
    }
    #[test]
    fn exact_formed_archive_same_day_support_only() -> Result<(), StoreError> {
        let now = 1_798_598_400;
        let day = service_day(now)?;
        let saved = initial_for(day)?;
        let anchor = crate::journey::service_day(0)?;
        let Some(ExpectedFormation::First { next_document, .. }) =
            expected_formation(&saved, OWNER, day, anchor, &request(OWN_FIRST))?
        else {
            return Err(invalid());
        };
        let row = CharacterRecord {
            id: 1,
            account_id: OWNER.into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let formed = &next_document["Festivals"][OWNER];
        assert!(exact_formed_archive(&row, formed, formed, now));
        assert!(!exact_formed_archive(&row, formed, formed, now + 86_400));
        let mut mixed = formed.clone();
        mixed["Air2557"]["Silver"] = json!(1001);
        assert!(!exact_formed_archive(&row, &mixed, &mixed, now));
        assert!(!exact_formed_archive(&row, formed, &mixed, now));
        Ok(())
    }
}
