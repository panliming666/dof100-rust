//! One actual pinned Memory realm-owned auction-mailbox authority, no generic document writes.
use super::super::{MemoryNativeBirthError, MemoryNativeBirthRepository};
use super::{NativePinnedBirthAccountObservation, check_profile};
use crate::native_shared_document::{NativeFreshSharedDocument, NativeSharedDocumentRevision};
use dof100_domain::{AccountId, NativeRealmKey};
use std::num::NonZeroU64;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(in super::super) enum MemorySharedDocumentState {
    FreshAbsent,
    Present {
        revision: NonZeroU64,
        document: NativeFreshSharedDocument,
    },
}

impl MemorySharedDocumentState {
    pub(super) fn revision(self) -> NativeSharedDocumentRevision {
        match self {
            Self::FreshAbsent => NativeSharedDocumentRevision::FreshAbsent,
            Self::Present { revision, .. } => NativeSharedDocumentRevision::Present(revision),
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum MemoryNativeSharedDocumentError {
    Store(MemoryNativeBirthError),
    MissingAuthority,
    WrongRepository,
    WrongOwner,
    UnknownWallet,
    Stale,
    NotSaved,
    Overflow,
}

/// Actual repository-issued scope and document state, never constructible from raw host JSON.
/// A FreshAbsent observation is not a saved document or a successful C4 gate.
pub struct NativePinnedMemorySharedDocumentObservation<'a> {
    repository: &'a MemoryNativeBirthRepository,
    account: NativePinnedBirthAccountObservation,
    state: MemorySharedDocumentState,
}

impl NativePinnedMemorySharedDocumentObservation<'_> {
    pub fn account(&self) -> &NativePinnedBirthAccountObservation {
        &self.account
    }

    pub fn revision(&self) -> NativeSharedDocumentRevision {
        self.state.revision()
    }

    pub fn document(&self) -> Option<NativeFreshSharedDocument> {
        match self.state {
            MemorySharedDocumentState::FreshAbsent => None,
            MemorySharedDocumentState::Present { document, .. } => Some(document),
        }
    }

    pub(super) fn verify_current(
        &self,
        repository: &MemoryNativeBirthRepository,
        caller: AccountId,
        account: &NativePinnedBirthAccountObservation,
        current: MemorySharedDocumentState,
    ) -> Result<(), MemoryNativeSharedDocumentError> {
        use MemoryNativeSharedDocumentError as E;
        if !std::ptr::eq(repository, self.repository) {
            return Err(E::WrongRepository);
        }
        if caller != self.account.owner() {
            return Err(E::WrongOwner);
        }
        if account != &self.account || current != self.state {
            return Err(E::Stale);
        }
        if account.wallet().is_none() {
            return Err(E::UnknownWallet);
        }
        Ok(())
    }
}

impl MemoryNativeBirthRepository {
    /// Actual read of the one document in the same closed realm lock. Caller is independent
    /// trusted host context. Missing/unsupported authority is an error, not default genesis.
    pub fn observe_fresh_shared_document(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
    ) -> Result<NativePinnedMemorySharedDocumentObservation<'_>, MemoryNativeSharedDocumentError>
    {
        use MemoryNativeSharedDocumentError as E;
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
        let state = current.shared_document.ok_or(E::MissingAuthority)?;
        Ok(NativePinnedMemorySharedDocumentObservation {
            repository: self,
            account,
            state,
        })
    }

    /// Exact same typed pristine document only: actual fresh absence inserts rev1, a known
    /// present revision increments exactly once. No arbitrary JSON, mail, rewards or recovery.
    /// Does not change the role/world/roster/account wallet or make anyone online.
    pub fn save_fresh_shared_document<'a>(
        &'a self,
        caller: AccountId,
        observed: &NativePinnedMemorySharedDocumentObservation<'a>,
        document: NativeFreshSharedDocument,
    ) -> Result<NativePinnedMemorySharedDocumentObservation<'a>, MemoryNativeSharedDocumentError>
    {
        use MemoryNativeSharedDocumentError as E;
        if !std::ptr::eq(self, observed.repository) {
            return Err(E::WrongRepository);
        }
        if caller != observed.account.owner() {
            return Err(E::WrongOwner);
        }
        let mut guard = self
            .realm
            .write()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let (profile, current) = guard.pinned_mut().map_err(E::Store)?;
        check_profile(profile, observed.account.profile().id()).map_err(E::Store)?;
        let account = current
            .observe_pinned(observed.account.realm(), profile, caller)
            .map_err(E::Store)?;
        let state = current.shared_document.ok_or(E::MissingAuthority)?;
        observed.verify_current(self, caller, &account, state)?;
        let revision = match state {
            MemorySharedDocumentState::FreshAbsent => NonZeroU64::MIN,
            MemorySharedDocumentState::Present { revision, .. } => {
                revision.checked_add(1).ok_or(E::Overflow)?
            }
        };
        let saved = MemorySharedDocumentState::Present { revision, document };
        current.shared_document = Some(saved);
        Ok(NativePinnedMemorySharedDocumentObservation {
            repository: self,
            account,
            state: saved,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::{SyntheticBirthAccount, SyntheticBirthRealm, SyntheticCeraSeed};
    use super::*;
    use dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID;

    #[test]
    fn private_overflow_fixture_does_not_publish_or_mutate_account() {
        let realm = NativeRealmKey::new(NonZeroU64::MIN);
        let owner = AccountId::new(1).unwrap();
        let repo = MemoryNativeBirthRepository::new_pinned_synthetic(
            SyntheticBirthRealm {
                realm,
                world_revision: 1,
                next_id: 1,
                configured_max: 5,
                accounts: vec![SyntheticBirthAccount {
                    owner,
                    roster_revision: 1,
                    wallet: Some(SyntheticCeraSeed {
                        amount: 0,
                        revision: 1,
                    }),
                }],
            },
            VERIFIED_NATIVE_NAME_PROFILE_ID,
        )
        .unwrap();
        {
            // Private corruption/boundary fixture only, not a public restoration path.
            let mut guard = repo.realm.write().unwrap();
            let (_, state) = guard.pinned_mut().unwrap();
            state.shared_document = Some(MemorySharedDocumentState::Present {
                revision: NonZeroU64::MAX,
                document: NativeFreshSharedDocument::genesis(),
            });
        }
        let observed = repo
            .observe_fresh_shared_document(realm, VERIFIED_NATIVE_NAME_PROFILE_ID, owner)
            .unwrap();
        assert_eq!(
            repo.save_fresh_shared_document(owner, &observed, NativeFreshSharedDocument::genesis())
                .err(),
            Some(MemoryNativeSharedDocumentError::Overflow)
        );
        let actual = repo
            .observe_fresh_shared_document(realm, VERIFIED_NATIVE_NAME_PROFILE_ID, owner)
            .unwrap();
        assert_eq!(actual.revision(), observed.revision());
        assert_eq!(actual.document(), observed.document());
        assert_eq!(actual.account(), observed.account());
    }
}
