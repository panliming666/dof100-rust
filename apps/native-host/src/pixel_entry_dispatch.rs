//! A095 exact first ordinary own dispatch and fresh returned projection.
//! Fixed source fd72 original #603/#612 first assignment and fresh same-owner
//! read projection/next ordinary entry only. No explicit return or repeat,
//! battle, rewards, asset changes or generic C4 admission.
use super::*;
use crate::game::pixel_entry_delivery::dispatch_delivery::{
    VerifiedFirstDispatch, VerifiedReloginReturn,
};

pub(crate) fn exact_dispatch_request(body: &[u8]) -> bool {
    let expected = [601i32, 13, 10000, 100];
    body.len() == 16
        && body
            .chunks_exact(4)
            .zip(expected)
            .all(|(got, n)| got == n.to_le_bytes())
}

pub(crate) fn exact_projected_return_request(body: &[u8]) -> bool {
    let expected = [601i32, 13, 10000, 0];
    body.len() == 16
        && body
            .chunks_exact(4)
            .zip(expected)
            .all(|(got, n)| got == n.to_le_bytes())
}
pub(crate) fn exact_refusal(request: &[u8]) -> Result<EntryPacket, StoreError> {
    if !exact_dispatch_request(request) && !exact_projected_return_request(request) {
        return Err(invalid());
    }
    let mut response = vec![0; 47];
    response[1..3].copy_from_slice(&19u16.to_le_bytes());
    response[3..3 + request.len()].copy_from_slice(request);
    Ok(packet(1, 681, response))
}

// Existing actual A091 canonical first entry only. Source Hall1 default
// unlocks Hero10000; route100 is nonboss (target/members/level zero,
// no rewards) under original VillageAccess Lv1. The complete checked
// book prevents hidden roster, pending soul, gear or asset differences.
fn next_first_dispatch(
    expected: &JourneyDocument,
    owner: &str,
    role: u16,
    day: i32,
) -> Result<Option<(Value, Vec<u8>)>, StoreError> {
    if role == 0 {
        return Ok(None);
    }
    let Some((base, version, mut book)) = checked_book(expected, owner, day)? else {
        return Ok(None);
    };
    if version != 1 {
        return Ok(None);
    }
    let mut body = panel(&book)?;
    if body[0xe24 + 28..0xe24 + 32] != 0i32.to_le_bytes() {
        return Err(invalid());
    }
    book = assigned_book(book, role);
    put(&mut body, 0xe24 + 28, 100);
    put(&mut body, 0x343c + 8, 1);
    Ok(Some((with_book(base, owner, book)?, body)))
}

// Source canonical default hero serialized record assigned by original
// source only to the current physically selected role.
fn assigned_book(mut book: Value, role: u16) -> Value {
    book["Town601"]["Version"] = json!(2);
    book["Town601"]["NextTrip"] = json!(1);
    // Source PixelHero03 serialized default fields; assigned own actor
    // only (actual physical role), never a received source snapshot.
    book["Town601"]["Roster"]["10000"] = json!({
        "Level":1,"Xp":0,"Energy":156,"Life":1000,"Route":100,
        "Owner":role,"Trip":1,"SurvivorsAfterLoss":0,"RestUntil":0,
        "Points":[0,0,0,0],"Gear":[0,0,0,0],
        "MaxLife":1000,"Ready":true,"RestRoom":0
    });
    book["Pixel"]["Revision"] = json!(2);
    book["Pixel"]["Today"]["1"] = json!(1);
    book
}
fn exact_active_book(day: i32, role: u16) -> Result<Value, StoreError> {
    if role == 0 || day <= 0 {
        return Err(invalid());
    }
    Ok(assigned_book(canonical_book(day, 1)?, role))
}
fn exact_returned_book(day: i32, role: u16) -> Result<Value, StoreError> {
    let mut book = exact_active_book(day, role)?;
    book["Town601"]["Version"] = json!(3);
    let hero = &mut book["Town601"]["Roster"]["10000"];
    hero["Route"] = json!(0);
    hero["Owner"] = json!(0);
    hero["Trip"] = json!(0);
    Ok(book)
}
fn archive_exact(raw: &Value, day: i32, role: u16, returned: bool) -> bool {
    let expected = if returned {
        exact_returned_book(day, role)
    } else {
        exact_active_book(day, role)
    };
    expected.is_ok_and(|book| &book == raw)
}
/// Future matching raw/normalized selection support only, after genuine
/// owner/role/day/profile validation. Not a generic C4 archive exemption.
/// An active archive must be supportable for the true next fresh C4 before
/// enabling dispatch; a returned archive may be read only.
pub(crate) fn exact_relogin_archive(raw: &Value, day: i32, role: u16) -> bool {
    archive_exact(raw, day, role, false) || archive_exact(raw, day, role, true)
}
fn checked_active_document(
    expected: &JourneyDocument,
    owner: &str,
    role: u16,
    day: i32,
) -> Result<Option<Value>, StoreError> {
    if expected.revision <= 0
        || expected.document.is_none()
        || owner.is_empty()
        || role == 0
        || day <= 0
    {
        return Ok(None);
    }
    let active = exact_active_book(day, role)?;
    let full = with_book(mailbox::default_document(), owner, active)?;
    Ok((expected.document.as_ref() == Some(&full)).then_some(full))
}
fn returned_panel(day: i32) -> Result<Vec<u8>, StoreError> {
    // Source first daily connect + expedition, fresh display hero route0
    // (not an eager durable edit). No visitor/other assets.
    let mut body = panel(&canonical_book(day, 1)?)?;
    put(&mut body, 0x343c + 8, 1);
    Ok(body)
}
/// Source CurrentPixelTrips03 actual fresh same-owner first read projects
/// the prior active trip with cutoff NextTrip1 as returned. This helper
/// only predicts bytes; the caller must itself prove real new selection.
pub(crate) fn projected_relogin(
    expected: &JourneyDocument,
    owner: &str,
    role: u16,
    day: i32,
) -> Result<Option<Vec<u8>>, StoreError> {
    if checked_active_document(expected, owner, role, day)?.is_none() {
        return Ok(None);
    }
    returned_panel(day).map(Some)
}
pub(crate) fn persisted_return_projection(
    expected: &JourneyDocument,
    owner: &str,
    role: u16,
    day: i32,
) -> Result<Option<Vec<u8>>, StoreError> {
    if expected.revision <= 0 || owner.is_empty() || role == 0 || day <= 0 {
        return Ok(None);
    }
    let whole = with_book(
        mailbox::default_document(),
        owner,
        exact_returned_book(day, role)?,
    )?;
    if expected.document.as_ref() != Some(&whole) {
        return Ok(None);
    }
    returned_panel(day).map(Some)
}
fn next_projected_return(
    expected: &JourneyDocument,
    owner: &str,
    role: u16,
    day: i32,
) -> Result<Option<(Value, Vec<u8>)>, StoreError> {
    if checked_active_document(expected, owner, role, day)?.is_none() {
        return Ok(None);
    }
    let next = with_book(
        mailbox::default_document(),
        owner,
        exact_returned_book(day, role)?,
    )?;
    Ok(Some((next, returned_panel(day)?)))
}
pub(crate) fn plan_projected_return(
    proof: &VerifiedReloginReturn,
    request: &[u8],
) -> Result<Option<PixelEntryPlan>, StoreError> {
    // The next original ordinary entry saves the previously displayed
    // projected return. Explicit action13/0 after fresh projection must
    // remain denied; it cannot be interpreted as a durable return.
    if !exact_entry_request(request) {
        return Ok(None);
    }
    let snapshot = proof.snapshot();
    if snapshot.account.id != proof.owner()
        || snapshot.characters.len() != 1
        || snapshot.characters[0].id != proof.role()
        || snapshot.characters[0].account_id != proof.owner()
    {
        return Ok(None);
    }
    let Some((next, body)) =
        next_projected_return(proof.document(), proof.owner(), proof.role(), proof.day())?
    else {
        return Ok(None);
    };
    Ok(Some(PixelEntryPlan {
        write: PixelEntryWrite {
            snapshot: snapshot.clone(),
            expected: proof.document().clone(),
            next,
        },
        packets: vec![packet(0, 1940, body), ack(true, request)?],
    }))
}
// Reuse existing opaque A091 store's exact indexed owner and document CAS.
// Only this private future current game witness may create the write;
// pure tests never construct it. Caller must handle known/unknown durable
// outcome and complete fresh active-trip exit projections before enabling.
pub(crate) fn plan(
    proof: &VerifiedFirstDispatch,
    request: &[u8],
) -> Result<Option<PixelEntryPlan>, StoreError> {
    if !exact_dispatch_request(request) {
        return Ok(None);
    }
    let snapshot = proof.snapshot();
    if snapshot.account.id != proof.owner()
        || snapshot.characters.len() != 1
        || snapshot.characters[0].account_id != proof.owner()
        || snapshot.characters[0].id != proof.role()
    {
        return Ok(None);
    }
    let Some((next, body)) =
        next_first_dispatch(proof.document(), proof.owner(), proof.role(), proof.day())?
    else {
        return Ok(None);
    };
    let mut acknowledgment = vec![0; 45];
    acknowledgment[0] = 1;
    acknowledgment[1..1 + request.len()].copy_from_slice(request);
    Ok(Some(PixelEntryPlan {
        write: PixelEntryWrite {
            snapshot: snapshot.clone(),
            expected: proof.document().clone(),
            next,
        },
        packets: vec![packet(0, 1940, body), packet(1, 681, acknowledgment)],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_first_dispatch_shape_only() -> Result<(), StoreError> {
        // Pure model, not a current game owner witness or SQL fixture.
        let owner = "pure-dispatch-shape";
        let day = 1000;
        let book = canonical_book(day, 1)?;
        let base = with_book(mailbox::default_document(), owner, book.clone())?;
        let prior = JourneyDocument {
            revision: 1,
            document: Some(base.clone()),
        };
        let (next, shown) = next_first_dispatch(&prior, owner, 7, day)?.ok_or_else(invalid)?;
        let after = &next["Festivals"][owner];
        assert_eq!(after["Town601"]["Roster"]["10000"]["Owner"], 7);
        assert_eq!(after["Town601"]["Roster"]["10000"]["Trip"], 1);
        assert_eq!(after["Town601"]["Roster"]["10000"]["Ready"], true);
        let mut restored = next.clone();
        let restored_book = &mut restored["Festivals"][owner];
        restored_book["Town601"]["Version"] = json!(1);
        restored_book["Town601"]["NextTrip"] = json!(0);
        restored_book["Town601"]["Roster"] = json!({});
        restored_book["Pixel"]["Revision"] = json!(1);
        restored_book["Pixel"]["Today"]
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("1");
        assert_eq!(restored, base);
        let mut expected = panel(&book)?;
        put(&mut expected, 0xe24 + 28, 100);
        put(&mut expected, 0x343c + 8, 1);
        assert_eq!(shown, expected);
        assert!(next_first_dispatch(&prior, owner, 0, day)?.is_none());
        assert!(next_first_dispatch(&prior, "other", 7, day)?.is_none());
        assert!(next_first_dispatch(&prior, owner, 7, day + 1)?.is_none());
        let active = JourneyDocument {
            revision: 2,
            document: Some(next),
        };
        assert!(next_first_dispatch(&active, owner, 7, day)?.is_none());
        let repeat = JourneyDocument {
            revision: 2,
            document: Some(with_book(
                mailbox::default_document(),
                owner,
                canonical_book(day, 2)?,
            )?),
        };
        assert!(next_first_dispatch(&repeat, owner, 7, day)?.is_none());
        let mut malformed = prior.clone();
        malformed.document.as_mut().ok_or_else(invalid)?["Festivals"][owner]["Town601"]["Bag"]["10"] =
            json!(11);
        assert!(next_first_dispatch(&malformed, owner, 7, day)?.is_none());
        Ok(())
    }

    #[test]
    fn source_fresh_relogin_and_next_entry_shape_only() -> Result<(), StoreError> {
        let owner = "pure-relogin-shape";
        let day = 1000;
        let active = exact_active_book(day, 7)?;
        let full = with_book(mailbox::default_document(), owner, active.clone())?;
        let saved = JourneyDocument {
            revision: 2,
            document: Some(full.clone()),
        };
        let visible = projected_relogin(&saved, owner, 7, day)?.ok_or_else(invalid)?;
        assert_eq!(visible[0xe24 + 28..0xe24 + 32], 0i32.to_le_bytes());
        assert_eq!(visible[0x343c + 8..0x343c + 12], 1i32.to_le_bytes());
        // Projection has not changed the durable source active identity.
        assert_eq!(saved.document.as_ref(), Some(&full));
        assert_eq!(active["Town601"]["Roster"]["10000"]["Route"], 100);
        let (next, body) = next_projected_return(&saved, owner, 7, day)?.ok_or_else(invalid)?;
        assert_eq!(visible, body);
        let returned = &next["Festivals"][owner];
        assert_eq!(returned["Town601"]["Version"], 3);
        assert_eq!(returned["Town601"]["NextTrip"], 1);
        assert_eq!(returned["Town601"]["Roster"]["10000"]["Owner"], 0);
        assert_eq!(returned["Town601"]["Roster"]["10000"]["Route"], 0);
        assert_eq!(returned["Town601"]["Roster"]["10000"]["Trip"], 0);
        assert_eq!(returned["Pixel"], active["Pixel"]);
        let mut undo = next.clone();
        undo["Festivals"][owner]["Town601"]["Version"] = json!(2);
        undo["Festivals"][owner]["Town601"]["Roster"]["10000"] =
            active["Town601"]["Roster"]["10000"].clone();
        assert_eq!(undo, full);
        let returned_doc = JourneyDocument {
            revision: 3,
            document: Some(next),
        };
        assert_eq!(
            persisted_return_projection(&returned_doc, owner, 7, day)?,
            Some(visible)
        );
        assert!(next_projected_return(&returned_doc, owner, 7, day)?.is_none());
        assert!(projected_relogin(&saved, owner, 8, day)?.is_none());
        assert!(projected_relogin(&saved, owner, 7, day + 1)?.is_none());
        assert!(projected_relogin(&saved, "other-owner", 7, day)?.is_none());
        assert!(exact_relogin_archive(&active, day, 7));
        assert!(!exact_relogin_archive(&active, day, 8));
        let mut wrong = saved.clone();
        wrong.document.as_mut().ok_or_else(invalid)?["Festivals"][owner]["Town601"]["Roster"]["10000"]
            ["Trip"] = json!(2);
        assert!(projected_relogin(&wrong, owner, 7, day)?.is_none());
        Ok(())
    }
}
