//! Narrow Panda document transaction. It extends no other activity,
//! Cera, mailbox item or world writer. The plan is an opaque current-owner
//! source transition from panda_match; never a caller-supplied raw grant.
use super::{AccountRecord, CharacterRecord, JourneyDocument, NativeMysqlStore, StoreError};
use crate::panda_match::PandaWrite;
use mysql::{TxOpts, params, prelude::Queryable};
use serde_json::Value;

impl NativeMysqlStore {
    /// Source mailbox/festival SaveNativeDocument boundary plus exact
    /// current physical owner CAS. This isolated first-chance event must not
    /// publish after world/owner/document changed or a save is uncertain.
    pub(crate) fn commit_panda_current(
        &self,
        opaque: PandaWrite,
    ) -> Result<JourneyDocument, StoreError> {
        let parts = opaque.into_parts();
        let expected = parts.expected;
        let snapshot = parts.snapshot;
        let document = parts.next;
        if snapshot.characters.len() != 1 || snapshot.revision < 0 || !document.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        let role = &snapshot.characters[0];
        if role.account_id != snapshot.account.id || role.id == 0 {
            return Err(StoreError::InvalidRecord);
        }
        let next = expected
            .revision
            .checked_add(1)
            .filter(|v| *v > 0)
            .ok_or(StoreError::InvalidRecord)?;
        let payload = crate::source_state_json::state(&document)?;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        // Same order as the existing native role/world writes. No world
        // UPDATE for this source activity; only its auction document.
        let (rev, raw): (i64, String) = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let globals: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if rev != snapshot.revision || globals != snapshot.globals {
            return Err(StoreError::RevisionConflict);
        }
        let raw:Option<String>=tx.exec_first("SELECT snapshot_json FROM cn100_accounts WHERE BINARY account_id=BINARY :owner FOR UPDATE",params!{"owner"=>&role.account_id}).map_err(|_|StoreError::Unavailable)?;
        let current: AccountRecord =
            serde_json::from_str(raw.as_deref().ok_or(StoreError::RevisionConflict)?)
                .map_err(|_| StoreError::InvalidRecord)?;
        if current.id != snapshot.account.id
            || current.created != snapshot.account.created
            || current.password_hash != snapshot.account.password_hash
            || current.other != snapshot.account.other
        {
            return Err(StoreError::RevisionConflict);
        }
        let roles = super::roles::read_roles(&mut tx)?;
        if roles.len() != 1 || roles[0] != *role {
            return Err(StoreError::RevisionConflict);
        }
        let physical:Option<String>=tx.exec_first("SELECT snapshot_json FROM cn100_characters WHERE character_id=:id AND BINARY account_id=BINARY :owner FOR UPDATE",
            params!{"id"=>role.id,"owner"=>&role.account_id}).map_err(|_|StoreError::Unavailable)?;
        let physical: CharacterRecord =
            serde_json::from_str(physical.as_deref().ok_or(StoreError::RevisionConflict)?)
                .map_err(|_| StoreError::InvalidRecord)?;
        if physical != *role {
            return Err(StoreError::RevisionConflict);
        }
        let stored:Option<(i64,String)>=tx.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE")
            .map_err(|_|StoreError::Unavailable)?;
        match (stored, expected.document.as_ref()) {
            (None, None) if expected.revision == 0 => {
                tx.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                    params!{"payload"=>&payload}).map_err(|e|match e{
                        mysql::Error::MySqlError(v) if v.code==1062=>StoreError::RevisionConflict,
                        _=>StoreError::Unavailable})?;
            }
            (Some((revision, raw)), Some(prior))
                if revision == expected.revision && revision > 0 =>
            {
                let stored: Value =
                    serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
                if stored != *prior {
                    return Err(StoreError::RevisionConflict);
                }
                tx.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:expected",
                    params!{"payload"=>&payload,"expected"=>revision}).map_err(|_|StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
            _ => return Err(StoreError::RevisionConflict),
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(JourneyDocument {
            revision: next,
            document: Some(document),
        })
    }
}
