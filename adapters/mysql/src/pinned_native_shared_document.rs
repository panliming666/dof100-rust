//! Closed schema10 actual shared-document authority. Not a mailbox feature,
//! arbitrary document writer, legacy import, or selected/online publication.
use super::{MysqlPinnedSkillError as E, MysqlPinnedSkillRepository, PinnedSkillNamespace};
use dof100_domain::{NativeRealmKey, content_stage::ContentStage};
use dof100_storage::native_shared_document::{
    NativeFreshSharedDocument, NativeSharedDocumentRevision,
};
use mysql::{Transaction, prelude::Queryable};
use std::num::NonZeroU64;

const KEY: &str = "auction-mailbox";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum SharedDocumentSnapshot {
    FreshAbsent,
    Present {
        revision: NonZeroU64,
        document: NativeFreshSharedDocument,
    },
}
impl SharedDocumentSnapshot {
    pub(super) fn revision(&self) -> NativeSharedDocumentRevision {
        match self {
            Self::FreshAbsent => NativeSharedDocumentRevision::FreshAbsent,
            Self::Present { revision, .. } => NativeSharedDocumentRevision::Present(*revision),
        }
    }
    fn document(&self) -> Option<&NativeFreshSharedDocument> {
        match self {
            Self::FreshAbsent => None,
            Self::Present { document, .. } => Some(document),
        }
    }
}

/// A concrete repository-issued read, not an external content/scope setter.
/// FreshAbsent is an explicit pristine bootstrap condition, NOT a document.
pub struct MysqlPinnedSharedDocumentObservation<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    realm: NativeRealmKey,
    current: SharedDocumentSnapshot,
}
impl MysqlPinnedSharedDocumentObservation<'_> {
    pub fn realm(&self) -> NativeRealmKey {
        self.realm
    }
    pub fn revision(&self) -> NativeSharedDocumentRevision {
        self.current.revision()
    }
    pub fn document(&self) -> Option<&NativeFreshSharedDocument> {
        self.current.document()
    }
}

/// Only an actual known COMMIT returns this receipt; no unknown outcome retry.
pub struct MysqlPinnedSharedDocumentReceipt<'a> {
    old_revision: NativeSharedDocumentRevision,
    observation: MysqlPinnedSharedDocumentObservation<'a>,
}
impl<'a> MysqlPinnedSharedDocumentReceipt<'a> {
    pub fn old_revision(&self) -> NativeSharedDocumentRevision {
        self.old_revision
    }
    pub fn observation(&self) -> &MysqlPinnedSharedDocumentObservation<'a> {
        &self.observation
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RealmGuard {
    world: u64,
    next_id: u32,
    state: u8,
}

impl MysqlPinnedSkillRepository {
    fn check_shared_namespace(&self, realm: NativeRealmKey) -> Result<(), E> {
        if !self.config.namespace.has_shared_document() {
            return Err(E::SharedDocumentWrongNamespace);
        }
        if realm != self.config.realm {
            return Err(E::WrongRealm);
        }
        Ok(())
    }

    /// Always first lock the same realm used by every role mutation.
    /// If caller already holds it through lock_realm, this is the same guard.
    /// Read exact binary bytes; JSON_VALID in the schema prohibits malformed
    /// JSON but not unsupported/null/Pending/business records.
    fn read_shared_locked(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
    ) -> Result<(RealmGuard, SharedDocumentSnapshot), E> {
        self.read_shared_locked_at_stage(tx, realm, self.config.requested_stage)
    }

    // A verified stage-upgrade transaction may check the just-written stage
    // before COMMIT without changing the configured handle or any public route.
    pub(super) fn read_shared_locked_at_stage(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        expected_stage: Option<ContentStage>,
    ) -> Result<(RealmGuard, SharedDocumentSnapshot), E> {
        self.check_shared_namespace(realm)?;
        let (world,next_id,state,mode,profile,hash):(u64,u32,u8,u8,Vec<u8>,Vec<u8>)=tx.exec_first_opt(
            "SELECT world_revision,next_id,shared_document_state,name_mode,profile_id,profile_hash FROM pinned_skill_realms WHERE realm_id=? FOR UPDATE",
            (realm.get(),)
        ).map_err(|_|E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_|E::InvalidRecord)?;
        self.verify_mode((mode, profile, hash))?;
        self.verify_stage_locked(tx, realm, expected_stage)?;
        let guard = RealmGuard {
            world,
            next_id,
            state,
        };
        let row:Option<(i64,Option<Vec<u8>>)>=tx.exec_first_opt(
            "SELECT revision,CASE WHEN OCTET_LENGTH(payload) BETWEEN 1 AND 4096 THEN CAST(payload AS BINARY) ELSE NULL END FROM pinned_skill_documents WHERE realm_id=? AND document_key=? FOR UPDATE",
            (realm.get(),KEY)
        ).map_err(|_|E::Unavailable)?.transpose().map_err(|_|E::InvalidRecord)?;
        match (state, row) {
            (0, None) => {
                let roles: u64 = tx
                    .exec_first_opt(
                        "SELECT COUNT(*) FROM pinned_skill_roles WHERE realm_id=?",
                        (realm.get(),),
                    )
                    .map_err(|_| E::Unavailable)?
                    .ok_or(E::InvalidRecord)?
                    .map_err(|_| E::InvalidRecord)?;
                if roles != 0 {
                    return Err(E::SharedDocumentInvalidState);
                }
                Ok((guard, SharedDocumentSnapshot::FreshAbsent))
            }
            (1, None) => Err(E::SharedDocumentMissing),
            (1, Some((revision, Some(bytes)))) => {
                let revision = NonZeroU64::new(
                    u64::try_from(revision).map_err(|_| E::SharedDocumentInvalidState)?,
                )
                .ok_or(E::SharedDocumentInvalidState)?;
                let document = NativeFreshSharedDocument::validate_canonical(&bytes)
                    .map_err(E::SharedDocument)?;
                Ok((
                    guard,
                    SharedDocumentSnapshot::Present { revision, document },
                ))
            }
            _ => Err(E::SharedDocumentInvalidState),
        }
    }

    pub fn observe_shared_document<'a>(
        &'a self,
        realm: NativeRealmKey,
        profile_id: &str,
    ) -> Result<MysqlPinnedSharedDocumentObservation<'a>, E> {
        self.check_profile(profile_id)?;
        self.check_shared_namespace(realm)?;
        self.transaction(|tx| {
            let (_, current) = self.read_shared_locked(tx, realm)?;
            Ok(MysqlPinnedSharedDocumentObservation {
                repository: self,
                realm,
                current,
            })
        })
    }

    /// Explicit pristine synthetic genesis. Never an automatic fallback
    /// for an absent/corrupt initialized document. Both writes are in one
    /// actual transaction, no role/world/wallet change.
    pub fn commit_shared_genesis<'a>(
        &'a self,
        expected: &MysqlPinnedSharedDocumentObservation<'a>,
    ) -> Result<MysqlPinnedSharedDocumentReceipt<'a>, E> {
        if !std::ptr::eq(self, expected.repository) {
            return Err(E::WrongRepository);
        }
        self.check_shared_namespace(expected.realm)?;
        if expected.current != SharedDocumentSnapshot::FreshAbsent {
            return Err(E::SharedDocumentInvalidState);
        }
        let realm = expected.realm;
        let document = NativeFreshSharedDocument::genesis();
        self.transaction(|tx| {
            let (before,current)=self.read_shared_locked(tx,realm)?;
            if current!=expected.current { return Err(E::SharedDocumentStale); }
            tx.exec_drop(
                "INSERT INTO pinned_skill_documents (realm_id,document_key,revision,payload) VALUES (?,?,1,?)",
                (realm.get(),KEY,document.canonical_bytes())
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET shared_document_state=1 WHERE realm_id=? AND shared_document_state=0",
                (realm.get(),)
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1 { return Err(E::SharedDocumentStale); }
            let (after,actual)=self.read_shared_locked(tx,realm)?;
            let expected_after=SharedDocumentSnapshot::Present{revision:NonZeroU64::MIN,document};
            if after!=(RealmGuard{state:1,..before}) || actual!=expected_after { return Err(E::InvalidRecord); }
            Ok(MysqlPinnedSharedDocumentReceipt{old_revision:NativeSharedDocumentRevision::FreshAbsent,
                observation:MysqlPinnedSharedDocumentObservation{repository:self,realm,current:actual}})
        })
    }

    /// The only supported document save is the original same-value CAS
    /// semantics on the exact known closed genesis. No arbitrary payload,
    /// no mail rewards, no Pending recovery, no doc-only world revision bump.
    pub fn save_closed_shared_document<'a>(
        &'a self,
        expected: &MysqlPinnedSharedDocumentObservation<'a>,
    ) -> Result<MysqlPinnedSharedDocumentReceipt<'a>, E> {
        if !std::ptr::eq(self, expected.repository) {
            return Err(E::WrongRepository);
        }
        self.check_shared_namespace(expected.realm)?;
        let SharedDocumentSnapshot::Present { revision, document } = &expected.current else {
            return Err(E::SharedDocumentUninitialized);
        };
        let previous = i64::try_from(revision.get()).map_err(|_| E::SharedDocumentInvalidState)?;
        let next = previous
            .checked_add(1)
            .and_then(|n| u64::try_from(n).ok())
            .and_then(NonZeroU64::new)
            .ok_or(E::SharedDocumentInvalidState)?;
        let realm = expected.realm;
        self.transaction(|tx| {
            let (before,current)=self.read_shared_locked(tx,realm)?;
            if current!=expected.current { return Err(E::SharedDocumentStale); }
            tx.exec_drop(
                "UPDATE pinned_skill_documents SET revision=revision+1,payload=? WHERE realm_id=? AND document_key=? AND revision=? AND CAST(payload AS BINARY)=?",
                (document.canonical_bytes(),realm.get(),KEY,previous,document.canonical_bytes())
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1 { return Err(E::SharedDocumentStale); }
            let (after,actual)=self.read_shared_locked(tx,realm)?;
            let expected_after=SharedDocumentSnapshot::Present{revision:next,document:*document};
            if after!=before || actual!=expected_after { return Err(E::InvalidRecord); }
            Ok(MysqlPinnedSharedDocumentReceipt{old_revision:expected.revision(),
                observation:MysqlPinnedSharedDocumentObservation{repository:self,realm,current:actual}})
        })
    }

    /// Schema9 retains its prior scope (no doc-confirmed proof). In explicit
    /// schema10, a real valid current document is required under the very same
    /// transaction as birth/selection; a fresh marker alone never qualifies.
    pub(super) fn require_shared_document_if_configured(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
    ) -> Result<Option<SharedDocumentSnapshot>, E> {
        if self.config.namespace == PinnedSkillNamespace::Skill9 {
            return Ok(None);
        }
        let (_, current) = self.read_shared_locked(tx, realm)?;
        match current {
            SharedDocumentSnapshot::FreshAbsent => Err(E::SharedDocumentUninitialized),
            present @ SharedDocumentSnapshot::Present { .. } => Ok(Some(present)),
        }
    }
}
