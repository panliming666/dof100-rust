//! Offline, lossless validation of derived worldmap prerequisite metadata.
//! This module neither interprets quest sentinels nor decides gameplay admission.

use serde::Deserialize;
use std::collections::BTreeSet;

const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub(crate) enum NativeToken {
    Integer(i32),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PrerequisiteEntry {
    pub dungeon_id: i32,
    // Explicit null is distinct from all integers, including negative sentinels.
    #[serde(deserialize_with = "required_nullable")]
    pub required_quest_id: Option<i32>,
}

fn required_nullable<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct WorldmapRecord {
    pub worldmap_id: i32,
    pub path: String,
    #[serde(deserialize_with = "required_nullable")]
    pub name: Option<String>,
    pub entries: Vec<PrerequisiteEntry>,
    pub native_dungeon_sections: Vec<Vec<NativeToken>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct WorldmapExport {
    pub schema_version: u32,
    pub source_sha256: String,
    pub note: String,
    pub worldmaps: Vec<WorldmapRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InvalidWorldmapExport;

fn projected(
    sections: &[Vec<NativeToken>],
) -> Result<Vec<PrerequisiteEntry>, InvalidWorldmapExport> {
    if sections.is_empty() {
        return Err(InvalidWorldmapExport);
    }
    let mut entries = Vec::new();
    for section in sections {
        if section
            .iter()
            .any(|t| matches!(t, NativeToken::Text(s) if s.is_empty()))
        {
            return Err(InvalidWorldmapExport);
        }
        let mut items = section.iter();
        while let Some(token) = items.next() {
            let NativeToken::Integer(dungeon_id) = token else {
                return Err(InvalidWorldmapExport);
            };
            if *dungeon_id <= 0 {
                return Err(InvalidWorldmapExport);
            }
            let required_quest_id = match items.next().ok_or(InvalidWorldmapExport)? {
                NativeToken::Integer(q) => Some(*q),
                NativeToken::Text(_) => None,
            };
            entries.push(PrerequisiteEntry {
                dungeon_id: *dungeon_id,
                required_quest_id,
            });
            // Preserve the raw tail, but do not interpret the complex native layout.
            if required_quest_id.is_none() {
                break;
            }
        }
    }
    Ok(entries)
}

/// Decode and verify metadata only. Paths remain inert labels. A successful
/// validation is not a gameplay authorization, resource provenance, or route.
pub(crate) fn decode(raw: &[u8]) -> Result<WorldmapExport, InvalidWorldmapExport> {
    if raw.len() > MAX_INPUT_BYTES {
        return Err(InvalidWorldmapExport);
    }
    let doc: WorldmapExport = serde_json::from_slice(raw).map_err(|_| InvalidWorldmapExport)?;
    if doc.schema_version != 1
        || doc.source_sha256.len() != 64
        || !doc
            .source_sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(InvalidWorldmapExport);
    }
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for row in &doc.worldmaps {
        if row.worldmap_id <= 0
            || !ids.insert(row.worldmap_id)
            || row.path.is_empty()
            || !paths.insert(row.path.as_str())
            || row.name.as_deref() == Some("")
            || projected(&row.native_dungeon_sections)? != row.entries
        {
            return Err(InvalidWorldmapExport);
        }
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn fixture() -> Value {
        json!({
            "schemaVersion": 1,
            "sourceSha256": "a".repeat(64),
            "note": "synthetic",
            "worldmaps": [{
                "worldmapId": 1,
                "path": "sample.wdm",
                "name": null,
                "entries": [
                    {"dungeonId": 2, "requiredQuestId": -1},
                    {"dungeonId": 2, "requiredQuestId": -1},
                    {"dungeonId": 3, "requiredQuestId": null},
                    {"dungeonId": 9, "requiredQuestId": 55}
                ],
                "nativeDungeonSections": [[2, -1, 2, -1, 3, "complex", 4, 99], [9, 55]]
            }]
        })
    }

    fn read(v: &Value) -> Result<WorldmapExport, InvalidWorldmapExport> {
        decode(&serde_json::to_vec(v).unwrap())
    }

    #[test]
    fn preserves_exact_metadata_and_opaque_tail() {
        let doc = read(&fixture()).unwrap();
        let row = &doc.worldmaps[0];
        assert_eq!(row.entries.len(), 4);
        assert_eq!(row.entries[0], row.entries[1]);
        assert_eq!(row.entries[0].required_quest_id, Some(-1));
        assert_eq!(row.entries[2].required_quest_id, None);
        assert_eq!(row.entries[3].required_quest_id, Some(55));
        assert_eq!(
            row.native_dungeon_sections[0][5],
            NativeToken::Text("complex".into())
        );
        assert_eq!(row.native_dungeon_sections[0][6], NativeToken::Integer(4));
        assert_eq!(row.native_dungeon_sections[0][7], NativeToken::Integer(99));
    }

    #[test]
    fn rejects_projection_loss_and_bad_shapes() {
        let mut v = fixture();
        v["worldmaps"][0]["entries"]
            .as_array_mut()
            .unwrap()
            .remove(0);
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0]["entries"]
            .as_array_mut()
            .unwrap()
            .swap(2, 3);
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0]["entries"][2]["requiredQuestId"] = json!(-1);
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0]["entries"][2]["requiredQuestId"] = json!(0);
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0]["entries"][2]
            .as_object_mut()
            .unwrap()
            .remove("requiredQuestId");
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0].as_object_mut().unwrap().remove("name");
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0]["nativeDungeonSections"][1]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0]["entries"][0]["dungeonId"] = json!(true);
        assert!(read(&v).is_err());
        let mut v = fixture();
        let duplicate = v["worldmaps"][0].clone();
        v["worldmaps"].as_array_mut().unwrap().push(duplicate);
        assert!(read(&v).is_err());
        let mut v = fixture();
        v["worldmaps"][0]["unexpected"] = json!(1);
        assert!(read(&v).is_err());
        let raw = serde_json::to_string(&fixture()).unwrap().replacen(
            r#""schemaVersion":1"#,
            r#""schemaVersion":1,"schemaVersion":1"#,
            1,
        );
        assert!(decode(raw.as_bytes()).is_err());
        assert!(decode(&vec![b' '; MAX_INPUT_BYTES + 1]).is_err());
    }
}
