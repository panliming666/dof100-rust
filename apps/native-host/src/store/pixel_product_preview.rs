//! Detached A093 read-only SQL fingerprint fence. No mutation method,
//! runtime registration or capability. Prior exact native placement
//! witness must already be held by a real current owner.
use super::{JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use sha2::{Digest, Sha256};

const LIMIT: usize = 33_554_432;

fn fingerprint(raw: &str) -> Result<(usize, String), StoreError> {
    if raw.len() > LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    Ok((raw.len(), format!("{:x}", Sha256::digest(raw.as_bytes()))))
}

impl NativeMysqlStore {
    /// Nonsecret typed indexed metadata captured by the future actual
    /// placement publication callback. No credential material is read.
    pub(crate) fn held_product_account_ordinal(
        &self,
        owner: &str,
    ) -> Result<Option<i64>, StoreError> {
        if owner.is_empty() {
            return Ok(None);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let found: Option<i64> = conn.exec_first(
            "SELECT ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value>=0 AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>owner},
        ).map_err(|_| StoreError::Unavailable)?;
        Ok(found)
    }

    /// Compare only fingerprints of known actual native prior state.
    /// All raw database values remain inside SQL. Exact source serializer
    /// mismatch is a conservative refusal, not a semantic JSON fallback.
    pub(crate) fn matches_placed_product_prior(
        &self,
        prior: &NativeAccountSnapshot,
        document: &JourneyDocument,
    ) -> Result<bool, StoreError> {
        let [row] = prior.characters.as_slice() else {
            return Ok(false);
        };
        if prior.revision <= 0
            || document.revision <= 0
            || prior.account.id.is_empty()
            || row.account_id != prior.account.id
            || row.id == 0
            || row.slot != 0
            || row.job != 2
            || row.level != 1
            || row
                .state()?
                .get("grow_type")
                .and_then(serde_json::Value::as_u64)
                != Some(1)
        {
            return Ok(false);
        }
        let Some(value) = document.document.as_ref() else {
            return Ok(false);
        };
        if !value.is_object() || !prior.globals.is_object() {
            return Ok(false);
        }
        let (world_len, world_hash) = fingerprint(&prior.globals.to_string())?;
        let role = serde_json::to_string(row).map_err(|_| StoreError::InvalidRecord)?;
        let (role_len, role_hash) = fingerprint(&role)?;
        let (doc_len, doc_hash) = fingerprint(&crate::source_state_json::state(value)?)?;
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
        let accounts: Option<u64> = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?;
        let roles: Option<u64> = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?;
        if accounts != Some(1) || roles != Some(1) {
            return Ok(false);
        }
        let world: Option<u64> = tx.exec_first(
            "SELECT COUNT(*) FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)=:len AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=:digest",
            params!{"revision"=>prior.revision,"len"=>world_len,"digest"=>world_hash},
        ).map_err(|_| StoreError::Unavailable)?;
        let account: Option<u64> = tx.exec_first(
            "SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value>=0 AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>&prior.account.id},
        ).map_err(|_| StoreError::Unavailable)?;
        let role: Option<u64> = tx.exec_first(
            "SELECT COUNT(*) FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)=:len AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=:digest",
            params!{"id"=>row.id,"owner"=>&prior.account.id,"name"=>&row.name,"len"=>role_len,"digest"=>role_hash},
        ).map_err(|_| StoreError::Unavailable)?;
        let doc: Option<u64> = tx.exec_first(
            "SELECT COUNT(*) FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)=:len AND LOWER(SHA2(CAST(payload AS BINARY),256))=:digest",
            params!{"revision"=>document.revision,"len"=>doc_len,"digest"=>doc_hash},
        ).map_err(|_| StoreError::Unavailable)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok([world, account, role, doc].iter().all(|n| *n == Some(1)))
    }
}
