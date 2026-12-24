//! Actual fixed-profile Memory skill179 transition after independent verified synthetic Town observation.
use super::super::super::MemorySkill179Error;
use super::super::check_profile;
use super::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, MemoryPinnedTutorialReceipt,
    NativePinnedCommittedRoleRecord, NativePinnedMemoryTutorialSession,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_level_progression::OriginalLevelXp,
    native_skill179::{Skill179Plan, Skill179Request, Skill179Scene},
};
use std::sync::Arc;

/// Independent trusted synthetic host observation, not a client claim or a
/// deduction from the existing return-plan flag. Only this exact supported
/// post-tutorial original town coordinate is modeled.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SyntheticPinnedPostTutorialTownObservation {
    pub realm: NativeRealmKey,
    /// Explicit fixed name profile from the trusted host's current realm.
    pub profile_id: &'static str,
    pub owner: AccountId,
    pub character: CharacterId,
    pub role_revision: u64,
    pub town: u16,
    pub area: u8,
    pub x: u16,
    pub y: u16,
    pub direction: u8,
}

impl SyntheticPinnedPostTutorialTownObservation {
    fn is_supported_town(self) -> bool {
        (self.town, self.area, self.x, self.y, self.direction) == (38, 0, 1677, 222, 5)
    }
}

/// Sealed current Memory role selection with independently trusted synthetic
/// Town evidence. No public restoration or mutable skill authority.
pub struct NativePinnedMemorySkill179Selection<'a> {
    repository: &'a MemoryNativeBirthRepository,
    before: NativePinnedCommittedRoleRecord,
    town: SyntheticPinnedPostTutorialTownObservation,
    world_revision: u64,
}

impl NativePinnedMemorySkill179Selection<'_> {
    pub fn role(&self) -> &NativePinnedCommittedRoleRecord {
        &self.before
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryPinnedSkill179Receipt {
    role: NativePinnedCommittedRoleRecord,
    world_revision: u64,
    change: Skill179Plan,
}
impl MemoryPinnedSkill179Receipt {
    pub fn role(&self) -> &NativePinnedCommittedRoleRecord {
        &self.role
    }
    pub fn world_revision(&self) -> u64 {
        self.world_revision
    }
    pub fn change(&self) -> Skill179Plan {
        self.change
    }
}

impl MemoryNativeBirthRepository {
    /// Only a trusted host can report the actual current synthetic Town
    /// observation. The consumed return plan is necessary but not sufficient.
    /// A real client scene transition or network identity is not implemented.
    pub fn select_pinned_skill179_role(
        &self,
        caller: AccountId,
        session: &NativePinnedMemoryTutorialSession<'_>,
        receipt: &MemoryPinnedTutorialReceipt<'_>,
        town: SyntheticPinnedPostTutorialTownObservation,
    ) -> Result<NativePinnedMemorySkill179Selection<'_>, MemorySkill179Error> {
        use MemorySkill179Error as E;
        if !session.returned
            || !std::ptr::eq(self, session.repository)
            || !std::ptr::eq(self, receipt.repository)
            || !Arc::ptr_eq(&session.token, &receipt.token)
            || session.candidate != Some(receipt.candidate)
            || session.before != receipt.before
            || session.run.scope() != receipt.settled_scope
            || !receipt.role.tutorial_finished()
        {
            return Err(E::WrongReceipt);
        }
        let identity = receipt.role.identity();
        if town.owner != caller
            || identity.owner != caller
            || town.realm != identity.realm
            || town.character != identity.id
            || receipt.settled_scope.owner != caller
            || receipt.settled_scope.character != identity.id
        {
            return Err(E::WrongRole);
        }
        if !town.is_supported_town() {
            return Err(E::WrongTown);
        }
        let guard = self
            .realm
            .read()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let (profile, current) = guard.pinned().map_err(E::Store)?;
        check_profile(profile, town.profile_id).map_err(E::Store)?;
        if identity.name.profile() != profile {
            return Err(E::WrongRole);
        }
        current.account(town.realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&town.character)
            .filter(|row| row.identity() == identity)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row.revision() != town.role_revision {
            return Err(E::Stale);
        }
        if !row.tutorial_finished()
            || row.live_progression()
                != OriginalLevelXp::restore(2, 1000).map_err(|_| E::NotLevel2)?
            || row.live_skill179().is_none()
        {
            return Err(E::NotLevel2);
        }
        Ok(NativePinnedMemorySkill179Selection {
            repository: self,
            before: row.clone(),
            town,
            world_revision: current.world_revision,
        })
    }

    /// The host supplies a fresh corroborating synthetic Town observation
    /// at the transaction boundary; neither a raw request nor old return
    /// proof establishes current place or role authority.
    pub fn commit_pinned_skill179(
        &self,
        caller: AccountId,
        selected: &NativePinnedMemorySkill179Selection<'_>,
        current_town: SyntheticPinnedPostTutorialTownObservation,
        request: Skill179Request,
    ) -> Result<MemoryPinnedSkill179Receipt, MemorySkill179Error> {
        use MemorySkill179Error as E;
        if !std::ptr::eq(self, selected.repository) {
            return Err(E::WrongRepository);
        }
        let identity = selected.before.identity();
        if caller != identity.owner
            || current_town.owner != caller
            || current_town.realm != identity.realm
            || current_town.character != identity.id
            || request.scope.owner != caller
            || request.scope.character != identity.id
        {
            return Err(E::WrongRole);
        }
        if !current_town.is_supported_town() || request.scene != Skill179Scene::Town {
            return Err(E::WrongTown);
        }
        check_profile(identity.name.profile(), current_town.profile_id).map_err(E::Store)?;
        if current_town != selected.town {
            return Err(E::Stale);
        }
        let mut guard = self
            .realm
            .write()
            .map_err(|_| E::Store(MemoryNativeBirthError::Unavailable))?;
        let (profile, current) = guard.pinned_mut().map_err(E::Store)?;
        check_profile(profile, current_town.profile_id).map_err(E::Store)?;
        if identity.name.profile() != profile {
            return Err(E::WrongRole);
        }
        current.account(identity.realm, caller).map_err(E::Store)?;
        let row = current
            .roles
            .get(&identity.id)
            .filter(|row| row.identity() == identity)
            .ok_or(E::Store(MemoryNativeBirthError::RoleNotFound))?;
        if row != &selected.before || current.world_revision != selected.world_revision {
            return Err(E::Stale);
        }
        let revision = row.revision.checked_add(1).ok_or(E::Overflow)?;
        let world_revision = current.world_revision.checked_add(1).ok_or(E::Overflow)?;
        let mut role = row.clone();
        // Never construct a replacement ledger from history here. Only the
        // sole live complete Lv2 ledger established during the actual level-up.
        let state = role.live_skill179.as_mut().ok_or(E::NotLevel2)?;
        let change = state.apply(request).map_err(E::Domain)?;
        role.revision = revision;
        let mut staged = current.clone();
        staged.world_revision = world_revision;
        if staged.roles.insert(identity.id, role.clone()).as_ref() != Some(&selected.before) {
            return Err(E::Stale);
        }
        let receipt = MemoryPinnedSkill179Receipt {
            role,
            world_revision,
            change,
        };
        *current = staged;
        Ok(receipt)
    }
}
