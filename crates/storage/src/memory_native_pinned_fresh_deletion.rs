//! Actual deletion only in the closed, fresh fixed-profile Memory realm.
use super::super::{MemoryFreshDeletionError, MemoryNativeBirthError, MemoryNativeBirthRepository};
use super::{NativePinnedBirthAccountObservation, NativePinnedCommittedRoleRecord, check_profile};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_encoded_name::NativeEncodedRoleName,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_move::{NativeStarterMoveState, StarterMoveScope},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PinnedFreshRoleDeletionRequest {
    pub realm: NativeRealmKey,
    pub profile_id: String,
    pub character: CharacterId,
    pub exact_name: NativeEncodedRoleName,
    pub expected_world_revision: u64,
    pub expected_roster_revision: u64,
    pub expected_role_revision: u64,
}

/// A repository-issued pending deletion; no external role snapshot accepted.
pub struct NativePinnedFreshDeletionSelection<'a> {
    repository: &'a MemoryNativeBirthRepository,
    role: NativePinnedCommittedRoleRecord,
    account: NativePinnedBirthAccountObservation,
    request: PinnedFreshRoleDeletionRequest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryPinnedFreshDeletionReceipt {
    deleted: NativePinnedRosterMember,
    account: NativePinnedBirthAccountObservation,
    next_id: i32,
}

impl MemoryPinnedFreshDeletionReceipt {
    pub fn deleted(&self) -> &NativePinnedRosterMember {
        &self.deleted
    }
    pub fn account(&self) -> &NativePinnedBirthAccountObservation {
        &self.account
    }
    pub fn next_id(&self) -> i32 {
        self.next_id
    }
}

fn validate_fresh(row: &NativePinnedCommittedRoleRecord) -> Result<(), MemoryFreshDeletionError> {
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
    /// Trusted closed fixed-profile synthetic roster management only. This realm
    /// starts with no roles and has no guild, growth, adventure, options or
    /// other external-reference import/write capability. Never use this for
    /// an unknown or general role lifecycle, real user, or network request.
    pub fn select_pinned_fresh_deletion(
        &self,
        caller: AccountId,
        request: &PinnedFreshRoleDeletionRequest,
    ) -> Result<NativePinnedFreshDeletionSelection<'_>, MemoryFreshDeletionError> {
        use MemoryFreshDeletionError as E;
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let (profile, current) = guard.pinned().map_err(E::Store)?;
        check_profile(profile, &request.profile_id).map_err(E::Store)?;
        if request.exact_name.profile() != profile {
            return Err(E::WrongName);
        }
        let account = current
            .observe_pinned(request.realm, profile, caller)
            .map_err(E::Store)?;
        let row = current
            .roles
            .get(&request.character)
            .filter(|row| row.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        // Original C# DeleteCharacterByName uses Ordinal, not the case-insensitive
        // uniqueness key used by creation. Never delete a merely equivalent name.
        if row.identity.name.raw() != request.exact_name.raw()
            || row.identity.name.decoded() != request.exact_name.decoded()
            || row.identity.name.profile() != profile
        {
            return Err(E::WrongName);
        }
        if account.world_revision() != request.expected_world_revision
            || account.roster_revision() != request.expected_roster_revision
            || row.revision() != request.expected_role_revision
        {
            return Err(E::Stale);
        }
        validate_fresh(row)?;
        Ok(NativePinnedFreshDeletionSelection {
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
    pub fn commit_pinned_fresh_deletion(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        selected: &NativePinnedFreshDeletionSelection<'_>,
    ) -> Result<MemoryPinnedFreshDeletionReceipt, MemoryFreshDeletionError> {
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
        let (profile, current) = guard.pinned_mut().map_err(E::Store)?;
        check_profile(profile, profile_id).map_err(E::Store)?;
        if selected.request.profile_id != profile_id
            || identity.name.profile() != profile
            || selected.request.exact_name.profile() != profile
        {
            return Err(E::WrongRole);
        }
        let account = current
            .observe_pinned(realm, profile, caller)
            .map_err(E::Store)?;
        let row = current
            .roles
            .get(&identity.id)
            .filter(|row| row.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row != &selected.role || account != selected.account {
            return Err(E::Stale);
        }
        if row.identity.name.raw() != selected.request.exact_name.raw()
            || row.identity.name.decoded() != selected.request.exact_name.decoded()
        {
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
        let observed = staged
            .observe_pinned(realm, profile, caller)
            .map_err(E::Store)?;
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
        let receipt = MemoryPinnedFreshDeletionReceipt {
            deleted: identity.clone(),
            account: observed,
            next_id: staged.next_id,
        };
        *current = staged;
        Ok(receipt)
    }
}
