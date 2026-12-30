//! A085/A123 detached read-only current-own default Jewel view.
//! Future actual authorized endpoint caller only; no registration, writes,
//! other account/role payload, credentials, grant or activity admission.
use super::{CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};

const RECORD_LIMIT: usize = 33_554_432;
// Fixed projected document metadata only, never a foreign payload.
type OwnDocumentMeta = (String, i64, String, Option<String>, Option<u64>, u8);

#[derive(Clone, PartialEq)]
pub(crate) struct JewelOwnerRead {
    pub(crate) revision: i64,
    pub(crate) account_id: String,
    pub(crate) row: CharacterRecord,
    /// A projection from the actual selected owner's JSON field only.
    /// Never an image to write, restore, or compare as a full document.
    /// Absent whole row maps to revision0/None, existing row preserves
    /// its actual revision and own absent/null/object JSON field.
    pub(crate) own_document: JourneyDocument,
}

impl NativeMysqlStore {
    pub(crate) fn jewel_owner_read(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<JewelOwnerRead, StoreError> {
        if owner.is_empty() || selected == 0 {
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
        let (revision, world_type): (i64, String) = tx
            .query_first(
                "SELECT revision,JSON_TYPE(globals_json) FROM cn100_world WHERE singleton=1",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if revision <= 0 || world_type != "OBJECT" {
            return Err(StoreError::InvalidRecord);
        }
        // Narrow actual source fixture: singleton account and role. Inspect
        // only aggregate counts, never another account/character payload.
        let account_count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let role_count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if account_count != 1 || role_count != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed,saved_id,saved_type):(String,Option<String>,Option<String>)=tx.exec_first(
            "SELECT account_id,JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')),JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id')) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
            params!{"owner"=>owner}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if indexed != owner
            || saved_id.as_deref() != Some(owner)
            || saved_type.as_deref() != Some("STRING")
        {
            return Err(StoreError::RevisionConflict);
        }
        let (id,account,slot,name,raw):(u16,String,u16,String,String)=tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE character_id=:selected AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND OCTET_LENGTH(snapshot_json)<=:limit",
            params!{"selected"=>selected,"owner"=>owner,"limit"=>RECORD_LIMIT as u64}
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let row: CharacterRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if id != selected
            || account != owner
            || slot != 0
            || row.id != id
            || row.account_id != account
            || row.slot != slot
            || row.name != name
        {
            return Err(StoreError::RevisionConflict);
        }
        row.state()?;
        // No whole auction payload. Fixed document key metadata and one
        // existing JSON-quoted current owner path only. Refuse foreign or
        // ambiguous owner shapes without retrieving those fields.
        let meta: Option<OwnDocumentMeta>=tx.exec_first(
            "SELECT document_key,revision,JSON_TYPE(payload),JSON_TYPE(JSON_EXTRACT(payload,'$.Festivals')),JSON_LENGTH(JSON_EXTRACT(payload,'$.Festivals')),JSON_CONTAINS_PATH(payload,'one',CONCAT('$.Festivals.',JSON_QUOTE(:owner))) FROM cn100_documents WHERE document_key='auction-mailbox'",
            params!{"owner"=>owner}
        ).map_err(|_|StoreError::Unavailable)?;
        let own_document = match meta {
            None => JourneyDocument {
                revision: 0,
                document: None,
            },
            Some((key, doc_revision, doc_type, festival_type, owner_count, contains)) => {
                if key != "auction-mailbox"
                    || doc_revision <= 0
                    || doc_type != "OBJECT"
                    || festival_type.as_deref() != Some("OBJECT")
                    || !matches!((owner_count, contains), (Some(0), 0) | (Some(1), 1))
                {
                    return Err(StoreError::InvalidRecord);
                }
                let mut doc = json!({"Festivals":{}});
                if contains == 1 {
                    let (kind,length):(Option<String>,Option<u64>)=tx.exec_first(
                        "SELECT JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner)))),OCTET_LENGTH(CAST(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))) AS CHAR CHARACTER SET utf8mb4)) FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision",
                        params!{"owner"=>owner,"revision"=>doc_revision}
                    ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
                    if !matches!(kind.as_deref(), Some("OBJECT" | "NULL"))
                        || length.is_none_or(|n| n > RECORD_LIMIT as u64)
                    {
                        return Err(StoreError::InvalidRecord);
                    }
                    let raw:Option<String>=tx.exec_first(
                        "SELECT CAST(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))) AS CHAR CHARACTER SET utf8mb4) FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(CAST(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))) AS CHAR CHARACTER SET utf8mb4))<=:limit",
                        params!{"owner"=>owner,"revision"=>doc_revision,"limit"=>RECORD_LIMIT as u64}
                    ).map_err(|_|StoreError::Unavailable)?;
                    let raw = raw.ok_or(StoreError::RevisionConflict)?;
                    if raw.len() > RECORD_LIMIT {
                        return Err(StoreError::InvalidRecord);
                    }
                    let value: Value =
                        serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
                    if (!value.is_object() && !value.is_null())
                        || (kind.as_deref() == Some("NULL")) != value.is_null()
                    {
                        return Err(StoreError::InvalidRecord);
                    }
                    doc["Festivals"][owner] = value;
                }
                JourneyDocument {
                    revision: doc_revision,
                    document: Some(doc),
                }
            }
        };
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(JewelOwnerRead {
            revision,
            account_id: indexed,
            row,
            own_document,
        })
    }
}
