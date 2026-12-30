//! Explicit local native-store validation. No player record or credential is returned.
use super::{NativeMysqlConfig, NativeMysqlStore};
use mysql::{Conn, prelude::Queryable};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeDatabaseValidationError {
    Unavailable,
    InvalidSchema,
    InvalidData,
}
impl fmt::Display for NativeDatabaseValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "native database validation unavailable",
            Self::InvalidSchema => "native database validation: invalid schema",
            Self::InvalidData => "native database validation: inconsistent data",
        })
    }
}
impl Error for NativeDatabaseValidationError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeDatabaseValidationReport {
    pub accounts: u64,
    pub characters: u64,
    pub documents: u64,
}

type Failure = NativeDatabaseValidationError;
const TABLES: &str =
    "'cn100_schema','cn100_world','cn100_accounts','cn100_characters','cn100_documents'";
// Required native physical columns, without inspecting any record values.
type Column = (
    &'static str,
    &'static str,
    &'static str,
    Option<u64>,
    Option<&'static str>,
);
const REQUIRED_COLUMNS: &[Column] = &[
    ("cn100_schema", "singleton", "tinyint", None, None),
    ("cn100_schema", "version", "int", None, None),
    ("cn100_world", "singleton", "tinyint", None, None),
    ("cn100_world", "revision", "bigint", None, None),
    (
        "cn100_world",
        "globals_json",
        "longtext",
        None,
        Some("utf8mb4_bin"),
    ),
    (
        "cn100_accounts",
        "account_id",
        "varchar",
        Some(128),
        Some("utf8mb4_bin"),
    ),
    ("cn100_accounts", "ordinal_value", "int", None, None),
    (
        "cn100_accounts",
        "snapshot_json",
        "longtext",
        None,
        Some("utf8mb4_bin"),
    ),
    ("cn100_characters", "character_id", "int", None, None),
    (
        "cn100_characters",
        "account_id",
        "varchar",
        Some(128),
        Some("utf8mb4_bin"),
    ),
    ("cn100_characters", "slot_value", "int", None, None),
    (
        "cn100_characters",
        "character_name",
        "varchar",
        Some(128),
        Some("utf8mb4_bin"),
    ),
    ("cn100_characters", "ordinal_value", "int", None, None),
    (
        "cn100_characters",
        "snapshot_json",
        "longtext",
        None,
        Some("utf8mb4_bin"),
    ),
    (
        "cn100_documents",
        "document_key",
        "varchar",
        Some(128),
        Some("ascii_bin"),
    ),
    ("cn100_documents", "revision", "bigint", None, None),
    (
        "cn100_documents",
        "payload",
        "longtext",
        None,
        Some("utf8mb4_bin"),
    ),
];

fn count(sql: &mut Conn, query: &str) -> Result<u64, Failure> {
    sql.query_first(query)
        .map_err(|_| Failure::Unavailable)?
        .ok_or(Failure::Unavailable)
}

pub(super) fn schema(sql: &mut Conn) -> Result<(), Failure> {
    if count(
        sql,
        &format!(
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE() AND table_name IN ({TABLES}) AND table_type='BASE TABLE' AND engine='InnoDB'"
        ),
    )? != 5
    {
        return Err(Failure::InvalidSchema);
    }
    type ActualColumn = (
        String,
        String,
        String,
        String,
        String,
        Option<u64>,
        Option<String>,
    );
    let actual: Vec<ActualColumn> = sql
        .query(format!(
            "SELECT table_name,column_name,data_type,column_type,is_nullable,character_maximum_length,collation_name FROM information_schema.columns WHERE table_schema=DATABASE() AND table_name IN ({TABLES})"
        ))
        .map_err(|_| Failure::Unavailable)?;
    for &(table, name, datatype, length, collation) in REQUIRED_COLUMNS {
        let found = actual.iter().any(|(t, n, d, kind, nullable, len, coll)| {
            t == table
                && n == name
                && d == datatype
                && !kind.contains("unsigned")
                && nullable == "NO"
                && length.is_none_or(|expected| *len == Some(expected))
                && collation.is_none_or(|expected| coll.as_deref() == Some(expected))
        });
        if !found {
            return Err(Failure::InvalidSchema);
        }
    }

    let primary: Vec<(String, String, u64)> = sql
        .query(format!(
            "SELECT table_name,column_name,ordinal_position FROM information_schema.key_column_usage WHERE table_schema=DATABASE() AND table_name IN ({TABLES}) AND constraint_name='PRIMARY'"
        ))
        .map_err(|_| Failure::Unavailable)?;
    let expected_primary = [
        ("cn100_schema", "singleton"),
        ("cn100_world", "singleton"),
        ("cn100_accounts", "account_id"),
        ("cn100_characters", "character_id"),
        ("cn100_documents", "document_key"),
    ];
    if primary.len() != expected_primary.len()
        || expected_primary.iter().any(|&(table, name)| {
            !primary
                .iter()
                .any(|(t, n, ordinal)| t == table && n == name && *ordinal == 1)
        })
    {
        return Err(Failure::InvalidSchema);
    }
    let unique_slot = count(
        sql,
        "SELECT COUNT(*) FROM (SELECT index_name FROM information_schema.statistics WHERE table_schema=DATABASE() AND table_name='cn100_characters' AND non_unique=0 GROUP BY index_name HAVING COUNT(*)=2 AND SUM(seq_in_index=1 AND column_name='account_id')=1 AND SUM(seq_in_index=2 AND column_name='slot_value')=1) AS native_slot_keys",
    )?;
    let owner_fk = count(
        sql,
        "SELECT COUNT(*) FROM information_schema.key_column_usage WHERE table_schema=DATABASE() AND table_name='cn100_characters' AND column_name='account_id' AND referenced_table_schema=DATABASE() AND referenced_table_name='cn100_accounts' AND referenced_column_name='account_id'",
    )?;
    if unique_slot == 0 || owner_fk == 0 {
        return Err(Failure::InvalidSchema);
    }
    Ok(())
}

pub(super) fn data(sql: &mut Conn) -> Result<NativeDatabaseValidationReport, Failure> {
    // Match the existing startup singleton/world requirements without reading
    // the underlying JSON, account metadata or character state into this process.
    if count(sql, "SELECT COUNT(*) FROM cn100_schema")? != 1
        || count(
            sql,
            "SELECT COUNT(*) FROM cn100_schema WHERE singleton=1 AND version=1",
        )? != 1
        || count(sql, "SELECT COUNT(*) FROM cn100_world")? != 1
        || count(
            sql,
            "SELECT COUNT(*) FROM cn100_world WHERE singleton=1 AND revision>=0 AND CASE WHEN JSON_VALID(globals_json) THEN COALESCE(JSON_TYPE(globals_json)='OBJECT' AND JSON_CONTAINS_PATH(globals_json,'one','$.Accounts','$.Characters')=0, FALSE) ELSE FALSE END",
        )? != 1
    {
        return Err(Failure::InvalidData);
    }
    let invalid_accounts = count(
        sql,
        "SELECT COUNT(*) FROM cn100_accounts WHERE NOT (CASE WHEN JSON_VALID(snapshot_json) THEN COALESCE(JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')) AS BINARY)=CAST(account_id AS BINARY) AND CASE WHEN JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Created'))='INTEGER' THEN CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Created')) AS DECIMAL(20,0)) BETWEEN -9223372036854775808 AND 9223372036854775807 ELSE FALSE END, FALSE) ELSE FALSE END)",
    )?;
    let invalid_characters = count(
        sql,
        "SELECT COUNT(*) FROM cn100_characters WHERE character_id NOT BETWEEN 1 AND 65535 OR slot_value NOT BETWEEN 0 AND 65535 OR NOT (CASE WHEN JSON_VALID(snapshot_json) THEN COALESCE(JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='INTEGER' AND JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=CAST(character_id AS CHAR) AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.AccountId'))='STRING' AND CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.AccountId')) AS BINARY)=CAST(account_id AS BINARY) AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Slot'))='INTEGER' AND JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Slot'))=CAST(slot_value AS CHAR) AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Name'))='STRING' AND CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Name')) AS BINARY)=CAST(character_name AS BINARY) AND CASE WHEN JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Level'))='INTEGER' THEN CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Level')) AS DECIMAL(20,0)) BETWEEN 0 AND 255 ELSE FALSE END AND CASE WHEN JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Job'))='INTEGER' THEN CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Job')) AS DECIMAL(20,0)) BETWEEN 0 AND 255 ELSE FALSE END AND CASE WHEN JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.StateJson'))='STRING' AND JSON_VALID(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.StateJson'))) THEN JSON_TYPE(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.StateJson')))='OBJECT' ELSE FALSE END, FALSE) ELSE FALSE END)",
    )?;
    let orphan_characters = count(
        sql,
        "SELECT COUNT(*) FROM cn100_characters c LEFT JOIN cn100_accounts a ON c.account_id=a.account_id WHERE a.account_id IS NULL",
    )?;
    let invalid_documents = count(
        sql,
        "SELECT COUNT(*) FROM cn100_documents WHERE revision<0 OR NOT JSON_VALID(payload)",
    )?;
    if invalid_accounts != 0
        || invalid_characters != 0
        || orphan_characters != 0
        || invalid_documents != 0
    {
        return Err(Failure::InvalidData);
    }

    Ok(NativeDatabaseValidationReport {
        accounts: count(sql, "SELECT COUNT(*) FROM cn100_accounts")?,
        characters: count(sql, "SELECT COUNT(*) FROM cn100_characters")?,
        documents: count(sql, "SELECT COUNT(*) FROM cn100_documents")?,
    })
}

impl NativeMysqlStore {
    /// Validate only the caller-selected local database. The connection uses
    /// the same constrained configuration as the server, and never writes.
    pub fn validate_database(
        config: NativeMysqlConfig,
    ) -> Result<NativeDatabaseValidationReport, NativeDatabaseValidationError> {
        let mut sql = Self::connection(&config).map_err(|_| Failure::Unavailable)?;
        sql.query_drop("START TRANSACTION READ ONLY")
            .map_err(|_| Failure::Unavailable)?;
        let outcome = schema(&mut sql).and_then(|_| data(&mut sql));
        sql.query_drop("ROLLBACK")
            .map_err(|_| Failure::Unavailable)?;
        outcome
    }
}
