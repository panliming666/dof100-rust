//! A126 detached dedicated own closed first Tree fact read only.
//! No raw account/credential payload or digest, no unrelated world/role,
//! no generic claim/reward/write. Future private actual current-owner
//! bridge must independently bind this exact view before/after response.
use super::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use crate::world_tree_closed_refusal::canonical_first;
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;

const LIMIT: usize = 33_554_432;

fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}

/// Exact only own current physical/document and typed nonsecret day facts.
#[derive(Clone, PartialEq)]
pub(crate) struct ClosedTreeOwnerView {
    pub(crate) world_revision: i64,
    world_digest: String,
    account_ordinal: i32,
    pub(crate) row: CharacterRecord,
    row_digest: String,
    pub(crate) document: JourneyDocument,
    document_digest: String,
    pub(crate) login_day: i32,
    pub(crate) login_days: i64,
}

impl NativeMysqlStore {
    pub(crate) fn closed_tree_owner_view(
        &self,
        owner: &str,
        selected: u16,
        day: i32,
        week: i32,
    ) -> Result<ClosedTreeOwnerView, StoreError> {
        if owner.is_empty()
            || selected == 0
            || day <= 0
            || week <= 0
            || day.checked_sub(3).map(|v| v / 7) != Some(week)
        {
            return Err(StoreError::InvalidRecord);
        }
        let expected = canonical_first(owner, day, week)?;
        let expected_json = crate::source_state_json::state(&expected)?;
        if expected_json.len() > LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly))
                    .set_with_consistent_snapshot(true),
            )
            .map_err(|_| StoreError::Unavailable)?;
        // Aggregate singleton only, before any own payload. Reject wider
        // rosters without fetching foreign account or role content.
        let account_count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let role_count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let own_account_count:u64=tx.exec_first(
            "SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
            params!{"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        let own_role_count:u64=tx.exec_first(
            "SELECT COUNT(*) FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
            params!{"id"=>selected,"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        if (account_count, role_count, own_account_count, own_role_count) != (1, 1, 1, 1) {
            return Err(StoreError::RevisionConflict);
        }
        // World raw values remain SQL-side. Exact own nonsecret Adventure
        // prior actual closed login facts only, plus current raw digest.
        type World = (
            i64,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<String>,
        );
        let (revision,world_digest,day_kind,day_raw,days_kind,days_raw):World=tx.exec_first(
            r#"SELECT revision,
            CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT'
                THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END,
            JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))),
            CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))) IN ('INTEGER','UNSIGNED INTEGER')
                THEN JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDay'))) ELSE NULL END,
            JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays'))),
            CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays'))) IN ('INTEGER','UNSIGNED INTEGER')
                THEN JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.LoginDays'))) ELSE NULL END
            FROM cn100_world WHERE singleton=1"#,
            params!{"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        let world_digest = world_digest
            .filter(|v| valid_digest(v))
            .ok_or(StoreError::InvalidRecord)?;
        let login_day = day_raw
            .as_deref()
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or(StoreError::RevisionConflict)?;
        let login_days = days_raw
            .as_deref()
            .and_then(|v| v.parse::<i64>().ok())
            .ok_or(StoreError::RevisionConflict)?;
        if revision <= 0
            || login_day != day
            || login_days < 1
            || !matches!(day_kind.as_deref(), Some("INTEGER" | "UNSIGNED INTEGER"))
            || !matches!(days_kind.as_deref(), Some("INTEGER" | "UNSIGNED INTEGER"))
        {
            return Err(StoreError::RevisionConflict);
        }
        // No account payload/hash is selected, even for the own row.
        let (account_id,account_ordinal):(String,i32)=tx.exec_first(
            "SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if account_id != owner || account_ordinal < 0 {
            return Err(StoreError::RevisionConflict);
        }
        type IndexedRole = (u16, String, u16, String, Option<String>, Option<String>);
        let (id,indexed,slot,name,raw,row_digest):IndexedRole=tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN snapshot_json ELSE NULL END,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
            params!{"id"=>selected,"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        let raw = raw
            .filter(|v| v.len() <= LIMIT)
            .ok_or(StoreError::InvalidRecord)?;
        let row_digest = row_digest
            .filter(|v| valid_digest(v))
            .ok_or(StoreError::InvalidRecord)?;
        let row: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if id != selected
            || indexed != owner
            || slot != 0
            || row.id != id
            || row.account_id != indexed
            || row.slot != slot
            || row.name != name
            || row.job != 2
            || row.level != 1
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        // SQL-side bounded *whole* canonical source equality before raw
        // transfer, including exact one own Festival first fact and no
        // other owner/mail. Pure Rust compares whole image independently.
        let (doc_revision,raw,document_digest):(i64,Option<String>,Option<String>)=tx.exec_first(
            r#"SELECT revision,
            CASE WHEN OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT'
              AND CAST(payload AS JSON)=CAST(:expected AS JSON) THEN payload ELSE NULL END,
            CASE WHEN OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT'
              AND CAST(payload AS JSON)=CAST(:expected AS JSON) THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END
            FROM cn100_documents WHERE document_key='auction-mailbox'"#,
            params!{"expected"=>expected_json},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        let raw = raw
            .filter(|v| v.len() <= LIMIT)
            .ok_or(StoreError::RevisionConflict)?;
        let document_digest = document_digest
            .filter(|v| valid_digest(v))
            .ok_or(StoreError::RevisionConflict)?;
        let document: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if doc_revision <= 0 || document != expected {
            return Err(StoreError::RevisionConflict);
        }
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(ClosedTreeOwnerView {
            world_revision: revision,
            world_digest,
            account_ordinal,
            row,
            row_digest,
            document: JourneyDocument {
                revision: doc_revision,
                document: Some(document),
            },
            document_digest,
            login_day,
            login_days,
        })
    }
}
