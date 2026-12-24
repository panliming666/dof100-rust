//! Actual synthetic Memory publication of the verified starter wear transition.
use super::{MemoryNativeBirthError, MemoryNativeBirthRepository, NativeCommittedRoleRecord};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_starter_move::{StarterMoveError, StarterMoveReceipt, StarterMoveRequest},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryStarterMoveError {
    Store(MemoryNativeBirthError),
    Domain(StarterMoveError),
    WrongRepository,
    WrongRole,
    StaleRole,
    Overflow,
}

/// Repository-issued complete current role observation, no mutable asset copy
/// exposed to the caller. Its lifetime binds the original Memory repository.
pub struct NativeMemoryStarterSelection<'a> {
    repository: &'a MemoryNativeBirthRepository,
    before: NativeCommittedRoleRecord,
}

impl NativeMemoryStarterSelection<'_> {
    pub fn role(&self) -> &NativeCommittedRoleRecord {
        &self.before
    }
}

/// An actual committed Memory publication and corresponding precise move.
/// This is neither a C19 response nor a File/MySQL/durable receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryStarterMoveReceipt {
    role: NativeCommittedRoleRecord,
    previous_role_revision: u64,
    world_revision: u64,
    movement: StarterMoveReceipt,
}

impl MemoryStarterMoveReceipt {
    pub fn role(&self) -> &NativeCommittedRoleRecord {
        &self.role
    }
    pub fn previous_role_revision(&self) -> u64 {
        self.previous_role_revision
    }
    pub fn world_revision(&self) -> u64 {
        self.world_revision
    }
    pub fn movement(&self) -> StarterMoveReceipt {
        self.movement
    }
}

impl MemoryNativeBirthRepository {
    /// Only a trusted host's selected synthetic owner/role; not a C19 decoder
    /// or an authentication mechanism.
    pub fn select_starter_role(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        character: CharacterId,
        expected_role_revision: u64,
    ) -> Result<NativeMemoryStarterSelection<'_>, MemoryStarterMoveError> {
        use MemoryStarterMoveError as E;
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let current = guard.ascii().map_err(E::Store)?;
        current.account(realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&character)
            .filter(|role| role.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row.revision != expected_role_revision {
            return Err(E::StaleRole);
        }
        Ok(NativeMemoryStarterSelection {
            repository: self,
            before: row.clone(),
        })
    }

    /// Recheck the complete repository-issued role snapshot under the single
    /// realm writer lock. Role revision and live starter asset revision are
    /// distinct; tutorial completion may advance only the former.
    pub fn commit_starter_move(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        selected: &NativeMemoryStarterSelection<'_>,
        request: StarterMoveRequest,
    ) -> Result<MemoryStarterMoveReceipt, MemoryStarterMoveError> {
        use MemoryStarterMoveError as E;
        if !std::ptr::eq(self, selected.repository) {
            return Err(E::WrongRepository);
        }
        let identity = &selected.before.identity;
        if identity.realm != realm
            || identity.owner != caller
            || request.scope.owner != caller
            || request.scope.character != identity.id
        {
            return Err(E::WrongRole);
        }
        let mut guard = self
            .realm
            .write()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let current = guard.ascii_mut().map_err(E::Store)?;
        current.account(realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&identity.id)
            .filter(|role| role.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row != &selected.before {
            return Err(E::StaleRole);
        }
        let role_revision = row.revision.checked_add(1).ok_or(E::Overflow)?;
        let world_revision = current.world_revision.checked_add(1).ok_or(E::Overflow)?;
        // Only mutate a staged clone of the existing live asset authority,
        // never recreate it from the historical birth ledger.
        let mut role = row.clone();
        let movement = role.live_starter.apply(request).map_err(E::Domain)?;
        role.revision = role_revision;
        let mut staged = current.clone();
        staged.world_revision = world_revision;
        let _ = staged.roles.insert(identity.id, role.clone());
        let receipt = MemoryStarterMoveReceipt {
            role,
            previous_role_revision: selected.before.revision,
            world_revision,
            movement,
        };
        *current = staged;
        Ok(receipt)
    }
}
