//! Detached A093 exact current own UPDATE-only CAS draft. No route,
//! registration, general document writer, new entitlement or raw read.
use super::{NativeMysqlStore, StoreError};
use crate::game::pixel_entry_delivery::{
    ProductCommitProposal, ProductFingerprint, ProductSqlPrior,
};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};

impl NativeMysqlStore {
    /// Read-only exact post-commit/current refusal proof. No raw value
    /// leaves SQL; expected live role and account ordinal must still match.
    pub(crate) fn matches_held_product_known(
        &self,
        prior: &ProductSqlPrior,
        revision: i64,
        document: &ProductFingerprint,
    ) -> Result<bool, StoreError> {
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
            params!{"revision"=>prior.world_revision,"len"=>prior.world.length,"digest"=>&prior.world.sha256},
        ).map_err(|_| StoreError::Unavailable)?;
        let account: Option<u64> = tx.exec_first(
            "SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value=:ordinal AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>&prior.owner,"ordinal"=>prior.account_ordinal},
        ).map_err(|_| StoreError::Unavailable)?;
        let role: Option<u64> = tx.exec_first(
            "SELECT COUNT(*) FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)=:len AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=:digest",
            params!{"id"=>prior.role,"owner"=>&prior.owner,"name"=>&prior.name,"len"=>prior.character.length,"digest"=>&prior.character.sha256},
        ).map_err(|_| StoreError::Unavailable)?;
        let doc: Option<u64> = tx.exec_first(
            "SELECT COUNT(*) FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)=:len AND LOWER(SHA2(CAST(payload AS BINARY),256))=:digest",
            params!{"revision"=>revision,"len"=>document.length,"digest"=>&document.sha256},
        ).map_err(|_| StoreError::Unavailable)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok([world, account, role, doc].iter().all(|n| *n == Some(1)))
    }

    // Only the private real A092 same-live witness can construct the
    // opaque proposal. The game holds auction→pending mutexes throughout.
    // Future shared integration must re-export its exact type, never
    // expose a constructor to another module or request handler.
    pub(crate) fn commit_held_product_current(
        &self,
        proposal: &ProductCommitProposal<'_>,
    ) -> Result<(), StoreError> {
        let prior = proposal.prior();
        if prior.world_revision <= 0
            || prior.document_revision <= 0
            || prior.owner.is_empty()
            || prior.role == 0
            || prior.document_revision.checked_add(1) != Some(proposal.next_revision())
        {
            return Err(StoreError::InvalidRecord);
        }
        let payload = proposal.next_payload()?;
        if !proposal.verify_current_before_write()? {
            return Err(StoreError::RevisionConflict);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        // Existing world row lock continues to serialize ordinary roster
        // writers. Return only constant 1, not the actual raw payload.
        let world: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)=:len AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=:digest FOR UPDATE",
            params!{"revision"=>prior.world_revision,"len"=>prior.world.length,"digest"=>&prior.world.sha256},
        ).map_err(|_| StoreError::Unavailable)?;
        if world != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let doc: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)=:len AND LOWER(SHA2(CAST(payload AS BINARY),256))=:digest FOR UPDATE",
            params!{"revision"=>prior.document_revision,"len"=>prior.document.length,"digest"=>&prior.document.sha256},
        ).map_err(|_| StoreError::Unavailable)?;
        if doc != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let accounts: Option<u64> = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?;
        let roles: Option<u64> = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?;
        if accounts != Some(1) || roles != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let account: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value=:ordinal AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner FOR UPDATE",
            params!{"owner"=>&prior.owner,"ordinal"=>prior.account_ordinal},
        ).map_err(|_| StoreError::Unavailable)?;
        let role: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)=:len AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=:digest FOR UPDATE",
            params!{"id"=>prior.role,"owner"=>&prior.owner,"name"=>&prior.name,"len"=>prior.character.length,"digest"=>&prior.character.sha256},
        ).map_err(|_| StoreError::Unavailable)?;
        if account != Some(1) || role != Some(1) || !proposal.verify_current_before_write()? {
            return Err(StoreError::RevisionConflict);
        }
        tx.exec_drop(
            "UPDATE cn100_documents SET revision=:next,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)=:len AND LOWER(SHA2(CAST(payload AS BINARY),256))=:digest",
            params!{"next"=>proposal.next_revision(),"payload"=>payload,"revision"=>prior.document_revision,"len"=>prior.document.length,"digest"=>&prior.document.sha256},
        ).map_err(|_| StoreError::Unavailable)?;
        // Once the SQL UPDATE is performed but not committed, a failed
        // current proof rolls back explicitly. No postcommit deadline
        // reversal; unresolved rollback closes/no retry as unknown.
        let current = proposal.verify_current_before_write();
        if tx.affected_rows() != 1 || !matches!(current, Ok(true)) {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return match current {
                Err(error) => Err(error),
                Ok(_) => Err(StoreError::RevisionConflict),
            };
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(())
    }
}
