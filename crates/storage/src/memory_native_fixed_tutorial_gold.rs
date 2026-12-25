//! Actual fixed 7115 gold pickup on the sole closed ASCII Memory role.
use super::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, NativeCommittedRoleRecord,
    NativeMemoryTutorialSession,
};
use dof100_domain::{
    AccountId, NativeRealmKey,
    native_fixed_tutorial_gold::{
        FixedGoldError, FixedGoldPickupPlan, PendingFixedGold, TrustedTutorialActorDeath,
        TrustedTutorialGoldPublication,
    },
    native_tutorial::TutorialScope,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryFixedGoldError {
    Store(MemoryNativeBirthError),
    Domain(FixedGoldError),
    WrongRepository,
    WrongRole,
    Returned,
    UnsupportedTutorial,
    StaleRole,
    AlreadyReceived,
    Overflow,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryFixedGoldReceipt {
    role: NativeCommittedRoleRecord,
    world_revision: u64,
    plan: FixedGoldPickupPlan,
}

impl MemoryFixedGoldReceipt {
    pub fn role(&self) -> &NativeCommittedRoleRecord {
        &self.role
    }
    pub fn world_revision(&self) -> u64 {
        self.world_revision
    }
    pub fn pickup(&self) -> FixedGoldPickupPlan {
        self.plan
    }
}

fn verify_scope(
    session: &NativeMemoryTutorialSession<'_>,
    scope: TutorialScope,
) -> Result<(), MemoryFixedGoldError> {
    let current = session.run.scope();
    if (scope.owner, scope.character, scope.run) != (current.owner, current.character, current.run)
    {
        return Err(MemoryFixedGoldError::Domain(FixedGoldError::WrongRun));
    }
    if scope.revision != current.revision {
        return Err(MemoryFixedGoldError::Domain(FixedGoldError::Stale));
    }
    Ok(())
}

impl MemoryNativeBirthRepository {
    fn verify_fixed_gold_session(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        session: &NativeMemoryTutorialSession<'_>,
    ) -> Result<(), MemoryFixedGoldError> {
        use MemoryFixedGoldError as E;
        if !std::ptr::eq(self, session.repository) {
            return Err(E::WrongRepository);
        }
        if session.before.identity.realm != realm
            || session.before.identity.owner != caller
            || session.run.scope().owner != caller
            || session.run.scope().character != session.before.identity.id
        {
            return Err(E::WrongRole);
        }
        if session.returned {
            return Err(E::Returned);
        }
        if session.fixed_gold.is_none() {
            return Err(E::UnsupportedTutorial);
        }
        Ok(())
    }

    /// Record both independent host observations only for this current actual
    /// repo-issued session. No client death/drop command confers authority.
    pub fn observe_fixed_tutorial_gold(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        session: &mut NativeMemoryTutorialSession<'_>,
        death: TrustedTutorialActorDeath,
        publication: TrustedTutorialGoldPublication,
    ) -> Result<PendingFixedGold, MemoryFixedGoldError> {
        use MemoryFixedGoldError as E;
        self.verify_fixed_gold_session(realm, caller, session)?;
        verify_scope(session, death.scope)?;
        verify_scope(session, publication.scope)?;
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let current = guard.ascii().map_err(E::Store)?;
        current.account(realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&session.before.identity.id)
            .filter(|row| row.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row != &session.before || current.world_revision != session.fixed_gold_world_revision {
            return Err(E::StaleRole);
        }
        if row.fixed_tutorial_gold_received(publication.scope.run, publication.key) {
            return Err(E::AlreadyReceived);
        }
        session
            .fixed_gold
            .as_mut()
            .ok_or(E::UnsupportedTutorial)?
            .observe_published(&session.run, death, publication)
            .map_err(E::Domain)
    }

    /// Exactly one fixed original published key on this current loaded room.
    /// No caller-supplied amount. Stage the pure planning state, actual role
    /// gold and per-role receipt together, then publish once. Only after
    /// successful publication rebind this same tutorial session to its own
    /// new committed snapshot; failure never consumes the pending drop.
    pub fn commit_fixed_tutorial_gold(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        session: &mut NativeMemoryTutorialSession<'_>,
        scope: TutorialScope,
        key: u16,
    ) -> Result<MemoryFixedGoldReceipt, MemoryFixedGoldError> {
        use MemoryFixedGoldError as E;
        self.verify_fixed_gold_session(realm, caller, session)?;
        verify_scope(session, scope)?;
        let id = session.before.identity.id;
        let mut guard = self
            .realm
            .write()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let current = guard.ascii_mut().map_err(E::Store)?;
        current.account(realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&id)
            .filter(|role| role.identity.owner == caller)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row != &session.before || current.world_revision != session.fixed_gold_world_revision {
            return Err(E::StaleRole);
        }
        if row.fixed_tutorial_gold_received(scope.run, key) {
            return Err(E::AlreadyReceived);
        }
        let (new_gold_state, plan) = session
            .fixed_gold
            .as_ref()
            .ok_or(E::UnsupportedTutorial)?
            .staged_pickup(&session.run, scope, key, u64::from(row.live_gold))
            .map_err(E::Domain)?;
        let revision = row.revision.checked_add(1).ok_or(E::Overflow)?;
        let world_revision = current.world_revision.checked_add(1).ok_or(E::Overflow)?;
        let mut role = row.clone();
        role.live_gold = plan.gold_after;
        role.revision = revision;
        if !role.fixed_gold_receipts.insert((scope.run, key)) {
            return Err(E::AlreadyReceived);
        }
        let mut staged = current.clone();
        staged.world_revision = world_revision;
        let _ = staged.roles.insert(id, role.clone());
        let receipt = MemoryFixedGoldReceipt {
            role: role.clone(),
            world_revision,
            plan,
        };
        *current = staged;
        // No fallible work after publication; only this actual own mutation
        // is allowed to advance the session's expected role and world.
        session.before = role;
        session.fixed_gold_world_revision = world_revision;
        session.fixed_gold = Some(new_gold_state);
        Ok(receipt)
    }
}
