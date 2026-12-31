//! Versioned, read-only continuity contract for a future explicitly new staged realm.
//! The existing v1 realm record stays mandatory. This module does not write either
//! document, migrate old realms, confer readiness or change the startup boundary.
use super::{LaunchConfig, RawRule};
use crate::stage_cap_account_view::{REALM_KEY, new_account::validate_configured_realm};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub const COMPANION_KEY: &str = "cap/realm-manifest/v1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ManifestCommitment {
    schema_version: u32,
    rule_version: u32,
    catalog_version: u8,
    release_highest: u8,
    digest: String,
}

pub(super) fn commitment(
    schema_version: u32,
    rule_version: u32,
    catalog_version: u8,
    release_highest: u8,
    rules: &[RawRule],
) -> Result<ManifestCommitment, serde_json::Error> {
    // v1 canonical contract: already typed rows serialized using the declared
    // field layout, sorted lexicographically by bytes; domain and length
    // framing distinguish each rule, and input order/JSON whitespace do not.
    // A digest is only config identity, not proof of a historical catalog.
    let mut rows = rules
        .iter()
        .map(serde_json::to_vec)
        .collect::<Result<Vec<_>, _>>()?;
    rows.sort_unstable();
    let mut hash = Sha256::new();
    hash.update(b"cn100-stage-manifest-commitment-v1\0");
    hash.update(schema_version.to_be_bytes());
    hash.update(rule_version.to_be_bytes());
    hash.update([catalog_version, release_highest]);
    hash.update((rows.len() as u64).to_be_bytes());
    for row in rows {
        hash.update((row.len() as u64).to_be_bytes());
        hash.update(row);
    }
    Ok(ManifestCommitment {
        schema_version,
        rule_version,
        catalog_version,
        release_highest,
        digest: format!("{:x}", hash.finalize()),
    })
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Companion {
    schema_version: u32,
    realm_schema_version: u32,
    realm_revision: i64,
    rule_version: u32,
    catalog_version: u8,
    release_highest: u8,
    manifest_sha256: String,
}

fn companion(c: &ManifestCommitment) -> Companion {
    Companion {
        schema_version: 1,
        realm_schema_version: c.schema_version,
        realm_revision: 1,
        rule_version: c.rule_version,
        catalog_version: c.catalog_version,
        release_highest: c.release_highest,
        manifest_sha256: c.digest.clone(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContinuityError {
    HistoricalConfiguration,
    InvalidRealm,
    MissingCompanion,
    InvalidCompanion,
}

/// Expected record bodies only, for an explicitly new empty realm. Any future
/// store initializer must independently prove emptiness and atomically insert
/// BOTH exact keys at native revision1. The existing historical consistency
/// check must never be bypassed or v1 replaced by a companion alone.
pub fn expected_new_realm(config: &LaunchConfig) -> Result<(Value, Value), ContinuityError> {
    let c = config
        .continuity
        .as_ref()
        .ok_or(ContinuityError::HistoricalConfiguration)?;
    let realm = json!({
        "schema_version":c.schema_version,
        "rule_version":c.rule_version,
        "release_highest":c.release_highest,
    });
    let record =
        serde_json::to_value(companion(c)).map_err(|_| ContinuityError::InvalidCompanion)?;
    Ok((realm, record))
}

/// Verify both independently read durable records. A successful comparison
/// means only that the stored configuration commitment matches; it is NOT
/// startup readiness, account ownership, eligibility or a stage grant. The
/// future reader must obtain the exact indexed bounded records from its own
/// configured store in one locked transaction; no caller-supplied observations
/// may be trusted by a gameplay or startup boundary.
pub fn verify_new_realm_continuity(
    config: &LaunchConfig,
    realm: Option<(&str, i64, &str)>,
    record: Option<(&str, i64, &str)>,
) -> Result<(), ContinuityError> {
    let c = config
        .continuity
        .as_ref()
        .ok_or(ContinuityError::HistoricalConfiguration)?;
    let validated =
        validate_configured_realm(config, realm).map_err(|_| ContinuityError::InvalidRealm)?;
    if validated != Some((1, c.rule_version)) || realm.map(|r| r.0) != Some(REALM_KEY) {
        return Err(ContinuityError::InvalidRealm);
    }
    let (key, revision, raw) = record.ok_or(ContinuityError::MissingCompanion)?;
    if key != COMPANION_KEY || revision != 1 || raw.len() > 4096 {
        return Err(ContinuityError::InvalidCompanion);
    }
    let actual: Companion =
        serde_json::from_str(raw).map_err(|_| ContinuityError::InvalidCompanion)?;
    if actual != companion(c) {
        return Err(ContinuityError::InvalidCompanion);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_launch_config::parse_local_launch_config;

    fn config(release: u8, rules: &str) -> LaunchConfig {
        let raw = format!(
            r#"{{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":{release},"rules":{rules}}}"#
        );
        parse_local_launch_config(Some(raw.as_bytes())).unwrap()
    }

    const A: &str = r#"{"key":{"kind":"ordinary_base","dungeon":3},"required_stage":86}"#;
    const B: &str = r#"{"key":{"kind":"quest_offer","quest":4873},"required_stage":90}"#;

    #[test]
    fn canonical_commitment_reorders_only_whole_typed_rules() {
        let first = config(90, &format!("[{A},{B}]"));
        let reordered = config(90, &format!("[ {B} , {A} ]"));
        let changed = config(90, &format!("[{A}]"));
        let other_release = config(86, &format!("[{A},{B}]"));
        assert_eq!(expected_new_realm(&first), expected_new_realm(&reordered));
        let (_, record) = expected_new_realm(&first).unwrap();
        assert_ne!(record, expected_new_realm(&changed).unwrap().1);
        assert_ne!(record, expected_new_realm(&other_release).unwrap().1);
        assert!(first.require_live_startup_ready().is_err());
    }

    #[test]
    fn exact_pair_matches_but_v1_only_or_malformed_never_does() {
        let cfg = config(86, "[]");
        let (realm, record) = expected_new_realm(&cfg).unwrap();
        let realm = realm.to_string();
        let record = record.to_string();
        let before = Some((REALM_KEY, 1, realm.as_str()));
        let exact = Some((COMPANION_KEY, 1, record.as_str()));
        assert_eq!(verify_new_realm_continuity(&cfg, before, exact), Ok(()));
        assert_eq!(
            verify_new_realm_continuity(&cfg, before, None),
            Err(ContinuityError::MissingCompanion)
        );
        assert_eq!(
            verify_new_realm_continuity(&cfg, None, exact),
            Err(ContinuityError::InvalidRealm)
        );
        assert!(verify_new_realm_continuity(&config(90, "[]"), before, exact).is_err());
        assert!(verify_new_realm_continuity(&cfg, Some((REALM_KEY, 2, &realm)), exact).is_err());
        assert!(
            verify_new_realm_continuity(&cfg, before, Some((COMPANION_KEY, 2, &record))).is_err()
        );
        assert!(
            verify_new_realm_continuity(&cfg, before, Some(("CAP/REALM-MANIFEST/V1", 1, &record)))
                .is_err()
        );
        for (field, replacement) in [
            ("manifest_sha256", json!("invalid")),
            ("schema_version", json!(2)),
            ("catalog_version", json!(2)),
            ("rule_version", json!(2)),
            ("realm_revision", json!(2)),
            ("release_highest", json!(90)),
        ] {
            let mut bad: Value = serde_json::from_str(&record).unwrap();
            bad[field] = replacement;
            let bad = bad.to_string();
            assert!(
                verify_new_realm_continuity(&cfg, before, Some((COMPANION_KEY, 1, &bad))).is_err()
            );
        }
        let duplicate = record.replacen(
            "\"schema_version\":1",
            "\"schema_version\":1,\"schema_version\":1",
            1,
        );
        assert!(
            verify_new_realm_continuity(&cfg, before, Some((COMPANION_KEY, 1, &duplicate)))
                .is_err()
        );
        let historical = parse_local_launch_config(None).unwrap();
        assert_eq!(
            expected_new_realm(&historical),
            Err(ContinuityError::HistoricalConfiguration)
        );
        assert_eq!(
            verify_new_realm_continuity(&historical, before, exact),
            Err(ContinuityError::HistoricalConfiguration)
        );
        assert!(historical.require_live_startup_ready().is_ok());
    }
}
