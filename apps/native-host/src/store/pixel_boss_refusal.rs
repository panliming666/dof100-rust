//! Detached A097 private read-only fingerprint fence. Exact previously
//! known current-owner/cache images only; no SQL payload or credentials
//! transported, no writer or registration.
use super::{JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use sha2::{Digest, Sha256};
const LIMIT: usize = 33_554_432;

fn fingerprint(raw: &str) -> Result<(u64, String), StoreError> {
    if raw.len() > LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    Ok((
        u64::try_from(raw.len()).map_err(|_| StoreError::InvalidRecord)?,
        format!("{:x}", Sha256::digest(raw.as_bytes())),
    ))
}
impl NativeMysqlStore {
    pub(crate) fn matches_boss_refusal_prior(
        &self,
        prior: &NativeAccountSnapshot,
        document: &JourneyDocument,
    ) -> Result<bool, StoreError> {
        let [row] = prior.characters.as_slice() else {
            return Ok(false);
        };
        if prior.revision <= 0
            || prior.account.id.is_empty()
            || row.account_id != prior.account.id
            || row.id == 0
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || row
                .state()?
                .get("grow_type")
                .and_then(serde_json::Value::as_u64)
                != Some(1)
            || !prior.globals.is_object()
            || document.revision < 0
            || (document.revision == 0) != document.document.is_none()
        {
            return Ok(false);
        }
        let (world_len, world_hash) = fingerprint(&prior.globals.to_string())?;
        let (role_len, role_hash) =
            fingerprint(&serde_json::to_string(row).map_err(|_| StoreError::InvalidRecord)?)?;
        let doc_fingerprint = match document.document.as_ref() {
            Some(v) if v.is_object() => Some(fingerprint(&crate::source_state_json::state(v)?)?),
            Some(_) => return Ok(false),
            None => None,
        };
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
        let world:Option<u64>=tx.exec_first(
            "SELECT COUNT(*) FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)=:len AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=:digest",
            params!{"revision"=>prior.revision,"len"=>world_len,"digest"=>world_hash},
        ).map_err(|_|StoreError::Unavailable)?;
        let account:Option<u64>=tx.exec_first(
            "SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value>=0 AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>&prior.account.id},
        ).map_err(|_|StoreError::Unavailable)?;
        let role:Option<u64>=tx.exec_first(
            "SELECT COUNT(*) FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)=:len AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=:digest",
            params!{"id"=>row.id,"owner"=>&prior.account.id,"name"=>&row.name,"len"=>role_len,"digest"=>role_hash},
        ).map_err(|_|StoreError::Unavailable)?;
        let doc_ok = if let Some((len, digest)) = doc_fingerprint {
            let doc:Option<u64>=tx.exec_first(
                "SELECT COUNT(*) FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)=:len AND LOWER(SHA2(CAST(payload AS BINARY),256))=:digest",
                params!{"revision"=>document.revision,"len"=>len,"digest"=>digest},
            ).map_err(|_|StoreError::Unavailable)?;
            doc == Some(1)
        } else {
            let absent: Option<u64> = tx
                .query_first(
                    "SELECT COUNT(*) FROM cn100_documents WHERE document_key='auction-mailbox'",
                )
                .map_err(|_| StoreError::Unavailable)?;
            absent == Some(0)
        };
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(world == Some(1) && account == Some(1) && role == Some(1) && doc_ok)
    }
}
