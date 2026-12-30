//! Detached normal-success A026 attachment transaction. Future registration
//! is a private child of store::assault_gift, sharing its exact indexed own
//! account/two-role checks. No generic mailbox or grant API, no live route.
//! Source character-first/header-second error prefixes remain unverified;
//! this is the normal complete positive and native definite rollback scope.
use super::{DOCUMENT_LIMIT, exact_own_account, exact_own_two_roles};
use crate::{
    assault_attachment_evidence::{AssaultAttachmentParts, AssaultAttachmentWrite},
    store::{
        CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError,
    },
};
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

/// Only produced after the opaque own attachment plan commits known success.
/// The future current endpoint must still be checked before publishing.
pub(crate) struct CommittedAssaultAttachment {
    pub(crate) snapshot: NativeAccountSnapshot,
    pub(crate) document: JourneyDocument,
    pub(crate) ack: Vec<u8>,
}

impl NativeMysqlStore {
    pub(crate) fn commit_assault_attachment_current(
        &self,
        opaque: AssaultAttachmentWrite,
    ) -> Result<CommittedAssaultAttachment, StoreError> {
        let AssaultAttachmentParts {
            before,
            before_doc,
            next_role,
            next_doc,
            ack,
        } = opaque.into_parts();
        let owner = &before.account.id;
        if owner.is_empty()
            || before.revision < 0
            || before.characters.len() != 2
            || before.characters[0].id == before.characters[1].id
            || before.characters[0].id != next_role.id
            || before.characters[0].slot != 0
            || before.characters[1].slot != 1
            || before.characters.iter().any(|r| &r.account_id != owner)
            || next_role.account_id != *owner
            || before_doc.revision <= 0
            || before_doc.revision.checked_add(1) != Some(next_doc.revision)
            || ack.len() != 25
        {
            return Err(StoreError::InvalidRecord);
        }
        let old_role = &before.characters[0];
        let mut exact_metadata = old_role.clone();
        exact_metadata.state_json = next_role.state_json.clone();
        if exact_metadata != next_role || old_role.state_json == next_role.state_json {
            return Err(StoreError::InvalidRecord);
        }
        let old_doc = before_doc
            .document
            .as_ref()
            .ok_or(StoreError::InvalidRecord)?;
        let new_doc = next_doc
            .document
            .as_ref()
            .ok_or(StoreError::InvalidRecord)?;
        if !old_doc.is_object() || !new_doc.is_object() || old_doc == new_doc {
            return Err(StoreError::InvalidRecord);
        }
        let next_world = before
            .revision
            .checked_add(1)
            .ok_or(StoreError::InvalidRecord)?;
        let role_json = serde_json::to_string(&next_role).map_err(|_| StoreError::InvalidRecord)?;
        let doc_json = crate::source_state_json::state(new_doc)?;
        if role_json.len() > DOCUMENT_LIMIT || doc_json.len() > DOCUMENT_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;

        // Match the existing A027/generic mailbox lock ordering:
        // world -> exact mailbox document -> indexed own account and both
        // own physical rows. No foreign account or role payload read.
        let (world_revision, world_raw): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if world_raw.len() > DOCUMENT_LIMIT || world_revision != before.revision {
            return Err(StoreError::RevisionConflict);
        }
        let globals: Value =
            serde_json::from_str(&world_raw).map_err(|_| StoreError::InvalidRecord)?;
        if globals != before.globals {
            return Err(StoreError::RevisionConflict);
        }
        let (doc_revision, doc_raw): (i64, String) = tx
            .query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::RevisionConflict)?;
        if doc_revision != before_doc.revision || doc_raw.len() > DOCUMENT_LIMIT {
            return Err(StoreError::RevisionConflict);
        }
        let current_doc: Value =
            serde_json::from_str(&doc_raw).map_err(|_| StoreError::InvalidRecord)?;
        if &current_doc != old_doc {
            return Err(StoreError::RevisionConflict);
        }
        let current = exact_own_account(&mut tx, owner, true)?;
        if current.id != before.account.id
            || current.created != before.account.created
            || current.password_hash != before.account.password_hash
            || current.other != before.account.other
            || exact_own_two_roles(&mut tx, owner, true)? != before.characters
        {
            return Err(StoreError::RevisionConflict);
        }
        // Preserve exact physical prior bytes in the selected-row predicate.
        // This still queries only the already locked verified current own
        // slot zero; no generic role scan or foreign read.
        let old_raw: String = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_characters WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND character_id=:id FOR UPDATE",
                params!{"owner"=>owner,"id"=>old_role.id},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::RevisionConflict)?;
        if old_raw.len() > DOCUMENT_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let current_role: CharacterRecord =
            serde_json::from_str(&old_raw).map_err(|_| StoreError::InvalidRecord)?;
        if current_role != *old_role {
            return Err(StoreError::RevisionConflict);
        }

        // Exactly one known own physical row, one mailbox document, and one
        // world revision. No account/global payload or roster metadata write.
        // A definite transaction failure drops/rolls back every stage.
        tx.exec_drop(
            "UPDATE cn100_characters SET snapshot_json=:next WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY snapshot_json=BINARY :old",
            params!{"next"=>&role_json,"id"=>old_role.id,"owner"=>owner,"old"=>&old_raw},
        ).map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.exec_drop(
            "UPDATE cn100_documents SET revision=:next_revision,payload=:next WHERE document_key='auction-mailbox' AND revision=:old_revision AND BINARY payload=BINARY :old",
            params!{"next_revision"=>next_doc.revision,"next"=>&doc_json,"old_revision"=>doc_revision,"old"=>&doc_raw},
        ).map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        tx.exec_drop(
            "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old AND BINARY globals_json=BINARY :globals",
            params!{"next"=>next_world,"old"=>world_revision,"globals"=>&world_raw},
        ).map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        // Unknown result must close/fail closed; do not retry or claim an
        // ordinary rollback unless fresh exact owner/document confirm it.
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let mut snapshot = before;
        snapshot.revision = next_world;
        snapshot.characters[0] = next_role;
        Ok(CommittedAssaultAttachment {
            snapshot,
            document: next_doc,
            ack,
        })
    }
}
