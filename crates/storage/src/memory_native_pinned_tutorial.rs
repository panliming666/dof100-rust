//! Actual synthetic pinned-mode tutorial transition under the same sole realm lock.
use super::{NativePinnedCommittedRoleRecord, check_profile};
use super::super::{MemoryNativeBirthError, MemoryNativeBirthRepository, MemoryTutorialError};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_tutorial::{
        NativeTutorialRun, PendingTutorialCompletion, TutorialError, TutorialReturn, TutorialRoute,
        TutorialScope,
    },
};
use std::{num::NonZeroU64, sync::Arc};

/// Issued by the actual Memory native role repository; binds the selected role
/// snapshot and this repository's lifetime. Only trusted host observations can
/// advance the underlying ordinary tutorial contract. No raw network input.
pub struct NativePinnedMemoryTutorialSession<'a> {
    repository: &'a MemoryNativeBirthRepository,
    before: NativePinnedCommittedRoleRecord,
    token: Arc<()>,
    run: NativeTutorialRun,
    candidate: Option<PendingTutorialCompletion>,
    returned: bool,
}

impl NativePinnedMemoryTutorialSession<'_> {
    pub fn scope(&self) -> TutorialScope {
        self.run.scope()
    }

    pub fn route(&self) -> &'static TutorialRoute {
        self.run.route()
    }

    pub fn observe_loaded(
        &mut self,
        scope: TutorialScope,
        map: u32,
        x: u8,
        y: u8,
    ) -> Result<(), MemoryTutorialError> {
        self.run
            .observe_loaded(scope, map, x, y)
            .map_err(MemoryTutorialError::Domain)
    }

    /// The trusted host, not a client death/exit packet, must supply the actual
    /// independent settlement observation. This does not itself save the role.
    pub fn observe_settlement(
        &mut self,
        scope: TutorialScope,
        map: u32,
        defeated: &[u16],
    ) -> Result<(), MemoryTutorialError> {
        let candidate = self
            .run
            .observe_settlement(scope, map, defeated)
            .map_err(MemoryTutorialError::Domain)?;
        self.candidate = Some(candidate);
        Ok(())
    }

    /// Return only using the actual single-role Memory commit receipt, never
    /// the isolated domain synthetic store's proof or an uncommitted candidate.
    pub fn plan_memory_return(
        &mut self,
        receipt: &MemoryPinnedTutorialReceipt<'_>,
    ) -> Result<TutorialReturn, MemoryTutorialError> {
        use MemoryTutorialError as E;
        if self.returned
            || !std::ptr::eq(self.repository, receipt.repository)
            || !Arc::ptr_eq(&self.token, &receipt.token)
            || self.candidate != Some(receipt.candidate)
            || self.before != receipt.before
            || self.run.scope() != receipt.settled_scope
            || !receipt.role.tutorial_finished()
        {
            return Err(E::WrongReceipt);
        }
        self.returned = true;
        Ok(TutorialReturn {
            town: 38,
            area: 0,
            x: 1677,
            y: 222,
            direction: 5,
        })
    }
}

/// Sealed actual publication receipt, scoped to this repository, role snapshot
/// and candidate. Memory is volatile; this is not a durable SQL/File receipt.
pub struct MemoryPinnedTutorialReceipt<'a> {
    repository: &'a MemoryNativeBirthRepository,
    before: NativePinnedCommittedRoleRecord,
    token: Arc<()>,
    role: NativePinnedCommittedRoleRecord,
    candidate: PendingTutorialCompletion,
    settled_scope: TutorialScope,
    world_revision: u64,
}

impl MemoryPinnedTutorialReceipt<'_> {
    pub fn role(&self) -> &NativePinnedCommittedRoleRecord {
        &self.role
    }

    pub fn world_revision(&self) -> u64 {
        self.world_revision
    }
}

/// Explicit selected role/start binding. The native persisted role revision is
/// independent from the local tutorial observation revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryPinnedTutorialStart {
    pub realm: NativeRealmKey,
    pub profile_id: String,
    pub character: CharacterId,
    pub expected_role_revision: u64,
    pub run: NonZeroU64,
    pub dungeon: u32,
}

impl MemoryNativeBirthRepository {
    pub fn start_pinned_tutorial(
        &self,
        caller: AccountId,
        request: MemoryPinnedTutorialStart,
    ) -> Result<NativePinnedMemoryTutorialSession<'_>, MemoryTutorialError> {
        use MemoryTutorialError as E;
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let (profile, current) = guard.pinned().map_err(E::Store)?;
        check_profile(profile, &request.profile_id).map_err(E::Store)?;
        current.account(request.realm, caller).map_err(E::Store)?;
        let before = current
            .roles
            .get(&request.character)
            .filter(|row| row.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if before.revision != request.expected_role_revision {
            return Err(E::StaleRole);
        }
        if before.tutorial_finished {
            return Err(E::AlreadyFinished);
        }
        let run = NativeTutorialRun::start(
            TutorialScope {
                owner: caller,
                character: request.character,
                run: request.run,
                revision: 0,
            },
            before.birth_profile(),
            request.dungeon,
        )
        .map_err(E::Domain)?;
        Ok(NativePinnedMemoryTutorialSession {
            repository: self,
            before: before.clone(),
            token: Arc::new(()),
            run,
            candidate: None,
            returned: false,
        })
    }

    /// Under the same sole realm writer lock, recheck a repo-issued session
    /// against the current exact role snapshot, then publish once. No account
    /// roster revision, wallet, allocation, quest, birth profile or items are
    /// modified. The world revision still advances, invalidating stale birth
    /// proposals. Other role changes cannot be overwritten by stale sessions.
    pub fn commit_pinned_tutorial<'a>(
        &'a self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        session: &NativePinnedMemoryTutorialSession<'a>,
    ) -> Result<MemoryPinnedTutorialReceipt<'a>, MemoryTutorialError> {
        use MemoryTutorialError as E;
        if !std::ptr::eq(self, session.repository) {
            return Err(E::WrongRepository);
        }
        let identity = &session.before.identity;
        if identity.realm != realm || identity.owner != caller {
            return Err(E::WrongRole);
        }
        let candidate = session.candidate.ok_or(E::NotSettled)?;
        let settled_scope = session.run.scope();
        if settled_scope.owner != caller
            || settled_scope.character != identity.id
            || session.returned
        {
            return Err(E::WrongRole);
        }
        let mut guard = self
            .realm
            .write()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let (profile, current) = guard.pinned_mut().map_err(E::Store)?;
        check_profile(profile, profile_id).map_err(E::Store)?;
        if identity.name.profile() != profile {
            return Err(E::WrongRole);
        }
        current.account(realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&identity.id)
            .filter(|role| role.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row != &session.before {
            return Err(E::StaleRole);
        }
        if row.tutorial_finished {
            return Err(E::AlreadyFinished);
        }
        let role_revision = row.revision.checked_add(1).ok_or(E::Overflow)?;
        let world_revision = current.world_revision.checked_add(1).ok_or(E::Overflow)?;
        let mut role = row.clone();
        role.revision = role_revision;
        role.tutorial_finished = true;
        let mut staged = current.clone();
        staged.world_revision = world_revision;
        // The exact role snapshot and selected ID have been rechecked under this lock.
        // Preserve every other field and publish only after the staged replacement succeeds.
        if staged.roles.insert(identity.id, role.clone()).as_ref() != Some(&session.before) {
            return Err(E::StaleRole);
        }
        let receipt = MemoryPinnedTutorialReceipt {
            repository: self,
            before: session.before.clone(),
            token: Arc::clone(&session.token),
            role,
            candidate,
            settled_scope,
            world_revision,
        };
        *current = staged;
        Ok(receipt)
    }
}
