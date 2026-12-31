//! Read-only operator migration consistency, never live startup or qualification.
//! Only aggregate counts leave the selected schema. Existing rows are never repaired.
use super::{NativeMysqlStore, StoreError};
use crate::stage_launch_config::LaunchConfig;
use dof100_domain::stage_launch_policy::StageLaunch;
use mysql::{params, prelude::Queryable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MigrationAudit {
    HistoricalClean,
    InitialStagedClean,
    Unmigrated,
    OrphanOrUnsupported,
}

type Counts = (u64, u64, u64, u64, u64, u64);

// Exact printable ASCII registration identity and JSON string metadata;
// reused by the isolated synthetic scalar checks, never by authentication.
pub(super) const OWNER_SHAPE_SQL: &str = r#"OCTET_LENGTH(a.account_id) BETWEEN 1 AND 30
                         AND NOT REGEXP_LIKE(CONVERT(a.account_id USING utf8mb4) COLLATE utf8mb4_bin, '[^!-~]', 'c')
                         AND JSON_TYPE(JSON_EXTRACT(a.snapshot_json,'$.Id'))='STRING'
                         AND BINARY JSON_UNQUOTE(JSON_EXTRACT(a.snapshot_json,'$.Id'))=BINARY a.account_id"#;

// Keep all observations within one consistent SELECT statement; no raw
// identifiers, account snapshots, document bodies or credentials are returned.
fn classify(config: &LaunchConfig, counts: Counts) -> MigrationAudit {
    let (realm_namespace, exact_realm, accounts, reserved, matched, canonical) = counts;
    match config.launch() {
        StageLaunch::Legacy if realm_namespace == 0 && reserved == 0 => {
            MigrationAudit::HistoricalClean
        }
        StageLaunch::Staged { .. }
            if realm_namespace == 1
                && exact_realm == 1
                && canonical <= matched
                && matched <= accounts
                && reserved == matched
                && canonical == matched =>
        {
            if matched == accounts {
                MigrationAudit::InitialStagedClean
            } else {
                MigrationAudit::Unmigrated
            }
        }
        _ => MigrationAudit::OrphanOrUnsupported,
    }
}

fn canonical_initial_template() -> Result<(String, String), StoreError> {
    // Exact current initializer serialization, with an isolated owner marker.
    // The only substitution happens inside SQL from its indexed account key.
    let owner = "cap_stage_template";
    let empty = serde_json::json!({
        "fame":null,"recovery":null,"rounds":[],
        "final_since":null,"accepted":null,"final_round":null
    });
    let payload = serde_json::json!({
        "schema_version":1,"rule_version":1,"owner_id":owner,
        "chain86":empty.clone(),"chain90":empty
    });
    let raw = serde_json::to_string(&payload).map_err(|_| StoreError::InvalidRecord)?;
    let marker = serde_json::to_string(owner).map_err(|_| StoreError::InvalidRecord)?;
    let (prefix, suffix) = raw.split_once(&marker).ok_or(StoreError::InvalidRecord)?;
    if suffix.contains(&marker) {
        return Err(StoreError::InvalidRecord);
    }
    Ok((prefix.to_owned(), suffix.to_owned()))
}

impl NativeMysqlStore {
    /// Selected-schema operator audit. An advanced payload (even apparently
    /// well formed), unsupported namespace/version, orphan, alias, or invalid
    /// realm is not a canonical initial-stage observation.
    /// No caller is installed in startup, registration, or current gameplay.
    pub(crate) fn audit_initial_stage_migration(&self) -> Result<MigrationAudit, StoreError> {
        let config = self.launch_config();
        let realm_raw = match config.launch() {
            StageLaunch::Legacy => String::new(),
            StageLaunch::Staged { release_highest } => {
                format!(
                    r#"{{"schema_version":1,"rule_version":1,"release_highest":{}}}"#,
                    release_highest.max_level()
                )
            }
        };
        let (prefix, suffix) = canonical_initial_template()?;
        let mut connection = Self::connection(&self.config)?;
        let counts: Counts = connection
            .exec_first(
                format!(r#"SELECT
                    (SELECT COUNT(*) FROM cn100_documents WHERE LOWER(document_key) LIKE 'cap/realm/%'),
                    (SELECT COUNT(*) FROM cn100_documents
                       WHERE BINARY document_key=BINARY 'cap/realm/v1'
                         AND revision=1 AND BINARY payload=BINARY :realm),
                    (SELECT COUNT(*) FROM cn100_accounts),
                    (SELECT COUNT(*) FROM cn100_documents WHERE LOWER(document_key) LIKE 'cap/account/%'),
                    (SELECT COUNT(*) FROM cn100_accounts a JOIN cn100_documents d
                       ON BINARY d.document_key=BINARY CONCAT('cap/account/v1/',LOWER(SHA2(a.account_id,256)))),
                    (SELECT COUNT(*) FROM cn100_accounts a JOIN cn100_documents d
                       ON BINARY d.document_key=BINARY CONCAT('cap/account/v1/',LOWER(SHA2(a.account_id,256)))
                       WHERE d.revision=1 AND {OWNER_SHAPE_SQL}
                         AND BINARY d.payload=BINARY CONCAT(:prefix,JSON_QUOTE(a.account_id),:suffix))"#),
                params! {"realm"=>realm_raw,"prefix"=>prefix,"suffix"=>suffix},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        Ok(classify(config, counts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_launch_config::parse_local_launch_config;

    #[test]
    fn initial_migration_aggregate_classification() {
        let historical = parse_local_launch_config(None).unwrap();
        let staged = parse_local_launch_config(Some(br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":90,"rules":[]}"#)).unwrap();
        assert_eq!(
            classify(&historical, (0, 0, 17, 0, 0, 0)),
            MigrationAudit::HistoricalClean
        );
        assert_eq!(
            classify(&historical, (0, 0, 17, 1, 0, 0)),
            MigrationAudit::OrphanOrUnsupported
        );
        assert_eq!(
            classify(&staged, (1, 1, 0, 0, 0, 0)),
            MigrationAudit::InitialStagedClean
        );
        assert_eq!(
            classify(&staged, (1, 1, 2, 2, 2, 2)),
            MigrationAudit::InitialStagedClean
        );
        assert_eq!(
            classify(&staged, (1, 1, 2, 1, 1, 1)),
            MigrationAudit::Unmigrated
        );
        for counts in [
            (0, 0, 2, 2, 2, 2),
            (1, 0, 2, 2, 2, 2),
            (2, 1, 2, 2, 2, 2),
            (1, 1, 2, 3, 2, 2),
            (1, 1, 2, 2, 2, 1),
        ] {
            assert_eq!(
                classify(&staged, counts),
                MigrationAudit::OrphanOrUnsupported
            );
        }
    }
}
