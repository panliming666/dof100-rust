//! Source account roster image choice and N1767 presentation. This owns
//! selection only, not learning vouchers, Gallery mods or event entitlements.
use crate::{
    festival::NativeFestivalCatalog,
    store::{JourneyDocument, NativeMysqlStore, StoreError},
};
use serde_json::{Value, json};

struct ImageState {
    group: u8,
    number: u16,
    destiny_until: i64,
    forest: bool,
}
impl ImageState {
    fn read(festival: Option<&Value>) -> Result<Self, StoreError> {
        let number = |key: &str| {
            festival
                .and_then(|value| value.get(key))
                .map_or(Some(0), Value::as_i64)
                .ok_or(StoreError::InvalidRecord)
        };
        Ok(Self {
            group: u8::try_from(number("RosterImageGroup")?)
                .map_err(|_| StoreError::InvalidRecord)?,
            number: u16::try_from(number("RosterImageNumber")?)
                .map_err(|_| StoreError::InvalidRecord)?,
            destiny_until: number("DestinyImageUntil")?,
            forest: festival
                .and_then(|v| v.get("HasForestImage"))
                .map_or(Some(false), Value::as_bool)
                .ok_or(StoreError::InvalidRecord)?,
        })
    }
    fn destiny(&self, now: i64) -> bool {
        self.destiny_until > now && self.destiny_until <= i64::from(i32::MAX)
    }
    fn allowed(&self, group: u8, number: u16, now: i64) -> bool {
        group == 0 && number <= 5
            || group == 1 && (number == 5 && self.destiny(now) || number == 8 && self.forest)
    }
    fn body(&self, now: i64) -> Vec<u8> {
        let destiny = self.destiny(now);
        let mut body = vec![0; 4];
        if self.allowed(self.group, self.number, now) {
            body[0] = self.group;
            body[1..3].copy_from_slice(&self.number.to_le_bytes());
        }
        for (number, end, include) in [
            (5u16, self.destiny_until as i32, destiny),
            (8, i32::MAX, self.forest),
        ] {
            if include {
                body[3] += 1;
                body.push(1);
                body.extend(number.to_le_bytes());
                body.extend(end.to_le_bytes());
            }
        }
        body
    }
}
/// A chosen or expired original image is a valid ordinary archive field,
/// including an unavailable choice whose N1767 falls back to the default.
pub(crate) fn validate(festival: &Value) -> Result<(), StoreError> {
    ImageState::read(Some(festival)).map(|_| ())
}
pub(crate) fn body(document: Option<&Value>, owner: &str, now: i64) -> Result<Vec<u8>, StoreError> {
    let festival = document
        .and_then(|v| v.get("Festivals"))
        .and_then(|v| v.get(owner));
    Ok(ImageState::read(festival)?.body(now))
}
/// Source C1724 performs an independent document-only CAS. A rejected
/// revision/SQL write must retain the shared cached choice and return N1767
/// from it. The caller must never reload a newer document on this failure.
pub(crate) fn select(
    store: &NativeMysqlStore,
    cached: &JourneyDocument,
    owner: &str,
    group: u8,
    number: u16,
    now: i64,
) -> Result<Option<JourneyDocument>, StoreError> {
    let document = cached.document.as_ref().ok_or(StoreError::InvalidRecord)?;
    let festivals = document["Festivals"]
        .as_object()
        .ok_or(StoreError::InvalidRecord)?;
    let saved = festivals.get(owner).filter(|value| !value.is_null());
    let image = ImageState::read(saved)?;
    if !image.allowed(group, number, now) || (image.group, image.number) == (group, number) {
        return Ok(None);
    }
    let mut next = NativeFestivalCatalog::pinned()?.normalize_account(saved)?;
    next["RosterImageGroup"] = json!(group);
    next["RosterImageNumber"] = json!(number);
    let mut document = document.clone();
    document["Festivals"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(owner.to_owned(), next);
    match store.commit_auction_document(cached, document) {
        Ok(saved) => Ok(Some(saved)),
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => Ok(None),
        Err(error) => Err(error),
    }
}
