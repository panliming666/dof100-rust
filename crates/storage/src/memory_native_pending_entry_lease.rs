//! One repository-owned in-process pending-entry reservation per account.
//! No Selected/online presence, Arad campaign state, C4 ACK, network or login.
use super::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, MemoryNativeSelectionError,
    NativePinnedBirthAccountObservation, NativePinnedCommittedRoleRecord,
    NativePinnedMemorySelectionAdmission, NativePinnedMemorySelectionList,
    NativePinnedMemorySharedDocumentObservation,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VerifiedNativeNameProfile,
};
use std::{collections::BTreeMap, num::NonZeroU64, sync::Arc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryNativePendingEntryError {
    Selection(MemoryNativeSelectionError),
    WrongRepository,
    WrongOwner,
    WrongScope,
    WrongAdmission,
    DocumentNotConfirmed,
    Closed,
    BusyRole,
    BusyAccount,
    ReturnToListRequired,
    StaleReservation,
    Unavailable,
}

struct ActiveToken {
    character: CharacterId,
    lease: Arc<()>,
}
struct Entry {
    connection: Arc<()>,
    lease: Arc<()>,
    list: Arc<()>,
    account: NativePinnedBirthAccountObservation,
    role: NativePinnedCommittedRoleRecord,
    document_revision: NonZeroU64,
    roster_index: u16,
}
#[derive(Default)]
pub(in super::super::super) struct PendingEntryRegistry {
    accounts: BTreeMap<AccountId, Entry>,
}

/// Host-only local capability. Opening this private token is not login
/// authorization, does not mark a role online and does not reserve an account or role.
/// The bound account/realm/name profile cannot be changed.
pub struct NativePinnedMemoryPendingEntryConnection<'a> {
    repository: &'a MemoryNativeBirthRepository,
    token: Arc<()>,
    realm: NativeRealmKey,
    profile: VerifiedNativeNameProfile,
    owner: AccountId,
    active: Option<ActiveToken>,
    closed: bool,
}

/// Descriptive proof of an actual exclusive *pending* reservation. It is not
/// an online/session authorization or a current role publication. The owning
/// connection releases the exact token; merely retaining/dropping this
/// receipt cannot evict a newer reservation.
pub struct NativePinnedMemoryPendingEntryReservation<'a> {
    repository: &'a MemoryNativeBirthRepository,
    connection: Arc<()>,
    lease: Arc<()>,
    account: NativePinnedBirthAccountObservation,
    role: NativePinnedCommittedRoleRecord,
    document_revision: NonZeroU64,
    roster_index: u16,
}
impl NativePinnedMemoryPendingEntryReservation<'_> {
    pub fn account(&self) -> &NativePinnedBirthAccountObservation {
        &self.account
    }
    pub fn role(&self) -> &NativePinnedCommittedRoleRecord {
        &self.role
    }
    pub fn document_revision(&self) -> NonZeroU64 {
        self.document_revision
    }
    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }
    pub fn same_reservation(&self, other: &Self) -> bool {
        std::ptr::eq(self.repository, other.repository)
            && Arc::ptr_eq(&self.connection, &other.connection)
            && Arc::ptr_eq(&self.lease, &other.lease)
    }
}

impl NativePinnedMemoryPendingEntryConnection<'_> {
    fn verify(
        &self,
        repository: &MemoryNativeBirthRepository,
        caller: AccountId,
    ) -> Result<(), MemoryNativePendingEntryError> {
        use MemoryNativePendingEntryError as E;
        if !std::ptr::eq(self.repository, repository) {
            return Err(E::WrongRepository);
        }
        if self.owner != caller {
            return Err(E::WrongOwner);
        }
        if self.closed {
            return Err(E::Closed);
        }
        Ok(())
    }

    // Release only an exact account/role/connection/lease; no realm/state
    // writes. Never acquire the realm lock from this registry lock.
    fn release_active(&mut self) -> Result<(), MemoryNativePendingEntryError> {
        use MemoryNativePendingEntryError as E;
        let Some(active) = &self.active else {
            return Ok(());
        };
        let mut registry = self
            .repository
            .pending_entry_leases
            .lock()
            .map_err(|_| E::Unavailable)?;
        let Some(entry) = registry.accounts.get(&self.owner) else {
            return Err(E::StaleReservation);
        };
        if entry.account.owner() != self.owner
            || entry.role.identity().id != active.character
            || !Arc::ptr_eq(&entry.connection, &self.token)
            || !Arc::ptr_eq(&entry.lease, &active.lease)
        {
            return Err(E::StaleReservation);
        }
        registry.accounts.remove(&self.owner);
        self.active = None;
        Ok(())
    }
}

impl Drop for NativePinnedMemoryPendingEntryConnection<'_> {
    fn drop(&mut self) {
        // Poisoned/unavailable registry is not recovered as empty. Never
        // remove another connection's reservation even on delayed cleanup.
        let _ = self.release_active();
    }
}

impl MemoryNativeBirthRepository {
    /// Host creates one distinct non-cloneable local connection identity from
    /// its independently trusted issued CharacterList. It is not a fresh
    /// role/permission proof; both are revalidated at actual reservation.
    pub fn open_pending_entry_connection<'a>(
        &'a self,
        caller: AccountId,
        issued: &NativePinnedMemorySelectionList<'a>,
    ) -> Result<NativePinnedMemoryPendingEntryConnection<'a>, MemoryNativePendingEntryError> {
        use MemoryNativePendingEntryError as E;
        if !std::ptr::eq(self, issued.repository) {
            return Err(E::WrongRepository);
        }
        if caller != issued.account.owner() {
            return Err(E::WrongOwner);
        }
        Ok(NativePinnedMemoryPendingEntryConnection {
            repository: self,
            token: Arc::new(()),
            realm: issued.account.realm(),
            profile: issued.account.profile(),
            owner: caller,
            active: None,
            closed: false,
        })
    }

    /// Atomically check the actual current complete issued list/admitted role
    /// and actual Present shared-document proof under the realm read lock,
    /// then reserve the account in this repository's unique registry before releasing
    /// that guard. Lock order is realm -> registry, never inverse. Repeated
    /// exact same connection/list/admission returns the same reservation;
    /// foreign active connection never loses its reservation to a new one.
    pub fn reserve_pending_entry<'a>(
        &'a self,
        caller: AccountId,
        connection: &mut NativePinnedMemoryPendingEntryConnection<'a>,
        issued: &NativePinnedMemorySelectionList<'a>,
        admission: &NativePinnedMemorySelectionAdmission<'a>,
        document: &NativePinnedMemorySharedDocumentObservation<'a>,
    ) -> Result<NativePinnedMemoryPendingEntryReservation<'a>, MemoryNativePendingEntryError> {
        use MemoryNativePendingEntryError as E;
        connection.verify(self, caller)?;
        if !std::ptr::eq(self, issued.repository) {
            return Err(E::WrongRepository);
        }
        if caller != issued.account.owner() {
            return Err(E::WrongOwner);
        }
        if connection.realm != issued.account.realm()
            || connection.profile != issued.account.profile()
        {
            return Err(E::WrongScope);
        }
        if !admission.belongs_to(issued) {
            return Err(E::WrongAdmission);
        }
        let document_revision = admission
            .confirmed_document_revision()
            .ok_or(E::DocumentNotConfirmed)?;
        let guard = self.realm.read().map_err(|_| {
            E::Selection(MemoryNativeSelectionError::Store(
                MemoryNativeBirthError::Unavailable,
            ))
        })?;
        let current = self
            .observe_selection_admission_locked(
                caller,
                issued,
                admission.roster_index(),
                Some(document),
                &guard,
            )
            .map_err(E::Selection)?;
        if current.account() != admission.account()
            || current.role() != admission.role()
            || current.confirmed_document_revision() != Some(document_revision)
        {
            return Err(E::WrongAdmission);
        }
        let character = current.role().identity().id;
        let mut registry = self
            .pending_entry_leases
            .lock()
            .map_err(|_| E::Unavailable)?;
        let lease = if let Some(active) = &connection.active {
            if active.character != character {
                return Err(E::ReturnToListRequired);
            }
            let entry = registry.accounts.get(&caller).ok_or(E::StaleReservation)?;
            if entry.account.owner() != caller
                || entry.role.identity().id != character
                || !Arc::ptr_eq(&entry.connection, &connection.token)
                || !Arc::ptr_eq(&entry.lease, &active.lease)
            {
                return Err(E::StaleReservation);
            }
            // Even the same session cannot silently replace the old proof.
            // A newly issued list or changed role/document needs explicit
            // release back to CharacterList before another reservation.
            if !Arc::ptr_eq(&entry.list, &issued.token)
                || entry.account != *current.account()
                || entry.role != *current.role()
                || entry.document_revision != document_revision
                || entry.roster_index != current.roster_index()
            {
                return Err(E::ReturnToListRequired);
            }
            Arc::clone(&entry.lease)
        } else {
            if let Some(entry) = registry.accounts.get(&caller) {
                return Err(if entry.role.identity().id == character {
                    E::BusyRole
                } else {
                    E::BusyAccount
                });
            }
            if registry
                .accounts
                .values()
                .any(|entry| Arc::ptr_eq(&entry.connection, &connection.token))
            {
                return Err(E::StaleReservation);
            }
            let lease = Arc::new(());
            registry.accounts.insert(
                caller,
                Entry {
                    connection: Arc::clone(&connection.token),
                    lease: Arc::clone(&lease),
                    list: Arc::clone(&issued.token),
                    account: current.account().clone(),
                    role: current.role().clone(),
                    document_revision,
                    roster_index: current.roster_index(),
                },
            );
            connection.active = Some(ActiveToken {
                character,
                lease: Arc::clone(&lease),
            });
            lease
        };
        // Intentionally hold the realm guard through the registry mutation.
        drop(registry);
        drop(guard);
        Ok(NativePinnedMemoryPendingEntryReservation {
            repository: self,
            connection: Arc::clone(&connection.token),
            lease,
            account: current.account().clone(),
            role: current.role().clone(),
            document_revision,
            roster_index: current.roster_index(),
        })
    }

    /// Closed ordinary subset: explicit return to list before another role
    /// or a newly-issued proof. Delayed old receipts cannot release a new token.
    /// Stale role/shared state does not prevent an exact token's cleanup.
    pub fn return_pending_entry_to_list(
        &self,
        caller: AccountId,
        connection: &mut NativePinnedMemoryPendingEntryConnection<'_>,
        reservation: &NativePinnedMemoryPendingEntryReservation<'_>,
    ) -> Result<(), MemoryNativePendingEntryError> {
        use MemoryNativePendingEntryError as E;
        connection.verify(self, caller)?;
        if !std::ptr::eq(self, reservation.repository) {
            return Err(E::WrongRepository);
        }
        if !Arc::ptr_eq(&connection.token, &reservation.connection) {
            return Err(E::StaleReservation);
        }
        let active = connection.active.as_ref().ok_or(E::StaleReservation)?;
        if reservation.account.owner() != caller
            || active.character != reservation.role.identity().id
            || !Arc::ptr_eq(&active.lease, &reservation.lease)
        {
            return Err(E::StaleReservation);
        }
        connection.release_active()
    }

    /// Explicit close/transport-failure cleanup, never sends any network or
    /// friend/presence event. Drop also performs matched cleanup.
    pub fn close_pending_entry_connection(
        &self,
        caller: AccountId,
        connection: &mut NativePinnedMemoryPendingEntryConnection<'_>,
    ) -> Result<(), MemoryNativePendingEntryError> {
        connection.verify(self, caller)?;
        connection.release_active()?;
        connection.closed = true;
        Ok(())
    }
}
