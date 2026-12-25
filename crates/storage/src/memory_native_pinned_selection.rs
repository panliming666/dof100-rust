//! Read-only ordinary C4 admission against the actual closed native Memory realm.
//! No selected/online mutation, permission to enter Town, C4 ACK, or shared document authority.
use super::super::{MemoryNativeBirthError, MemoryNativeBirthRepository};
use super::{
    MemoryNativeSharedDocumentError, NativePinnedBirthAccountObservation,
    NativePinnedCommittedRoleRecord, NativePinnedMemorySharedDocumentObservation, check_profile,
};
use crate::native_live_roster::NativeLiveRosterSnapshot;
use crate::native_shared_document::NativeSharedDocumentRevision;
use dof100_domain::{AccountId, NativeRealmKey};
use std::{num::NonZeroU64, sync::Arc};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MemoryNativeSelectionError {
    Store(MemoryNativeBirthError),
    WrongRepository,
    WrongOwner,
    WrongChannel,
    UnknownWallet,
    StaleList,
    IndexOutOfRange,
    InvalidRoster,
    SharedDocument(MemoryNativeSharedDocumentError),
}

/// Actual complete owner list captured under one lock, only from a trusted host selection.
/// Payload bytes and descriptive copies cannot construct this repository proof.
pub struct NativePinnedMemorySelectionList<'a> {
    repository: &'a MemoryNativeBirthRepository,
    token: Arc<()>,
    account: NativePinnedBirthAccountObservation,
    snapshot: NativeLiveRosterSnapshot,
    document_revision: NativeSharedDocumentRevision,
    rows: Vec<NativePinnedCommittedRoleRecord>,
}

impl NativePinnedMemorySelectionList<'_> {
    pub fn account(&self) -> &NativePinnedBirthAccountObservation {
        &self.account
    }

    pub fn snapshot(&self) -> &NativeLiveRosterSnapshot {
        &self.snapshot
    }

    pub fn document_revision(&self) -> NativeSharedDocumentRevision {
        self.document_revision
    }
}

/// Verified read-only pending admission, not a selected or online role.
/// At most the actual pristine shared document may be confirmed; online exclusivity,
/// reconciliation and complete initial notification batch remain unsupported.
pub struct NativePinnedMemorySelectionAdmission<'a> {
    repository: &'a MemoryNativeBirthRepository,
    token: Arc<()>,
    role: NativePinnedCommittedRoleRecord,
    account: NativePinnedBirthAccountObservation,
    roster_index: u16,
    confirmed_document_revision: Option<NonZeroU64>,
}

impl NativePinnedMemorySelectionAdmission<'_> {
    pub fn role(&self) -> &NativePinnedCommittedRoleRecord {
        &self.role
    }

    pub fn account(&self) -> &NativePinnedBirthAccountObservation {
        &self.account
    }

    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }

    /// Document-only readiness, never selected/online/Town or a C4 success.
    pub fn confirmed_document_revision(&self) -> Option<NonZeroU64> {
        self.confirmed_document_revision
    }

    pub fn belongs_to(&self, list: &NativePinnedMemorySelectionList<'_>) -> bool {
        std::ptr::eq(self.repository, list.repository) && Arc::ptr_eq(&self.token, &list.token)
    }
}

impl MemoryNativeBirthRepository {
    /// Host-only list observation for the original ordinary type22 channel. The app additionally
    /// binds the existing trusted CharacterList session before any request bytes are decoded.
    pub fn issue_ordinary_selection_list(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        channel_type: u8,
    ) -> Result<NativePinnedMemorySelectionList<'_>, MemoryNativeSelectionError> {
        use MemoryNativeSelectionError as E;
        if channel_type != 22 {
            return Err(E::WrongChannel);
        }
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let (profile, current) = guard.pinned().map_err(E::Store)?;
        check_profile(profile, profile_id).map_err(E::Store)?;
        let account = current
            .observe_pinned(realm, profile, caller)
            .map_err(E::Store)?;
        if account.wallet().is_none() {
            return Err(E::UnknownWallet);
        }
        let snapshot = current.project_live_roster(&account).map_err(E::Store)?;
        let document_revision = current
            .shared_document
            .ok_or(E::SharedDocument(
                MemoryNativeSharedDocumentError::MissingAuthority,
            ))?
            .revision();
        let rows = account
            .roster()
            .iter()
            .map(|member| {
                current
                    .roles
                    .get(&member.id)
                    .filter(|role| role.identity() == member)
                    .cloned()
                    .ok_or(E::InvalidRoster)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(NativePinnedMemorySelectionList {
            repository: self,
            token: Arc::new(()),
            account,
            snapshot,
            document_revision,
            rows,
        })
    }

    /// Resolve the actual ordered display index of this exact previously issued list under
    /// the same realm lock, comparing every current owner role and shared account revision.
    /// No write, lease, or successful response is produced even when the read is valid.
    pub fn observe_selection_admission<'a>(
        &'a self,
        caller: AccountId,
        issued: &NativePinnedMemorySelectionList<'a>,
        index: u16,
    ) -> Result<NativePinnedMemorySelectionAdmission<'a>, MemoryNativeSelectionError> {
        self.observe_selection_admission_inner(caller, issued, index, None)
    }

    /// Distinct pending gate with actual same-lock persisted shared-document proof. The earlier
    /// no-document path remains available only for read-only diagnostics, not readiness.
    pub fn observe_document_confirmed_selection_admission<'a>(
        &'a self,
        caller: AccountId,
        issued: &NativePinnedMemorySelectionList<'a>,
        index: u16,
        document: &NativePinnedMemorySharedDocumentObservation<'a>,
    ) -> Result<NativePinnedMemorySelectionAdmission<'a>, MemoryNativeSelectionError> {
        self.observe_selection_admission_inner(caller, issued, index, Some(document))
    }

    fn observe_selection_admission_inner<'a>(
        &'a self,
        caller: AccountId,
        issued: &NativePinnedMemorySelectionList<'a>,
        index: u16,
        document: Option<&NativePinnedMemorySharedDocumentObservation<'a>>,
    ) -> Result<NativePinnedMemorySelectionAdmission<'a>, MemoryNativeSelectionError> {
        use MemoryNativeSelectionError as E;
        if !std::ptr::eq(self, issued.repository) {
            return Err(E::WrongRepository);
        }
        if caller != issued.account.owner() {
            return Err(E::WrongOwner);
        }
        // Preserve pre-lock scope/error order of the read-only admission.
        issued
            .account
            .roster()
            .get(usize::from(index))
            .ok_or(E::IndexOutOfRange)?;
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        self.observe_selection_admission_locked(caller, issued, index, document, &guard)
    }

    // The same original validation also runs under the caller's held realm
    // lock at lease reservation, never a check-then-unlock-then-insert.
    fn observe_selection_admission_locked<'a>(
        &'a self,
        caller: AccountId,
        issued: &NativePinnedMemorySelectionList<'a>,
        index: u16,
        document: Option<&NativePinnedMemorySharedDocumentObservation<'a>>,
        guard: &super::super::RealmMode,
    ) -> Result<NativePinnedMemorySelectionAdmission<'a>, MemoryNativeSelectionError> {
        use MemoryNativeSelectionError as E;
        if !std::ptr::eq(self, issued.repository) {
            return Err(E::WrongRepository);
        }
        if caller != issued.account.owner() {
            return Err(E::WrongOwner);
        }
        let member = issued
            .account
            .roster()
            .get(usize::from(index))
            .ok_or(E::IndexOutOfRange)?;
        let (profile, current) = guard.pinned().map_err(E::Store)?;
        check_profile(profile, issued.account.profile().id()).map_err(E::Store)?;
        let account = current
            .observe_pinned(issued.account.realm(), profile, caller)
            .map_err(E::Store)?;
        if account != issued.account {
            return Err(E::StaleList);
        }
        if account.wallet().is_none() {
            return Err(E::UnknownWallet);
        }
        let confirmed_document_revision = if let Some(observed) = document {
            let state = current.shared_document.ok_or(E::SharedDocument(
                MemoryNativeSharedDocumentError::MissingAuthority,
            ))?;
            observed
                .verify_current(self, caller, &account, state)
                .map_err(E::SharedDocument)?;
            let NativeSharedDocumentRevision::Present(revision) = state.revision() else {
                return Err(E::SharedDocument(MemoryNativeSharedDocumentError::NotSaved));
            };
            if issued.document_revision != state.revision() {
                return Err(E::SharedDocument(MemoryNativeSharedDocumentError::Stale));
            }
            Some(revision)
        } else {
            None
        };
        let snapshot = current.project_live_roster(&account).map_err(E::Store)?;
        if snapshot != issued.snapshot {
            return Err(E::StaleList);
        }
        for (identity, previous) in account.roster().iter().zip(&issued.rows) {
            let row = current.roles.get(&identity.id).ok_or(E::StaleList)?;
            if row.identity() != identity || row != previous {
                return Err(E::StaleList);
            }
        }
        if issued.rows.len() != account.roster().len() {
            return Err(E::InvalidRoster);
        }
        let role = current
            .roles
            .get(&member.id)
            .filter(|role| role.identity() == member)
            .cloned()
            .ok_or(E::StaleList)?;
        Ok(NativePinnedMemorySelectionAdmission {
            repository: self,
            token: Arc::clone(&issued.token),
            role,
            account,
            roster_index: index,
            confirmed_document_revision,
        })
    }
}

#[path = "memory_native_pending_entry_lease.rs"]
mod lease;
pub(in super::super) use lease::PendingEntryRegistry;
pub use lease::{
    MemoryNativePendingEntryError, NativePinnedMemoryPendingEntryConnection,
    NativePinnedMemoryPendingEntryReservation,
};
