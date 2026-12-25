//! One explicit host-local SQL pending-entry registry for a shared repository.
//! Not database/global online exclusivity, Selected/Town, authentication or sending.
use crate::pinned_native_skill::{
    MysqlPinnedPreparedEntrySubset, MysqlPinnedPreparedEntrySubsetError,
    MysqlPinnedSkillRepository, MysqlPinnedSkillSelectionList,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VerifiedNativeNameProfile,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SqlPendingEntryError {
    Storage(MysqlPinnedPreparedEntrySubsetError),
    WrongHost,
    WrongOwner,
    WrongScope,
    WrongAdmission,
    Closed,
    BusyRole,
    BusyAccount,
    ReturnToListRequired,
    StaleReservation,
    Unavailable,
}

struct ActiveToken {
    character: CharacterId,
    generation: Arc<()>,
}
struct Entry<'repo> {
    character: CharacterId,
    connection: Arc<()>,
    generation: Arc<()>,
    proof: Arc<MysqlPinnedPreparedEntrySubset<'repo>>,
}

/// The trusted host creates exactly one wrapper for its shared repository
/// and uses it for all local connections/services. Independently created
/// wrappers, repository instances or processes do NOT share presence.
/// Each account has at most one reservation across all roles in this host.
/// No SQL table, role write or global uniqueness claim.
pub struct SqlPendingEntryHost<'repo> {
    repository: &'repo MysqlPinnedSkillRepository,
    registry: Mutex<BTreeMap<AccountId, Entry<'repo>>>,
}

/// Non-cloneable local connection identity. Opening it merely binds the
/// descriptive issued-list scope. Actual repository/list/current proof is
/// revalidated at reservation, not inferred from this token.
pub struct SqlPendingEntryConnection<'host, 'repo> {
    host: &'host SqlPendingEntryHost<'repo>,
    token: Arc<()>,
    realm: NativeRealmKey,
    profile: VerifiedNativeNameProfile,
    owner: AccountId,
    active: Option<ActiveToken>,
    closed: bool,
}

/// The exact successful host-local pending reservation and sealed read
/// snapshot. Not an online role or permission to publish any prepared part;
/// the snapshot may become stale after the read-only SQL commit.
pub struct SqlPendingEntryReservation<'host, 'repo> {
    host: &'host SqlPendingEntryHost<'repo>,
    connection: Arc<()>,
    generation: Arc<()>,
    proof: Arc<MysqlPinnedPreparedEntrySubset<'repo>>,
}
impl SqlPendingEntryReservation<'_, '_> {
    pub fn proof(&self) -> &MysqlPinnedPreparedEntrySubset<'_> {
        &self.proof
    }

    pub fn same_reservation(&self, other: &Self) -> bool {
        std::ptr::eq(self.host, other.host)
            && Arc::ptr_eq(&self.connection, &other.connection)
            && Arc::ptr_eq(&self.generation, &other.generation)
    }
}

impl<'host, 'repo> SqlPendingEntryConnection<'host, 'repo> {
    fn verify(
        &self,
        host: &SqlPendingEntryHost<'repo>,
        caller: AccountId,
    ) -> Result<(), SqlPendingEntryError> {
        use SqlPendingEntryError as E;
        if !std::ptr::eq(self.host, host) {
            return Err(E::WrongHost);
        }
        if self.owner != caller {
            return Err(E::WrongOwner);
        }
        if self.closed {
            return Err(E::Closed);
        }
        Ok(())
    }

    fn release_active(&mut self) -> Result<(), SqlPendingEntryError> {
        use SqlPendingEntryError as E;
        let Some(active) = &self.active else {
            return Ok(());
        };
        let mut registry = self.host.registry.lock().map_err(|_| E::Unavailable)?;
        let entry = registry.get(&self.owner).ok_or(E::StaleReservation)?;
        if entry.character != active.character
            || !Arc::ptr_eq(&entry.connection, &self.token)
            || !Arc::ptr_eq(&entry.generation, &active.generation)
        {
            return Err(E::StaleReservation);
        }
        registry.remove(&self.owner);
        self.active = None;
        Ok(())
    }
}
impl Drop for SqlPendingEntryConnection<'_, '_> {
    fn drop(&mut self) {
        // Never recover a poisoned registry as empty; never contact SQL or
        // revoke another connection on a delayed exact-token cleanup.
        let _ = self.release_active();
    }
}

fn same_proof(
    left: &MysqlPinnedPreparedEntrySubset<'_>,
    right: &MysqlPinnedPreparedEntrySubset<'_>,
    issued: &MysqlPinnedSkillSelectionList<'_>,
) -> bool {
    let a = left.phase().pending();
    let b = right.phase().pending();
    a.belongs_to(issued)
        && b.belongs_to(issued)
        && a.account() == b.account()
        && a.role() == b.role()
        && a.roster_index() == b.roster_index()
        && a.shared_document_revision() == b.shared_document_revision()
        && a.entry_state() == b.entry_state()
        && left.phase().plan() == right.phase().plan()
        && left.parts() == right.parts()
}

impl<'repo> SqlPendingEntryHost<'repo> {
    pub fn new(repository: &'repo MysqlPinnedSkillRepository) -> Self {
        Self {
            repository,
            registry: Mutex::new(BTreeMap::new()),
        }
    }

    pub fn open_pending_entry_connection<'host>(
        &'host self,
        caller: AccountId,
        issued: &MysqlPinnedSkillSelectionList<'_>,
    ) -> Result<SqlPendingEntryConnection<'host, 'repo>, SqlPendingEntryError> {
        let account = issued.account();
        if account.owner != caller {
            return Err(SqlPendingEntryError::WrongOwner);
        }
        Ok(SqlPendingEntryConnection {
            host: self,
            token: Arc::new(()),
            owner: caller,
            realm: account.realm,
            profile: account.profile,
            active: None,
            closed: false,
        })
    }

    /// Lock order: this one host registry -> original SQL read transaction
    /// / realm lock. No existing SQL writer acquires the registry and release
    /// takes only registry, never SQL. Keep the registry lock through actual
    /// same-day re-observation and successful read-only COMMIT. Only then
    /// publish a host-local reservation; an error/unknown commit never mints
    /// one and is not retried. The read COMMIT is the currentness point,
    /// not a guarantee against later database changes or another host.
    pub fn reserve_pending_entry<'host>(
        &'host self,
        caller: AccountId,
        connection: &mut SqlPendingEntryConnection<'host, 'repo>,
        issued: &MysqlPinnedSkillSelectionList<'repo>,
        observed: &MysqlPinnedPreparedEntrySubset<'repo>,
        trusted_utc_seconds: i64,
    ) -> Result<SqlPendingEntryReservation<'host, 'repo>, SqlPendingEntryError> {
        use SqlPendingEntryError as E;
        connection.verify(self, caller)?;
        let account = issued.account();
        if account.owner != caller {
            return Err(E::WrongOwner);
        }
        if account.realm != connection.realm || account.profile != connection.profile {
            return Err(E::WrongScope);
        }
        let pending = observed.phase().pending();
        if !pending.belongs_to(issued) {
            return Err(E::WrongAdmission);
        }
        let mut registry = self.registry.lock().map_err(|_| E::Unavailable)?;
        let repository: &'repo MysqlPinnedSkillRepository = self.repository;
        let current = repository
            .observe_prepared_entry_subset(
                caller,
                issued,
                pending.roster_index(),
                trusted_utc_seconds,
            )
            .map_err(E::Storage)?;
        if !same_proof(&current, observed, issued) {
            return Err(E::WrongAdmission);
        }
        let character = current.phase().pending().role().identity().id;
        let (generation, proof) = if let Some(active) = &connection.active {
            if active.character != character {
                return Err(E::ReturnToListRequired);
            }
            let entry = registry.get(&caller).ok_or(E::StaleReservation)?;
            if entry.character != character
                || !Arc::ptr_eq(&entry.connection, &connection.token)
                || !Arc::ptr_eq(&entry.generation, &active.generation)
            {
                return Err(E::StaleReservation);
            }
            if !same_proof(&entry.proof, &current, issued) {
                return Err(E::ReturnToListRequired);
            }
            (Arc::clone(&entry.generation), Arc::clone(&entry.proof))
        } else {
            if let Some(entry) = registry.get(&caller) {
                return Err(if entry.character == character {
                    E::BusyRole
                } else {
                    E::BusyAccount
                });
            }
            if registry
                .values()
                .any(|entry| Arc::ptr_eq(&entry.connection, &connection.token))
            {
                return Err(E::StaleReservation);
            }
            let generation = Arc::new(());
            let proof = Arc::new(current);
            registry.insert(
                caller,
                Entry {
                    character,
                    connection: Arc::clone(&connection.token),
                    generation: Arc::clone(&generation),
                    proof: Arc::clone(&proof),
                },
            );
            connection.active = Some(ActiveToken {
                character,
                generation: Arc::clone(&generation),
            });
            (generation, proof)
        };
        Ok(SqlPendingEntryReservation {
            host: self,
            connection: Arc::clone(&connection.token),
            generation,
            proof,
        })
    }

    /// A stale snapshot may still release its EXACT token. An old receipt
    /// cannot return another generation or switch the current connection.
    pub fn return_pending_entry_to_list(
        &self,
        caller: AccountId,
        connection: &mut SqlPendingEntryConnection<'_, 'repo>,
        reservation: &SqlPendingEntryReservation<'_, 'repo>,
    ) -> Result<(), SqlPendingEntryError> {
        use SqlPendingEntryError as E;
        connection.verify(self, caller)?;
        if !std::ptr::eq(self, reservation.host) {
            return Err(E::WrongHost);
        }
        if !Arc::ptr_eq(&connection.token, &reservation.connection) {
            return Err(E::StaleReservation);
        }
        let active = connection.active.as_ref().ok_or(E::StaleReservation)?;
        if active.character != reservation.proof.phase().pending().role().identity().id
            || !Arc::ptr_eq(&active.generation, &reservation.generation)
        {
            return Err(E::StaleReservation);
        }
        connection.release_active()
    }

    pub fn close_pending_entry_connection(
        &self,
        caller: AccountId,
        connection: &mut SqlPendingEntryConnection<'_, 'repo>,
    ) -> Result<(), SqlPendingEntryError> {
        connection.verify(self, caller)?;
        connection.release_active()?;
        connection.closed = true;
        Ok(())
    }
}
