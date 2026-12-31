//! Selected-schema startup realm consistency check, not a readiness grant.
//! No migration, account read, writer, listener or route authorization.
use super::{NativeMysqlStore, StoreError};
use crate::{
    stage_cap_account_view::{REALM_KEY, new_account::validate_configured_realm},
    stage_launch_config::LaunchConfig,
};
use mysql::{params, prelude::Queryable};

type RealmRow = (String, i64, Option<String>);

fn compare_read(
    config: &LaunchConfig,
    read: Result<Vec<RealmRow>, StoreError>,
) -> Result<(), StoreError> {
    let rows = read?;
    let observation = match rows.as_slice() {
        [] => None,
        [(key, revision, Some(payload))] => Some((key.as_str(), *revision, payload.as_str())),
        // An oversized/null body or ambiguous observation is not absence.
        _ => return Err(StoreError::InvalidRecord),
    };
    validate_configured_realm(config, observation).map_err(|_| StoreError::InvalidConfig)?;
    Ok(())
}

impl NativeMysqlStore {
    /// Verify the selected schema's one exact realm record against the
    /// immutable local launch config. A failed read never means legacy.
    /// This read-only check is separate from live startup readiness.
    pub fn check_launch_realm_consistency(&self) -> Result<(), StoreError> {
        let mut connection = Self::connection(&self.config)?;
        // Ask only for the expected indexed key. The validator additionally
        // checks the returned key literally, so a collation-matched alias
        // cannot be mistaken for a missing historical realm. Bound payload
        // before transport; do not retrieve any other document or account.
        let read: Result<Vec<RealmRow>, StoreError> = connection
            .exec(
                "SELECT document_key,revision,CASE WHEN OCTET_LENGTH(payload)<=4096 THEN payload ELSE NULL END FROM cn100_documents WHERE document_key=:key LIMIT 2",
                params! {"key"=>REALM_KEY},
            )
            .map_err(|_| StoreError::Unavailable);
        compare_read(self.launch_config(), read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_launch_config::parse_local_launch_config;

    const STAGED90: &[u8] = br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":90,"rules":[]}"#;
    const REALM90: &str = r#"{"schema_version":1,"rule_version":1,"release_highest":90}"#;

    fn row(key: &str, revision: i64, raw: Option<&str>) -> RealmRow {
        (key.to_owned(), revision, raw.map(str::to_owned))
    }

    #[test]
    fn only_exact_read_absence_is_historical() {
        let historical = parse_local_launch_config(None).unwrap();
        let staged = parse_local_launch_config(Some(STAGED90)).unwrap();
        assert_eq!(compare_read(&historical, Ok(vec![])), Ok(()));
        assert_eq!(
            compare_read(&historical, Err(StoreError::Unavailable)),
            Err(StoreError::Unavailable)
        );
        assert_eq!(
            compare_read(&historical, Ok(vec![row(REALM_KEY, 1, Some(REALM90))])),
            Err(StoreError::InvalidConfig)
        );
        assert_eq!(
            compare_read(&staged, Ok(vec![])),
            Err(StoreError::InvalidConfig)
        );
        assert_eq!(
            compare_read(&staged, Ok(vec![row(REALM_KEY, 1, Some(REALM90))])),
            Ok(())
        );
        // Matching config/realm is only consistency, not live readiness.
        assert!(staged.require_live_startup_ready().is_err());
    }

    #[test]
    fn malformed_oversized_alias_or_ambiguous_read_does_not_fall_back() {
        let historical = parse_local_launch_config(None).unwrap();
        let staged = parse_local_launch_config(Some(STAGED90)).unwrap();
        for bad in [
            row("CAP/REALM/V1", 1, Some(REALM90)),
            row(REALM_KEY, -1, Some(REALM90)),
            row(REALM_KEY, 1, Some("{}")),
            row(
                REALM_KEY,
                1,
                Some(r#"{"schema_version":1,"rule_version":1,"release_highest":86}"#),
            ),
        ] {
            assert_eq!(
                compare_read(&staged, Ok(vec![bad.clone()])),
                Err(StoreError::InvalidConfig)
            );
            assert_eq!(
                compare_read(&historical, Ok(vec![bad])),
                Err(StoreError::InvalidConfig)
            );
        }
        for config in [&historical, &staged] {
            assert_eq!(
                compare_read(config, Ok(vec![row(REALM_KEY, 1, None)])),
                Err(StoreError::InvalidRecord)
            );
            assert_eq!(
                compare_read(
                    config,
                    Ok(vec![
                        row(REALM_KEY, 1, Some(REALM90)),
                        row(REALM_KEY, 1, Some(REALM90)),
                    ])
                ),
                Err(StoreError::InvalidRecord)
            );
            assert_eq!(
                compare_read(config, Err(StoreError::Unavailable)),
                Err(StoreError::Unavailable)
            );
        }
    }
}
