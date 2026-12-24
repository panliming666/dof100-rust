//! Actual deletion only in the closed, fresh ASCII Memory realm.
use super::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, NativeBirthAccountObservation,
    NativeCommittedRoleRecord,
};
use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterMember,
    native_starter_move::{NativeStarterMoveState, StarterMoveScope},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FreshRoleDeletionRequest {
    pub realm: NativeRealmKey,
    pub character: CharacterId,
    pub exact_name: NativeAsciiRoleName,
    pub expected_world_revision: u64,
    pub expected_roster_revision: u64,
    pub expected_role_revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryFreshDeletionError {
    Store(MemoryNativeBirthError),
    WrongRepository,
    WrongRole,
    WrongName,
    Stale,
    NotFresh,
    Overflow,
    InvalidStage,
}

/// A repository-issued pending deletion; no external role snapshot accepted.
pub struct NativeFreshDeletionSelection<'a> {
    repository: &'a MemoryNativeBirthRepository,
    role: NativeCommittedRoleRecord,
    account: NativeBirthAccountObservation,
    request: FreshRoleDeletionRequest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryFreshDeletionReceipt {
    deleted: NativeRosterMember,
    account: NativeBirthAccountObservation,
    next_id: i32,
}

impl MemoryFreshDeletionReceipt {
    pub fn deleted(&self) -> &NativeRosterMember {
        &self.deleted
    }
    pub fn account(&self) -> &NativeBirthAccountObservation {
        &self.account
    }
    pub fn next_id(&self) -> i32 {
        self.next_id
    }
}

fn validate_fresh(row: &NativeCommittedRoleRecord) -> Result<(), MemoryFreshDeletionError> {
    use MemoryFreshDeletionError as E;
    let profile = row.birth_profile();
    if row.revision() != 0
        || row.tutorial_finished()
        || profile.tutorial_finished()
        || profile.progression().level() != 1
        || profile.progression().total_exp() != 0
        || profile.gold() != 0
        || !row.native_quests().raw_accepted().is_empty()
        || !row.native_quests().raw_completed().is_empty()
    {
        return Err(E::NotFresh);
    }
    // Reconstruct the exact initial live assets only for validation. Never
    // replace or restore actual current assets using a birth plan.
    let expected = NativeStarterMoveState::from_birth(
        StarterMoveScope {
            owner: row.identity.owner,
            character: row.identity.id,
            revision: 0,
        },
        profile,
        row.items(),
    )
    .map_err(|_| E::NotFresh)?;
    if row.live_starter() != &expected {
        return Err(E::NotFresh);
    }
    Ok(())
}

impl MemoryNativeBirthRepository {
    /// Trusted closed ASCII synthetic roster management only. This realm
    /// starts with no roles and has no guild, growth, adventure, options or
    /// other external-reference import/write capability. Never use this for
    /// an unknown or general role lifecycle, real user, or network request.
    pub fn select_fresh_deletion(
        &self,
        caller: AccountId,
        request: &FreshRoleDeletionRequest,
    ) -> Result<NativeFreshDeletionSelection<'_>, MemoryFreshDeletionError> {
        use MemoryFreshDeletionError as E;
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let current = guard.ascii().map_err(E::Store)?;
        let account = current.observe(request.realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&request.character)
            .filter(|row| row.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        // Original C# DeleteCharacterByName uses Ordinal, not the case-insensitive
        // uniqueness key used by creation. Never delete a merely equivalent name.
        if row.identity.name.raw() != request.exact_name.raw() {
            return Err(E::WrongName);
        }
        if account.world_revision() != request.expected_world_revision
            || account.roster_revision() != request.expected_roster_revision
            || row.revision() != request.expected_role_revision
        {
            return Err(E::Stale);
        }
        validate_fresh(row)?;
        Ok(NativeFreshDeletionSelection {
            repository: self,
            role: row.clone(),
            account,
            request: request.clone(),
        })
    }

    /// Stage exactly one role removal and advance checked world/account roster
    /// revisions. Only the current, same repository-issued selection is valid.
    /// No retirement reward, guild/option cleanup, external references, SQL,
    /// or arbitrary role deletion. The no-reference scope is closed synthetic.
    pub fn commit_fresh_deletion(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        selected: &NativeFreshDeletionSelection<'_>,
    ) -> Result<MemoryFreshDeletionReceipt, MemoryFreshDeletionError> {
        use MemoryFreshDeletionError as E;
        if !std::ptr::eq(self, selected.repository) {
            return Err(E::WrongRepository);
        }
        let identity = &selected.role.identity;
        if identity.realm != realm || identity.owner != caller || selected.request.realm != realm {
            return Err(E::WrongRole);
        }
        let mut guard = self
            .realm
            .write()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let current = guard.ascii_mut().map_err(E::Store)?;
        let account = current.observe(realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&identity.id)
            .filter(|row| row.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row != &selected.role || account != selected.account {
            return Err(E::Stale);
        }
        if row.identity.name.raw() != selected.request.exact_name.raw() {
            return Err(E::WrongName);
        }
        validate_fresh(row)?;
        let world_revision = current.world_revision.checked_add(1).ok_or(E::Overflow)?;
        let roster_revision = account
            .roster_revision()
            .checked_add(1)
            .ok_or(E::Overflow)?;
        let mut staged = current.clone();
        staged.world_revision = world_revision;
        staged
            .accounts
            .get_mut(&caller)
            .ok_or(E::InvalidStage)?
            .roster_revision = roster_revision;
        if staged.roles.remove(&identity.id).as_ref() != Some(row) {
            return Err(E::InvalidStage);
        }
        let observed = staged.observe(realm, caller).map_err(E::Store)?;
        let remaining: Vec<_> = account
            .roster()
            .iter()
            .filter(|r| r.id != identity.id)
            .cloned()
            .collect();
        if observed.roster() != remaining
            || observed.wallet() != account.wallet()
            || staged.next_id != current.next_id
        {
            return Err(E::InvalidStage);
        }
        let receipt = MemoryFreshDeletionReceipt {
            deleted: identity.clone(),
            account: observed,
            next_id: staged.next_id,
        };
        *current = staged;
        Ok(receipt)
    }
}
