//! A091 narrow default own Pixel entry planner. Registered for the
//! exact shared current-session lifecycle and source profile scope.
//! Source fd72 #584/#619 actual: canonical entry, same-day repeat, read-only
//! fresh projection. No visitor, active roster, reward, or other operation.
#[path = "pixel_entry_decoration.rs"]
pub(crate) mod decoration;
#[path = "pixel_entry_dispatch.rs"]
pub(crate) mod dispatch;
#[path = "pixel_entry_free_shop.rs"]
pub(crate) mod free_shop;
#[path = "pixel_manual_recall_model.rs"]
pub(crate) mod manual_recall;

use crate::{
    festival::NativeFestivalCatalog,
    game::pixel_entry_delivery::VerifiedPixelEntry,
    mailbox,
    store::{JourneyDocument, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

const EVENT: i32 = 601;
pub(crate) const N1940_LEN: usize = 0x34ec;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

pub(crate) fn exact_entry_request(body: &[u8]) -> bool {
    body.len() == 12
        && body[..4] == EVENT.to_le_bytes()
        && body[4..8] == 14i32.to_le_bytes()
        && body[8..12] == 1i32.to_le_bytes()
}

fn canonical_book(day: i32, version: i64) -> Result<Value, StoreError> {
    let catalog = NativeFestivalCatalog::pinned()?;
    let mut book = catalog.normalize_account(None)?;
    catalog.require_supported(&book)?;
    if version == 0 {
        return Ok(book);
    }
    if day <= 0 || version < 0 {
        return Err(invalid());
    }
    // Fixed actual source initial entry fact; same-day repeat leaves this
    // original book exactly unchanged except its town document version.
    book["Town601"]["Version"] = json!(version);
    book["Pixel"]["Day"] = json!(day);
    book["Pixel"]["Revision"] = json!(1);
    book["Pixel"]["LastConnect"] = json!(day);
    book["Pixel"]["PixelBossMask"] = json!(0);
    book["Pixel"]["Today"] = json!({"0":1,"3":0});
    book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
    Ok(book)
}

// For the future successful selection support-check VIEW only. This tests
// exact original owner book shape and cannot itself authorize C4 or a write.
// It never rewrites the persisted book or relaxes require_supported globally.
pub(crate) fn exact_entered_archive(raw: &Value, day: i32) -> bool {
    raw["Town601"]["Version"]
        .as_i64()
        .filter(|v| *v > 0)
        .is_some_and(|v| canonical_book(day, v).is_ok_and(|book| &book == raw))
}

// Source same-day repeat is exactly a checked stored-version increment.
fn next_canonical_book(day: i32, version: i64) -> Result<Option<Value>, StoreError> {
    let Some(next_version) = version.checked_add(1).filter(|v| *v > 0) else {
        return Ok(None);
    };
    canonical_book(day, next_version).map(Some)
}

fn put(out: &mut [u8], at: usize, n: i32) {
    out[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
fn coord(out: &mut [u8], at: usize, n: i16) {
    out[at..at + 2].copy_from_slice(&n.to_le_bytes());
}

fn panel(book: &Value) -> Result<Vec<u8>, StoreError> {
    let town = &book["Town601"];
    let mut out = vec![0u8; N1940_LEN];
    out[0] = 1;
    put(&mut out, 8, 500);
    let homes = town["Homes"].as_array().ok_or_else(invalid)?;
    if homes.len() != 7 {
        return Err(invalid());
    }
    // All existing callers of panel supply the fixed canonical initial
    // book (or its same-day entry fact), including the child renderers
    // that subsequently apply their own exact source-only row changes.
    // These four hero rows were already selected by that narrow source
    // rendering, not inferred from any new unlock or qualification here.
    let heroes = [10000, 10001, 10002, 10003];
    let bag = town["Bag"].as_object().ok_or_else(invalid)?;
    let bag_quantity = bag
        .get("10")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .ok_or_else(invalid)?;
    if bag.len() != 1 || bag_quantity != 10 {
        return Err(invalid());
    }
    let visible = dof100_domain::native_pixel_visible_counts::observe_pixel_visible_counts(Some(
        dof100_domain::native_pixel_visible_counts::ObservedPixelRows {
            complete_house_rows: homes.len(),
            filtered_hero_rows: heroes.len(),
            complete_bag_quantities: &[bag_quantity],
        },
    ))
    .ok_or_else(invalid)?;
    put(&mut out, 0xc, visible.houses as i32);
    for (i, h) in homes.iter().enumerate() {
        let at = 0x10 + 12 * i;
        let get = |k: &str| {
            h[k].as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(invalid)
        };
        put(&mut out, at, get("Id")?);
        coord(
            &mut out,
            at + 4,
            i16::try_from(get("X")?).map_err(|_| invalid())?,
        );
        coord(
            &mut out,
            at + 6,
            i16::try_from(get("Y")?).map_err(|_| invalid())?,
        );
        out[at + 8] = u8::try_from(get("Level")?).map_err(|_| invalid())?;
    }
    put(&mut out, 0xe20, visible.heroes as i32);
    for (i, id) in heroes.into_iter().enumerate() {
        let at = 0xe24 + 80 * i;
        put(&mut out, at, id);
        put(&mut out, at + 4, 1);
        put(&mut out, at + 12, 156);
        put(&mut out, at + 32, 1000);
    }
    put(&mut out, 0x1324, visible.bag as i32);
    put(&mut out, 0x1328, 10);
    put(&mut out, 0x132c, bag_quantity);
    if book["Pixel"]["Revision"] == 1 {
        put(&mut out, 0x343c, 1);
        for i in 0..3 {
            put(&mut out, 0x345c + 8 * i, 1);
        }
    }
    Ok(out)
}

fn with_book(mut doc: Value, owner: &str, book: Value) -> Result<Value, StoreError> {
    doc["Festivals"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(owner.to_owned(), book);
    Ok(doc)
}

// Existing exact canonical initial/first/repeat complete own document only.
// No partial normalisation, unrelated document, other owner or old day can
// be interpreted as a fresh eligible entry.
fn checked_book(
    expected: &JourneyDocument,
    owner: &str,
    day: i32,
) -> Result<Option<(Value, i64, Value)>, StoreError> {
    if owner.is_empty()
        || day <= 0
        || expected.revision < 0
        || (expected.revision == 0) != expected.document.is_none()
    {
        return Ok(None);
    }
    let base = mailbox::default_document();
    let default = canonical_book(day, 0)?;
    let stored = expected.document.as_ref().unwrap_or(&base);
    if stored == &base {
        return Ok(Some((base, 0, default)));
    }
    // A source-valid canonical repeat uses the actual persisted version.
    // No hard-coded cap or fabricated daily state; exact whole-image equality
    // is still required before any current-owner checked increment.
    let Some(version) = stored["Festivals"][owner]["Town601"]["Version"]
        .as_i64()
        .filter(|v| *v >= 0)
    else {
        return Ok(None);
    };
    let book = canonical_book(day, version)?;
    if stored == &with_book(base.clone(), owner, book.clone())? {
        return Ok(Some((base, version, book)));
    }
    Ok(None)
}

// Read-only projection of an already validated source own canonical document.
// Caller must prove current actual selected owner and valid source profile.
pub(crate) fn projection(
    expected: &JourneyDocument,
    owner: &str,
    day: i32,
) -> Result<Option<Vec<u8>>, StoreError> {
    checked_book(expected, owner, day)?
        .map(|(_, _, book)| panel(&book))
        .transpose()
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn ack(success: bool, body: &[u8]) -> Result<EntryPacket, StoreError> {
    if !exact_entry_request(body) {
        return Err(invalid());
    }
    let mut data = vec![0; if success { 45 } else { 47 }];
    let at = if success {
        data[0] = 1;
        1
    } else {
        data[1..3].copy_from_slice(&19u16.to_le_bytes());
        3
    };
    data[at..at + body.len()].copy_from_slice(body);
    Ok(packet(1, 681, data))
}
pub(crate) fn exact_entry_refusal(body: &[u8]) -> Result<EntryPacket, StoreError> {
    ack(false, body)
}

// Only actual current-ready game witness can mint this opaque document
// mutation. Isolated service tests are not game witnesses.
pub(crate) struct PixelEntryWrite {
    snapshot: NativeAccountSnapshot,
    expected: JourneyDocument,
    next: Value,
}
impl PixelEntryWrite {
    pub(crate) fn into_parts(self) -> (NativeAccountSnapshot, JourneyDocument, Value) {
        (self.snapshot, self.expected, self.next)
    }
}
pub(crate) struct PixelEntryPlan {
    pub(crate) write: PixelEntryWrite,
    pub(crate) packets: Vec<EntryPacket>,
}

pub(crate) fn plan(
    proof: &VerifiedPixelEntry,
    body: &[u8],
) -> Result<Option<PixelEntryPlan>, StoreError> {
    if !exact_entry_request(body) {
        return Ok(None);
    }
    let owner = proof.owner();
    let expected = proof.document();
    let snapshot = proof.snapshot();
    let role = proof.role();
    if snapshot.account.id != owner
        || snapshot.characters.len() != 1
        || snapshot.characters[0].id != role
        || snapshot.characters[0].account_id != owner
    {
        return Ok(None);
    }
    let Some((base, version, _)) = checked_book(expected, owner, proof.day())? else {
        return Ok(None);
    };
    let Some(next_book) = next_canonical_book(proof.day(), version)? else {
        return Ok(None);
    };
    let next = with_book(base, owner, next_book.clone())?;
    Ok(Some(PixelEntryPlan {
        write: PixelEntryWrite {
            snapshot: snapshot.clone(),
            expected: expected.clone(),
            next,
        },
        packets: vec![packet(0, 1940, panel(&next_book)?), ack(true, body)?],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Independent synthetic *pure* archive vector. Not a real source
    // observation, owner readiness proof, document insert, or entry action.
    #[test]
    fn checked_repeat_version_three_and_overflow_only() -> Result<(), StoreError> {
        let day = 1000;
        let owner = "pure-observation";
        let prior = canonical_book(day, 3)?;
        let document = JourneyDocument {
            revision: 4,
            document: Some(with_book(
                mailbox::default_document(),
                owner,
                prior.clone(),
            )?),
        };
        let (_, v, book) = checked_book(&document, owner, day)?.ok_or_else(invalid)?;
        assert_eq!(v, 3);
        assert_eq!(book, prior);
        let next = next_canonical_book(day, v)?.ok_or_else(invalid)?;
        let mut only_version = prior;
        only_version["Town601"]["Version"] = json!(4);
        assert_eq!(next, only_version);
        assert!(exact_entered_archive(&next, day));
        assert!(!exact_entered_archive(&next, day + 1));

        let max = canonical_book(day, i64::MAX)?;
        let max_document = JourneyDocument {
            revision: 4,
            document: Some(with_book(mailbox::default_document(), owner, max.clone())?),
        };
        let (_, v, book) = checked_book(&max_document, owner, day)?.ok_or_else(invalid)?;
        assert_eq!(v, i64::MAX);
        assert_eq!(book, max);
        assert!(next_canonical_book(day, v)?.is_none());
        // A read-only canonical archive may be readable, never incrementable.
        assert!(projection(&max_document, owner, day)?.is_some());
        assert!(checked_book(&max_document, "different-owner", day)?.is_none());
        assert!(checked_book(&max_document, owner, day + 1)?.is_none());
        Ok(())
    }

    #[test]
    fn existing_initial_pixel_read_keeps_complete_source_panel_bytes() -> Result<(), StoreError> {
        // Synthetic exact canonical shape, not a real owner, unlock,
        // purchase, entry, asset or persisted activity.
        let owner = "fixture";
        let day = 1000;
        let expected_panel = |entered: bool| {
            let mut body = vec![0u8; 0x34ec];
            let write = |out: &mut [u8], at: usize, n: i32| {
                out[at..at + 4].copy_from_slice(&n.to_le_bytes());
            };
            body[0] = 1;
            write(&mut body, 8, 500);
            write(&mut body, 0xc, 7);
            for (i, (id, x, y)) in [
                (29000, 18i16, 4i16),
                (29001, 16, 9),
                (29002, 10, 24),
                (29003, 26, 24),
                (29004, 40, 10),
                (29005, 22, 8),
                (29006, 27, 8),
            ]
            .into_iter()
            .enumerate()
            {
                let at = 0x10 + 12 * i;
                write(&mut body, at, id);
                body[at + 4..at + 6].copy_from_slice(&x.to_le_bytes());
                body[at + 6..at + 8].copy_from_slice(&y.to_le_bytes());
                body[at + 8] = 1;
            }
            write(&mut body, 0xe20, 4);
            for (i, id) in [10000, 10001, 10002, 10003].into_iter().enumerate() {
                let at = 0xe24 + 80 * i;
                write(&mut body, at, id);
                write(&mut body, at + 4, 1);
                write(&mut body, at + 12, 156);
                write(&mut body, at + 32, 1000);
            }
            write(&mut body, 0x1324, 1);
            write(&mut body, 0x1328, 10);
            write(&mut body, 0x132c, 10);
            if entered {
                write(&mut body, 0x343c, 1);
                for i in 0..3 {
                    write(&mut body, 0x345c + 8 * i, 1);
                }
            }
            body
        };
        let absent = JourneyDocument {
            revision: 0,
            document: None,
        };
        assert_eq!(
            projection(&absent, owner, day)?,
            Some(expected_panel(false))
        );
        for version in [1, 3] {
            let saved = JourneyDocument {
                revision: version,
                document: Some(with_book(
                    mailbox::default_document(),
                    owner,
                    canonical_book(day, version)?,
                )?),
            };
            let before = saved.clone();
            assert_eq!(projection(&saved, owner, day)?, Some(expected_panel(true)));
            assert_eq!(saved, before);
            let mut malformed = saved.clone();
            malformed.document.as_mut().ok_or_else(invalid)?["Festivals"][owner]["Town601"]["Bag"]
                ["10"] = json!(9);
            // The existing whole-image admission still rejects different
            // observed bags; the count helper never broadens it.
            assert!(projection(&malformed, owner, day)?.is_none());
        }
        Ok(())
    }
}
