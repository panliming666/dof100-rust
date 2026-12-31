//! Offline operator inventory validation. Descriptive identities only.
//! The fixed C# ChannelTable consumes an operator-provided source inventory.
//! No endpoints, sockets, channel activation, membership, authentication,
//! route or gameplay permissions are modeled.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read, path::Path};

const MAX_BYTES: usize = 256 * 1024;
const MAX_IDENTITIES: usize = 2048;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(deny_unknown_fields)]
struct Identity {
    group: u32,
    id: u32,
    kind: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceInventory {
    schema_version: u32,
    source_commit: String,
    identities: Vec<Identity>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OperatorSelection {
    schema_version: u32,
    source_commit: String,
    source_sha256: String,
    identities: Vec<Identity>,
}

/// Independent reviewed local source identity and artifact digest.
/// These must come from operator review, not the input files themselves.
pub struct ReviewedSourcePin<'a> {
    pub source_commit: &'a str,
    pub artifact_sha256: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelInventoryError {
    MissingIndependentInput,
    InvalidFingerprint,
    SourceMismatch,
    Malformed,
    UnsupportedSchema,
    EmptyOrOversized,
    DuplicateIdentity,
    UnknownIdentity,
    InputUnavailable,
}

/// An aggregate offline result, intentionally exposing no identities or
/// capability to create a channel or run a service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelInventoryAudit {
    LegacySingle,
    ExplicitDormant { selected_count: usize },
}

fn lower_hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn validate_identity_list(items: &[Identity]) -> Result<(), ChannelInventoryError> {
    if items.is_empty() || items.len() > MAX_IDENTITIES {
        return Err(ChannelInventoryError::EmptyOrOversized);
    }
    let mut keys = BTreeSet::new();
    for item in items {
        // Group and channel identity is the key; a changed kind does not
        // create a second legitimate identity.
        if !keys.insert((item.group, item.id)) {
            return Err(ChannelInventoryError::DuplicateIdentity);
        }
    }
    Ok(())
}

/// Explicit selections are checked against the exact independently reviewed
/// source artifact, never inferred from current gameplay or client data.
/// No supplied configuration preserves the original singleton product mode.
pub fn audit_local_channel_inventory(
    source_bytes: Option<&[u8]>,
    selection_bytes: Option<&[u8]>,
    pin: Option<ReviewedSourcePin<'_>>,
) -> Result<ChannelInventoryAudit, ChannelInventoryError> {
    use ChannelInventoryError::*;
    let (source, selection, pin) = match (source_bytes, selection_bytes, pin) {
        (None, None, None) => return Ok(ChannelInventoryAudit::LegacySingle),
        (Some(source), Some(selection), Some(pin)) => (source, selection, pin),
        _ => return Err(MissingIndependentInput),
    };
    if source.is_empty()
        || selection.is_empty()
        || source.len() > MAX_BYTES
        || selection.len() > MAX_BYTES
    {
        return Err(EmptyOrOversized);
    }
    if !lower_hex(pin.source_commit, 40) || !lower_hex(pin.artifact_sha256, 64) {
        return Err(InvalidFingerprint);
    }
    if format!("{:x}", Sha256::digest(source)) != pin.artifact_sha256 {
        return Err(SourceMismatch);
    }
    let source: SourceInventory = serde_json::from_slice(source).map_err(|_| Malformed)?;
    let selection: OperatorSelection = serde_json::from_slice(selection).map_err(|_| Malformed)?;
    if source.schema_version != 1 || selection.schema_version != 1 {
        return Err(UnsupportedSchema);
    }
    if source.source_commit != pin.source_commit
        || selection.source_commit != pin.source_commit
        || selection.source_sha256 != pin.artifact_sha256
    {
        return Err(SourceMismatch);
    }
    validate_identity_list(&source.identities)?;
    validate_identity_list(&selection.identities)?;
    let known: BTreeSet<_> = source.identities.into_iter().collect();
    if selection
        .identities
        .iter()
        .any(|item| !known.contains(item))
    {
        return Err(UnknownIdentity);
    }
    Ok(ChannelInventoryAudit::ExplicitDormant {
        selected_count: selection.identities.len(),
    })
}

/// Reads only the two explicitly selected local metadata files, bounded before
/// parsing. No file path or data content is included in exported errors.
pub fn load_local_channel_inventory(
    source_path: Option<&Path>,
    selection_path: Option<&Path>,
    pin: Option<ReviewedSourcePin<'_>>,
) -> Result<ChannelInventoryAudit, ChannelInventoryError> {
    use ChannelInventoryError::*;
    let (source_path, selection_path, pin) = match (source_path, selection_path, pin) {
        (None, None, None) => return audit_local_channel_inventory(None, None, None),
        (Some(source), Some(selection), Some(pin)) => (source, selection, pin),
        _ => return Err(MissingIndependentInput),
    };
    fn read_bounded(path: &Path) -> Result<Vec<u8>, ChannelInventoryError> {
        if !path.is_absolute()
            || !std::fs::symlink_metadata(path)
                .map_err(|_| InputUnavailable)?
                .file_type()
                .is_file()
        {
            return Err(InputUnavailable);
        }
        let file = std::fs::File::open(path).map_err(|_| InputUnavailable)?;
        if !file.metadata().map_err(|_| InputUnavailable)?.is_file() {
            return Err(InputUnavailable);
        }
        let mut bytes = Vec::new();
        file.take((MAX_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| InputUnavailable)?;
        if bytes.len() > MAX_BYTES {
            return Err(EmptyOrOversized);
        }
        Ok(bytes)
    }
    let source = read_bounded(source_path)?;
    let selection = read_bounded(selection_path)?;
    audit_local_channel_inventory(Some(&source), Some(&selection), Some(pin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const COMMIT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    fn fixture(
        source: serde_json::Value,
        selection: serde_json::Value,
    ) -> Result<ChannelInventoryAudit, ChannelInventoryError> {
        let source = serde_json::to_vec(
            &json!({"schema_version":1,"source_commit":COMMIT,"identities":source}),
        )
        .unwrap();
        let sha = format!("{:x}", Sha256::digest(&source));
        let selection = serde_json::to_vec(&json!({"schema_version":1,"source_commit":COMMIT,"source_sha256":sha,"identities":selection})).unwrap();
        audit_local_channel_inventory(
            Some(&source),
            Some(&selection),
            Some(ReviewedSourcePin {
                source_commit: COMMIT,
                artifact_sha256: &sha,
            }),
        )
    }

    #[test]
    fn absent_is_legacy_and_partial_explicit_fails() {
        assert_eq!(
            audit_local_channel_inventory(None, None, None),
            Ok(ChannelInventoryAudit::LegacySingle)
        );
        assert_eq!(
            load_local_channel_inventory(None, None, None),
            Ok(ChannelInventoryAudit::LegacySingle)
        );
        assert_eq!(
            audit_local_channel_inventory(Some(b"{}"), None, None),
            Err(ChannelInventoryError::MissingIndependentInput)
        );
    }

    #[test]
    fn known_explicit_is_dormant_only() {
        let one = json!({"group":12,"id":1,"kind":101});
        let two = json!({"group":12,"id":2,"kind":102});
        assert_eq!(
            fixture(json!([one, two.clone()]), json!([two])),
            Ok(ChannelInventoryAudit::ExplicitDormant { selected_count: 1 })
        );
    }

    #[test]
    fn empty_duplicate_and_unknown_are_rejected() {
        let a = json!({"group":12,"id":1,"kind":101});
        let changed = json!({"group":12,"id":1,"kind":102});
        assert_eq!(
            fixture(json!([a.clone()]), json!([])),
            Err(ChannelInventoryError::EmptyOrOversized)
        );
        assert_eq!(
            fixture(json!([a.clone(), changed.clone()]), json!([a.clone()])),
            Err(ChannelInventoryError::DuplicateIdentity)
        );
        assert_eq!(
            fixture(json!([a.clone()]), json!([a.clone(), changed.clone()])),
            Err(ChannelInventoryError::DuplicateIdentity)
        );
        assert_eq!(
            fixture(json!([a]), json!([changed])),
            Err(ChannelInventoryError::UnknownIdentity)
        );
    }

    #[test]
    fn wrong_independent_artifact_rejects_before_parsing() {
        assert_eq!(
            audit_local_channel_inventory(
                Some(b"{}"),
                Some(b"{}"),
                Some(ReviewedSourcePin {
                    source_commit: COMMIT,
                    artifact_sha256: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
                })
            ),
            Err(ChannelInventoryError::SourceMismatch)
        );
    }

    #[test]
    fn unknown_fields_and_duplicate_json_keys_rejected() {
        let a = json!({"group":12,"id":1,"kind":101});
        let extra = json!({"group":12,"id":1,"kind":101,"unexpected":true});
        assert_eq!(
            fixture(json!([a]), json!([extra])),
            Err(ChannelInventoryError::Malformed)
        );
        assert!(
            serde_json::from_str::<Identity>(r#"{"group":12,"group":13,"id":1,"kind":101}"#)
                .is_err()
        );
    }
}
