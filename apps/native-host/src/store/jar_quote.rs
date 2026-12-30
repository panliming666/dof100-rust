//! A074 private read-only current-owner quote observation snapshot.
//! No coin mutation, purchase, prize, or general activity authority.
use super::{CharacterRecord, NativeMysqlStore, StoreError};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};

const RECORD_LIMIT: usize = 33_554_432;

// Exact SQL metadata projections; no additional values are fetched.
type OwnCoinProjection = (
    i64,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);
type OwnFestivalProjection = (i64, String, Option<String>, Option<String>, Option<u64>);

#[derive(Clone, PartialEq)]
pub(crate) struct JarQuoteOwnerView {
    pub(crate) revision: i64,
    pub(crate) row: CharacterRecord,
    pub(crate) document_revision: i64,
    pub(crate) document: Option<Value>,
}

impl NativeMysqlStore {
    pub(crate) fn jar_quote_owner_view(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<JarQuoteOwnerView, StoreError> {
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
        let count: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let accounts: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if count != 1 || accounts != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed, saved_id, saved_type): (String, Option<String>, Option<String>) = tx
            .exec_first(
                "SELECT account_id,JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')),JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id')) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
                params! {"owner" => owner},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::RevisionConflict)?;
        if indexed != owner
            || saved_id.as_deref() != Some(owner)
            || saved_type.as_deref() != Some("STRING")
        {
            return Err(StoreError::RevisionConflict);
        }
        let (id, account, slot, name, raw): (u16, String, u16, String, String) = tx
            .exec_first(
                "SELECT character_id,account_id,slot_value,character_name,snapshot_json FROM cn100_characters WHERE character_id=:selected AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND OCTET_LENGTH(snapshot_json)<=:limit",
                params! {"selected" => selected, "owner" => owner, "limit" => RECORD_LIMIT},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::RevisionConflict)?;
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
        // Check only the own source DanjinCoin path and ancestor types.
        // Absent is the fixed ordinary default. Explicit null, malformed
        // ancestors, noninteger or any nonzero coin remain unsupported.
        let (revision, root, accounts, account_kind, materials, festival, coin_kind, coin):
            OwnCoinProjection = tx
            .exec_first(
                "SELECT revision,JSON_TYPE(globals_json),JSON_TYPE(JSON_EXTRACT(globals_json,'$.AdventureAccounts')),JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner)))),JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials'))),JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials.Festival'))),JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials.Festival.DanjinCoin'))),JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AdventureAccounts.',JSON_QUOTE(:owner),'.Materials.Festival.DanjinCoin'))) FROM cn100_world WHERE singleton=1",
                params! {"owner"=>owner},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if revision <= 0
            || root != "OBJECT"
            || [accounts, account_kind, materials, festival]
                .iter()
                .any(|kind| kind.as_deref().is_some_and(|kind| kind != "OBJECT"))
            || !matches!(
                (coin_kind.as_deref(), coin.as_deref()),
                (None, None) | (Some("INTEGER"), Some("0"))
            )
        {
            return Err(StoreError::RevisionConflict);
        }
        // The source default panel accepts an absent own Festival book.
        // Do not fetch the full shared auction payload or unrelated users.
        let saved: Option<OwnFestivalProjection> = tx.exec_first(
            "SELECT revision,JSON_TYPE(payload),JSON_TYPE(JSON_EXTRACT(payload,'$.Festivals')),JSON_TYPE(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner)))),OCTET_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner)))) FROM cn100_documents WHERE document_key='auction-mailbox'",
            params! {"owner"=>owner},
        ).map_err(|_| StoreError::Unavailable)?;
        let (document_revision, document) = match saved {
            None => (0, None),
            Some((rev, root, festivals, own_kind, own_size)) => {
                if rev <= 0
                    || root != "OBJECT"
                    || festivals.as_deref().is_some_and(|kind| kind != "OBJECT")
                {
                    return Err(StoreError::RevisionConflict);
                }
                let document = match (own_kind.as_deref(), own_size) {
                    (None, None) => json!({}),
                    (Some("OBJECT"), Some(size)) if size <= RECORD_LIMIT as u64 => {
                        let raw: String = tx.exec_first(
                            "SELECT JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))) FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:rev AND OCTET_LENGTH(JSON_EXTRACT(payload,CONCAT('$.Festivals.',JSON_QUOTE(:owner))))<=:limit",
                            params! {"owner"=>owner,"rev"=>rev,"limit"=>RECORD_LIMIT},
                        ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
                        if raw.len() > RECORD_LIMIT {
                            return Err(StoreError::InvalidRecord);
                        }
                        let saved: Value =
                            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
                        if !saved.is_object() {
                            return Err(StoreError::InvalidRecord);
                        }
                        json!({"Festivals": {(owner): saved}})
                    }
                    _ => return Err(StoreError::InvalidRecord),
                };
                (rev, Some(document))
            }
        };
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(JarQuoteOwnerView {
            revision,
            row,
            document_revision,
            document,
        })
    }
}
