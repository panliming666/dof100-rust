//! A144 detached exact first daily Pixel side-claim source image.
//! Grounded in fd72 original actual #666 (same ordinary own entry fact).
//! This is a pure comparator/expected image only, not a store writer,
//! authority, generalized mission reward, runtime route, or attachment
//! claim. A future private bridge must prove actual current ready owner,
//! immutable validated isolated profile, genuine published first A091
//! entry, real pre-visitor clock and fresh indexed own/durable CAS.
use crate::{
    journey::service_day,
    mailbox, pixel_entry,
    store::{CharacterRecord, JourneyDocument, StoreError},
    town_entry::{EntryPacket, activity_body},
};
use serde_json::{Value, json};

const REQUEST: [u8; 12] = [0x59, 2, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0];
const EXPIRE: i64 = 30 * 86_400;
const MAX_SECONDS: i64 = 253_402_271_999;
const TITLE: &str = "像素勇士大创造";
const ITEM: u32 = 490_020_712;
const COUNT: u32 = 40;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) fn exact_request(body: &[u8]) -> bool {
    body == REQUEST
}
fn own_ordinary(row: &CharacterRecord) -> Result<bool, StoreError> {
    Ok(row.id != 0
        && !row.account_id.is_empty()
        && row.slot == 0
        && row.job == 2
        && row.level == 1
        && row.state()?.get("grow_type").and_then(Value::as_u64) == Some(1))
}
fn exact_time(created: i64, expiry_base: i64, day: i32) -> Result<i64, StoreError> {
    if day <= 0
        || created < 0
        || expiry_base < created
        || service_day(created)? != day
        || service_day(expiry_base)? != day
    {
        return Err(invalid());
    }
    expiry_base
        .checked_add(EXPIRE)
        .filter(|t| *t <= MAX_SECONDS)
        .ok_or_else(invalid)
}
fn own_mail(
    row: &CharacterRecord,
    created: i64,
    expiry_base: i64,
    day: i32,
) -> Result<Value, StoreError> {
    let expires = exact_time(created, expiry_base, day)?;
    Ok(json!({
        "Id":1,"ToCharId":row.id,"ToAccount":row.account_id,"Sender":TITLE,
        "Title":TITLE,"Body":"像素勇士大创造任务奖励已送达。","Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":ITEM,"Count":COUNT,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,
        "GoldClaimed":false,"Saved":false
    }))
}
fn first_entered_panel(
    before: &JourneyDocument,
    row: &CharacterRecord,
    day: i32,
) -> Result<Option<Vec<u8>>, StoreError> {
    if !own_ordinary(row)? || day <= 0 || before.revision <= 0 || before.revision == i64::MAX {
        return Ok(None);
    }
    let Some(doc) = before.document.as_ref() else {
        return Ok(None);
    };
    let owner = &doc["Festivals"][row.account_id.as_str()];
    if doc["NextId"] != 1
        || doc["Mails"] != json!([])
        || owner["Town601"]["Version"] != 1
        || owner["Pixel"]["Revision"] != 1
        || owner["Pixel"]["Day"] != day
        || owner["Pixel"]["LastConnect"] != day
        || owner["Pixel"]["Today"]["0"] != 1
        || owner["Pixel"]["DailyClaims"] != 0
        || owner["Pixel"]["OnceClaims"] != 0
        || owner["Pixel"]["PixelCoins"] != 500
    {
        return Ok(None);
    }
    // Existing exact whole canonical source A091 owner archive, no
    // partial normalization or guessed progress from request fields.
    pixel_entry::projection(before, &row.account_id, day)
}
fn claimed_panel(mut panel: Vec<u8>) -> Result<Vec<u8>, StoreError> {
    if panel.len() != pixel_entry::N1940_LEN {
        return Err(invalid());
    }
    panel[8..12].copy_from_slice(&1000i32.to_le_bytes());
    panel[0x3440..0x3444].copy_from_slice(&1i32.to_le_bytes());
    Ok(panel)
}
pub(crate) struct ExpectedDailyClaim {
    /// Pure source-shaped expected result, not a CAS proof or writer token.
    document: Value,
    panel: Vec<u8>,
    owner: String,
    role: u16,
    created: i64,
}
impl ExpectedDailyClaim {
    pub(crate) fn document(&self) -> &Value {
        &self.document
    }
    #[cfg(test)]
    pub(crate) fn panel(&self) -> &[u8] {
        &self.panel
    }
    pub(crate) fn created(&self) -> i64 {
        self.created
    }
}
/// Fixed legitimate prior own canonical first entry only. The time
/// arguments are two actual source-equivalent host observations supplied
/// by a future private bridge; no request time or source state import.
pub(crate) fn expected_daily_claim(
    before: &JourneyDocument,
    row: &CharacterRecord,
    day: i32,
    created: i64,
    expiry_base: i64,
    body: &[u8],
) -> Result<Option<ExpectedDailyClaim>, StoreError> {
    if !exact_request(body) {
        return Ok(None);
    }
    let Some(panel) = first_entered_panel(before, row, day)? else {
        return Ok(None);
    };
    let mut document = before.document.clone().ok_or_else(invalid)?;
    document["NextId"] = json!(2);
    document["Mails"] = json!([own_mail(row, created, expiry_base, day)?]);
    let pixel = &mut document["Festivals"][row.account_id.as_str()]["Pixel"];
    pixel["DailyClaims"] = json!(1);
    pixel["PixelCoins"] = json!(1000);
    pixel["Revision"] = json!(2);
    Ok(Some(ExpectedDailyClaim {
        document,
        panel: claimed_panel(panel)?,
        owner: row.account_id.clone(),
        role: row.id,
        created,
    }))
}
/// Exact whole raw same-day source archive, including the sole unclaimed
/// original mail. A normal selection support check has no document
/// revision, so this is only a read-only shape check and never a write
/// proof. No synthetic revision is manufactured here.
fn checked_claimed_archive(
    raw: &Value,
    row: &CharacterRecord,
    day: i32,
    now: i64,
) -> Result<Option<(Value, i64, i64)>, StoreError> {
    if !own_ordinary(row)? || day <= 0 || service_day(now)? != day {
        return Ok(None);
    }
    let book = &raw["Festivals"][row.account_id.as_str()];
    if raw["NextId"] != 2
        || book["Town601"]["Version"] != 1
        || book["Pixel"]["DailyClaims"] != 1
        || book["Pixel"]["PixelCoins"] != 1000
        || book["Pixel"]["Revision"] != 2
    {
        return Ok(None);
    }
    let Some(mails) = raw["Mails"].as_array().filter(|m| m.len() == 1) else {
        return Ok(None);
    };
    let mail = &mails[0];
    let (Some(created), Some(expiry_base)) = (
        mail["CreatedAt"].as_i64(),
        mail["ExpiresAt"]
            .as_i64()
            .and_then(|v| v.checked_sub(EXPIRE)),
    ) else {
        return Ok(None);
    };
    if created > now
        || expiry_base > now
        || own_mail(row, created, expiry_base, day).ok().as_ref() != Some(mail)
    {
        return Ok(None);
    }
    let mut reversed = raw.clone();
    reversed["NextId"] = json!(1);
    reversed["Mails"] = json!([]);
    let pixel = &mut reversed["Festivals"][row.account_id.as_str()]["Pixel"];
    pixel["DailyClaims"] = json!(0);
    pixel["PixelCoins"] = json!(500);
    pixel["Revision"] = json!(1);
    let prior_book = &reversed["Festivals"][row.account_id.as_str()];
    if prior_book["Town601"]["Version"] != 1 || !pixel_entry::exact_entered_archive(prior_book, day)
    {
        return Ok(None);
    }
    let mut canonical = mailbox::default_document();
    canonical["Festivals"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(row.account_id.clone(), prior_book.clone());
    if reversed != canonical {
        return Ok(None);
    }
    Ok(Some((reversed, created, expiry_base)))
}
pub(crate) fn exact_claimed_archive(raw: &Value, row: &CharacterRecord, now: i64) -> bool {
    service_day(now)
        .ok()
        .and_then(|day| checked_claimed_archive(raw, row, day, now).ok().flatten())
        .is_some()
}
/// Read-only panel uses the actual durable revision and exact whole
/// canonical source archive. No archive may authorize a write.
pub(crate) fn exact_claimed_projection(
    saved: &JourneyDocument,
    row: &CharacterRecord,
    day: i32,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    if saved.revision <= 1 {
        return Ok(None);
    }
    let Some(raw) = saved.document.as_ref() else {
        return Ok(None);
    };
    let Some((reversed, created, expiry_base)) = checked_claimed_archive(raw, row, day, now)?
    else {
        return Ok(None);
    };
    let prior = JourneyDocument {
        revision: saved.revision - 1,
        document: Some(reversed),
    };
    let Some(expected) = expected_daily_claim(&prior, row, day, created, expiry_base, &REQUEST)?
    else {
        return Ok(None);
    };
    if expected.document != *raw {
        return Ok(None);
    }
    Ok(Some(expected.panel))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(text: &str) -> Result<[EntryPacket; 2], StoreError> {
    Ok([
        packet(0, 488, activity_body(text, false)?),
        packet(0, 488, activity_body(text, true)?),
    ])
}
/// Pure source expected ordered refusal, only when a future caller has
/// already validated the current source profile and exact own projection.
pub(crate) fn refusal_packets(
    saved: &JourneyDocument,
    row: &CharacterRecord,
    day: i32,
    now: i64,
    active: bool,
    body: &[u8],
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if !exact_request(body) || !own_ordinary(row)? || day <= 0 || service_day(now)? != day {
        return Ok(None);
    }
    // Only the observed initial unqualified or exact already-claimed
    // source image. Never treat an earned unclaimed entry as refusal.
    let projection = if let Some(panel) = exact_claimed_projection(saved, row, day, now)? {
        panel
    } else {
        if saved.document.as_ref().is_some_and(|doc| {
            doc["Festivals"][row.account_id.as_str()]["Town601"]["Version"]
                .as_i64()
                .is_some_and(|v| v != 0)
        }) {
            return Ok(None);
        }
        let Some(default) = pixel_entry::projection(saved, &row.account_id, day)? else {
            return Ok(None);
        };
        default
    };
    let mut out = vec![packet(1, 680, vec![0, 19, 0, 0x59, 2, 0, 0])];
    let reason = if active {
        out.push(packet(0, 1940, projection));
        "像素勇士大创造 · 请核对进度与已领标记，达标未领时可重试。"
    } else {
        "像素勇士大创造 · 活动未开启。"
    };
    out.extend(feedback(reason)?);
    Ok(Some(out))
}
/// Pure expected packet comparator only; a private future caller must
/// never publish before exact known committed durable source image.
pub(crate) fn positive_packets(
    expected: &ExpectedDailyClaim,
    row: &CharacterRecord,
    created: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    if expected.owner != row.account_id || expected.role != row.id || expected.created != created {
        return Err(invalid());
    }
    let unread = mailbox::unread(&expected.document, row, created)?;
    if unread != 1 || expected.panel.len() != pixel_entry::N1940_LEN {
        return Err(invalid());
    }
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..13].copy_from_slice(&REQUEST);
    let message = format!("{TITLE} · 复古像素碎片 ×40 已寄到「{}」邮箱", row.name);
    let mut out = vec![packet(0, 99, unread.to_le_bytes().to_vec())];
    out.extend(feedback(&message)?);
    out.push(packet(0, 1940, expected.panel.clone()));
    out.push(packet(1, 680, ack));
    out.push(packet(
        0,
        488,
        activity_body("像素勇士大创造 · 像素城镇金币 +500，已存入城镇。", false)?,
    ));
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_first_daily_side_request_only() {
        assert!(exact_request(&REQUEST));
        for (offset, replacement) in [(0, 0x58), (4, 3), (8, 1), (11, 1)] {
            let mut changed = REQUEST;
            changed[offset] = replacement;
            assert!(!exact_request(&changed));
        }
        assert!(!exact_request(&REQUEST[..11]));
    }
    #[test]
    fn exact_claimed_archive_read_only_whole_owner_image() -> Result<(), StoreError> {
        // Pure source shape fixture only, not a real owner or timer proof.
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture_owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({"grow_type":1}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let now = 1_800_000_000i64;
        let day = service_day(now)?;
        let mut book = crate::festival::NativeFestivalCatalog::pinned()?.normalize_account(None)?;
        book["Town601"]["Version"] = json!(1);
        book["Pixel"]["Day"] = json!(day);
        book["Pixel"]["Revision"] = json!(1);
        book["Pixel"]["LastConnect"] = json!(day);
        book["Pixel"]["PixelBossMask"] = json!(0);
        book["Pixel"]["Today"] = json!({"0":1,"3":0});
        book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        let mut doc = mailbox::default_document();
        doc["Festivals"][row.account_id.as_str()] = book;
        let prior = JourneyDocument {
            revision: 2,
            document: Some(doc),
        };
        let expected =
            expected_daily_claim(&prior, &row, day, now, now, &REQUEST)?.ok_or_else(invalid)?;
        let saved = JourneyDocument {
            revision: 3,
            document: Some(expected.document().clone()),
        };
        let raw = saved.document.as_ref().ok_or_else(invalid)?;
        assert!(exact_claimed_archive(raw, &row, now));
        assert_eq!(
            exact_claimed_projection(&saved, &row, day, now)?.as_deref(),
            Some(expected.panel())
        );
        let mut changed = raw.clone();
        changed["Mails"][0]["Items"][0]["Claimed"] = json!(true);
        assert!(!exact_claimed_archive(&changed, &row, now));
        changed = raw.clone();
        changed["Mails"][0]["Items"][0]["Count"] = json!(41);
        assert!(!exact_claimed_archive(&changed, &row, now));
        changed = raw.clone();
        changed["Festivals"]["other_owner"] = json!({});
        assert!(!exact_claimed_archive(&changed, &row, now));
        assert!(!exact_claimed_archive(raw, &row, now + 86400));
        // The existing generic mail catalog must not silently add an A144
        // attachment collection route to this unclaimed-archive scope.
        assert!(crate::plain_material_catalog::mail_lookup(i64::from(ITEM)).is_none());
        Ok(())
    }
}
