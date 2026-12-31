//! Detached, read-only v1 dungeon metadata decoder.
//!
//! Descriptive data only. Neither a source digest nor a successful decode is an
//! entry grant, a runtime route, or an assertion of historical stage eligibility.
//! The source digest is supplied metadata, not a hash of the enclosing JSON.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MetadataError {
    InvalidJsonOrShape,
    UnsupportedVersion,
    InvalidSourceDigest,
    CountMismatch,
    DuplicateOrZeroDungeon,
    InvalidMetadata,
}

#[derive(Clone, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DungeonMetadataCatalog {
    schema_version: u32,
    source_sha256: String,
    registered_dungeon_count: usize,
    note: String,
    dungeons: Vec<DungeonMetadata>,
}

#[derive(Clone, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DungeonMetadata {
    pub id: u32,
    pub path: String,
    pub name: String,
    pub minimum_required_level: u32,
    #[serde(deserialize_with = "explicit_nullable")]
    pub basis_level: Option<u32>,
    pub recommended_level: Vec<u32>,
    pub dungeon_type: Vec<String>,
    pub required_item_sections: Vec<Vec<i64>>,
    pub precondition_tags: Vec<String>,
    pub worldmap_entries: Vec<WorldmapReference>,
    pub named_normal_raid: bool,
    pub challenge: bool,
    pub script_fields: BTreeMap<String, Vec<Vec<ScriptAtom>>>,
}

/// A reference as recorded in the catalog. Preserve signed sentinels and nulls;
/// a missing, zero, negative or positive value is not interpreted here.
#[derive(Clone, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldmapReference {
    pub worldmap_id: u32,
    #[serde(deserialize_with = "explicit_nullable")]
    pub required_quest_id: Option<i64>,
}

/// Source script token, retained without business interpretation.
#[derive(Clone, Eq, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum ScriptAtom {
    Integer(i64),
    Text(String),
}

fn explicit_nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

impl DungeonMetadataCatalog {
    /// Validate an in-memory private metadata document, without file, SQL or
    /// network access. Errors intentionally do not echo any row contents.
    pub fn parse_json(bytes: &[u8]) -> Result<Self, MetadataError> {
        let parsed: Self =
            serde_json::from_slice(bytes).map_err(|_| MetadataError::InvalidJsonOrShape)?;
        if parsed.schema_version != 1 {
            return Err(MetadataError::UnsupportedVersion);
        }
        let digest = parsed.source_sha256.as_bytes();
        if digest.len() != 64
            || !digest
                .iter()
                .all(|&b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(MetadataError::InvalidSourceDigest);
        }
        if parsed.registered_dungeon_count != parsed.dungeons.len() {
            return Err(MetadataError::CountMismatch);
        }
        let mut ids = BTreeSet::new();
        for row in &parsed.dungeons {
            if row.id == 0 || !ids.insert(row.id) {
                return Err(MetadataError::DuplicateOrZeroDungeon);
            }
            if row.path.is_empty()
                || row.name.is_empty()
                || row.minimum_required_level == 0
                || row.basis_level == Some(0)
                || row
                    .worldmap_entries
                    .iter()
                    .any(|reference| reference.worldmap_id == 0)
            {
                return Err(MetadataError::InvalidMetadata);
            }
            // Retain all mode tags, recommended values and references, including
            // duplicate references. A source field is not an admission policy.
        }
        Ok(parsed)
    }

    pub fn source_sha256(&self) -> &str {
        &self.source_sha256
    }

    pub fn note(&self) -> &str {
        &self.note
    }

    pub fn rows(&self) -> &[DungeonMetadata] {
        &self.dungeons
    }

    /// Metadata lookup only, not a dungeon's availability.
    pub fn by_id(&self, id: u32) -> Option<&DungeonMetadata> {
        self.dungeons.iter().find(|row| row.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn example() -> Value {
        json!({
            "schemaVersion": 1,
            "sourceSha256": "a".repeat(64),
            "registeredDungeonCount": 1,
            "note": "synthetic catalog",
            "dungeons": [{
                "id": 42,
                "path": "synthetic",
                "name": "example",
                "minimumRequiredLevel": 7,
                "basisLevel": 12,
                "recommendedLevel": [8, 14],
                "dungeonType": ["uninterpreted"],
                "requiredItemSections": [[1, -2, 3]],
                "preconditionTags": ["opaque"],
                "worldmapEntries": [
                    {"worldmapId": 4, "requiredQuestId": -1},
                    {"worldmapId": 4, "requiredQuestId": -1},
                    {"worldmapId": 4, "requiredQuestId": null},
                    {"worldmapId": 4, "requiredQuestId": 0},
                    {"worldmapId": 4, "requiredQuestId": 13}
                ],
                "namedNormalRaid": false,
                "challenge": false,
                "scriptFields": {"opaque": [[1, "sample"]]}
            }]
        })
    }

    fn parse(value: &Value) -> Result<DungeonMetadataCatalog, MetadataError> {
        DungeonMetadataCatalog::parse_json(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn detached_metadata_preserves_separate_levels_and_refs() {
        let parsed = parse(&example()).unwrap();
        let row = parsed.by_id(42).unwrap();
        assert_eq!(row.minimum_required_level, 7);
        assert_eq!(row.basis_level, Some(12));
        assert_eq!(row.recommended_level, [8, 14]);
        assert_eq!(parsed.rows().len(), 1);
        assert_eq!(row.worldmap_entries.len(), 5);
        assert_eq!(
            row.worldmap_entries
                .iter()
                .map(|r| r.required_quest_id)
                .collect::<Vec<_>>(),
            [Some(-1), Some(-1), None, Some(0), Some(13)]
        );
        assert!(row.worldmap_entries[0] == row.worldmap_entries[1]);
        assert_eq!(row.dungeon_type, ["uninterpreted"]);
        assert_eq!(row.required_item_sections, [vec![1, -2, 3]]);
        assert!(row.script_fields["opaque"][0][0] == ScriptAtom::Integer(1));
        assert!(row.script_fields["opaque"][0][1] == ScriptAtom::Text("sample".into()));
        assert!(parsed.by_id(99).is_none());
    }

    #[test]
    fn detached_metadata_nullable_or_lower_basis_is_not_minimum() {
        for basis in [Value::Null, json!(3)] {
            let mut value = example();
            value["dungeons"][0]["basisLevel"] = basis.clone();
            let parsed = parse(&value).unwrap();
            let row = parsed.by_id(42).unwrap();
            assert_eq!(row.minimum_required_level, 7);
            assert_eq!(row.basis_level.map(u64::from), basis.as_u64());
        }
    }

    #[test]
    fn detached_metadata_rejects_invalid_shape() {
        for (key, invalid) in [
            ("minimumRequiredLevel", json!(true)),
            ("basisLevel", json!("12")),
            ("dungeonType", json!(false)),
            ("worldmapEntries", json!([3])),
        ] {
            let mut value = example();
            value["dungeons"][0][key] = invalid;
            assert!(matches!(
                parse(&value),
                Err(MetadataError::InvalidJsonOrShape)
            ));
        }
        let mut value = example();
        value["dungeons"][0]
            .as_object_mut()
            .unwrap()
            .remove("basisLevel");
        assert!(matches!(
            parse(&value),
            Err(MetadataError::InvalidJsonOrShape)
        ));
        let mut value = example();
        value["dungeons"][0]["worldmapEntries"][0]
            .as_object_mut()
            .unwrap()
            .remove("requiredQuestId");
        assert!(matches!(
            parse(&value),
            Err(MetadataError::InvalidJsonOrShape)
        ));
    }

    #[test]
    fn detached_metadata_rejects_invalid_identity_and_envelope() {
        let mut value = example();
        let row = value["dungeons"][0].clone();
        value["dungeons"].as_array_mut().unwrap().push(row);
        assert!(matches!(parse(&value), Err(MetadataError::CountMismatch)));
        value["registeredDungeonCount"] = json!(2);
        assert!(matches!(
            parse(&value),
            Err(MetadataError::DuplicateOrZeroDungeon)
        ));
        let mut value = example();
        value["sourceSha256"] = json!("invalid");
        assert!(matches!(
            parse(&value),
            Err(MetadataError::InvalidSourceDigest)
        ));
        let mut value = example();
        value["schemaVersion"] = json!(2);
        assert!(matches!(
            parse(&value),
            Err(MetadataError::UnsupportedVersion)
        ));
    }
}
