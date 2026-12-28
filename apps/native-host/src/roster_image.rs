//! Account roster display preference in the factory gallery profile. A choice
//! never establishes ownership, extends a deadline, or grants a background.
use crate::{journey::NativeJourneyCatalog, store::StoreError};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RosterImages {
    pub group: u8,
    pub number: u16,
    pub destiny_until: i64,
    pub forest: bool,
}
impl RosterImages {
    pub(crate) fn read(saved: Option<&Value>) -> Result<Self, StoreError> {
        let saved = saved.filter(|value| !value.is_null());
        if saved.is_some_and(|value| !value.is_object()) {
            return Err(StoreError::InvalidRecord);
        }
        let int = |key: &str| {
            saved
                .and_then(|value| value.get(key))
                .map_or(Some(0), Value::as_i64)
                .ok_or(StoreError::InvalidRecord)
        };
        Ok(Self {
            group: u8::try_from(int("RosterImageGroup")?).map_err(|_| StoreError::InvalidRecord)?,
            number: u16::try_from(int("RosterImageNumber")?)
                .map_err(|_| StoreError::InvalidRecord)?,
            destiny_until: int("DestinyImageUntil")?,
            forest: saved
                .and_then(|value| value.get("HasForestImage"))
                .map_or(Some(false), Value::as_bool)
                .ok_or(StoreError::InvalidRecord)?,
        })
    }
    fn destiny(self, now: i64) -> bool {
        self.destiny_until > now && self.destiny_until <= i64::from(i32::MAX)
    }
    pub(crate) fn can_select(self, group: u8, number: u16, now: i64) -> bool {
        (group == 0 && number <= 5)
            || (group == 1 && ((number == 5 && self.destiny(now)) || (number == 8 && self.forest)))
    }
    pub(crate) fn body(self, now: i64) -> Vec<u8> {
        let mut body = vec![0; 4];
        if self.can_select(self.group, self.number, now) {
            body[0] = self.group;
            body[1..3].copy_from_slice(&self.number.to_le_bytes());
        }
        for (number, end, include) in [
            (5u16, self.destiny_until as i32, self.destiny(now)),
            (8u16, i32::MAX, self.forest),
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
/// One preference edit in the already-authorized owner namespace. The
/// request carries only a group and image number, never an account or item.
pub(crate) fn plan(
    saved: Option<&Value>,
    owner: &str,
    body: &[u8],
    now: i64,
) -> Result<Option<Value>, StoreError> {
    if owner.is_empty() || body.len() != 3 {
        return Ok(None);
    }
    let group = body[0];
    let number = u16::from_le_bytes([body[1], body[2]]);
    let catalog = NativeJourneyCatalog::pinned()?;
    let mut document = catalog.document(saved)?;
    let mut festival = catalog.festival(&document, owner)?;
    let old = RosterImages::read(Some(&festival))?;
    if !old.can_select(group, number, now) || (old.group == group && old.number == number) {
        return Ok(None);
    }
    festival["RosterImageGroup"] = json!(group);
    festival["RosterImageNumber"] = json!(number);
    document["Festivals"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(owner.to_owned(), festival);
    // Every successful Source ApplyAuctionChange retains only the latest
    // 2000 history entries; an invalid or duplicate preference never trims.
    let history = document["History"]
        .as_array_mut()
        .ok_or(StoreError::InvalidRecord)?;
    if history.len() > 2000 {
        history.drain(..history.len() - 2000);
    }
    Ok(Some(document))
}
pub(crate) fn view(saved: Option<&Value>, owner: &str, now: i64) -> Result<Vec<u8>, StoreError> {
    RosterImages::read(
        saved
            .and_then(|doc| doc.get("Festivals"))
            .and_then(|festivals| festivals.get(owner)),
    )
    .map(|view| view.body(now))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roster_image_choices_require_existing_valid_ownership() {
        let owner = "owner";
        let doc = crate::mailbox::default_document();
        let owned = NativeJourneyCatalog::pinned()
            .unwrap()
            .festival(&doc, owner)
            .unwrap();
        let mut doc = doc;
        doc["Festivals"][owner] = owned.clone();
        doc["Festivals"]["other"] =
            json!({"HasForestImage":true,"RosterImageGroup":1,"RosterImageNumber":8});
        assert!(plan(Some(&doc), owner, &[1, 8, 0], 100).unwrap().is_none());
        assert!(plan(Some(&doc), owner, &[1, 5, 0], 100).unwrap().is_none());
        assert!(plan(Some(&doc), owner, &[0, 6, 0], 100).unwrap().is_none());
        assert!(plan(Some(&doc), owner, &[0, 0, 0], 100).unwrap().is_none());
        assert!(plan(Some(&doc), owner, &[0, 5], 100).unwrap().is_none());
        let saved = plan(Some(&doc), owner, &[0, 5, 0], 100).unwrap().unwrap();
        assert_eq!(view(Some(&saved), owner, 100).unwrap(), vec![0, 5, 0, 0]);
        assert_eq!(saved["Festivals"]["other"], doc["Festivals"]["other"]);
        for (key, value) in owned.as_object().unwrap() {
            if key != "RosterImageNumber" {
                assert_eq!(saved["Festivals"][owner][key], *value);
            }
        }
        assert!(
            plan(Some(&saved), owner, &[0, 5, 0], 100)
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn roster_image_expiration_hides_preference_without_mutation() {
        let doc = json!({"Festivals":{"owner":{"DestinyImageUntil":200,"HasForestImage":true,"RosterImageGroup":1,"RosterImageNumber":5}}});
        let before = view(Some(&doc), "owner", 199).unwrap();
        assert_eq!(
            before,
            vec![
                1, 5, 0, 2, 1, 5, 0, 200, 0, 0, 0, 1, 8, 0, 255, 255, 255, 127
            ]
        );
        let after = view(Some(&doc), "owner", 200).unwrap();
        assert_eq!(after, vec![0, 0, 0, 1, 1, 8, 0, 255, 255, 255, 127]);
        assert_eq!(doc["Festivals"]["owner"]["RosterImageNumber"], 5);
        assert!(
            plan(Some(&doc), "owner", &[1, 5, 0], 200)
                .unwrap()
                .is_none()
        );
        let forest = plan(Some(&doc), "owner", &[1, 8, 0], 200).unwrap().unwrap();
        assert_eq!(
            view(Some(&forest), "owner", 200).unwrap()[..4],
            [1, 8, 0, 1]
        );
        assert_eq!(forest["Festivals"]["owner"]["DestinyImageUntil"], 200);
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    #[test]
    #[ignore = "actual pinned CSharp source planner and display in focused CI"]
    fn roster_image_source_parity() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_ROSTER_IMAGES_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 16);
        let raw = |v: &Value| STANDARD.decode(v.as_str().unwrap()).unwrap();
        for case in cases {
            let mut doc = crate::mailbox::default_document();
            doc["Festivals"]["owner"] = case["Before"].clone();
            doc["Festivals"]["other"] =
                json!({"HasForestImage":true,"RosterImageGroup":1,"RosterImageNumber":8});
            let now = case["Now"].as_i64().unwrap();
            let body = raw(&case["Body"]);
            let current = RosterImages::read(Some(&case["Before"])).unwrap();
            assert_eq!(
                current.can_select(body[0], u16::from_le_bytes([body[1], body[2]]), now),
                case["Accepted"].as_bool().unwrap(),
                "{}",
                case["Name"]
            );
            assert_eq!(
                view(Some(&doc), "owner", now).unwrap(),
                raw(&case["BeforeDisplay"]),
                "{}",
                case["Name"]
            );
            let changed = plan(Some(&doc), "owner", &body, now).unwrap();
            assert_eq!(
                changed.is_some(),
                case["Changed"].as_bool().unwrap(),
                "{}",
                case["Name"]
            );
            let after = changed.as_ref().unwrap_or(&doc);
            assert_eq!(after["Festivals"]["other"], doc["Festivals"]["other"]);
            assert_eq!(
                after["Festivals"]["owner"], case["After"],
                "{}",
                case["Name"]
            );
            assert_eq!(
                view(Some(after), "owner", now).unwrap(),
                raw(&case["AfterDisplay"]),
                "{}",
                case["Name"]
            );
        }
        println!(
            "NATIVE_ROSTER_IMAGE_SOURCE_PASS cases={} factory-gallery=true",
            cases.len()
        );
    }
}
