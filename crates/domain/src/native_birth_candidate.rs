//! Sealed uncommitted fresh birth proposal for the closed synthetic ASCII realm.
//! No wallet, authentication, reservation, persistence or live role is created.
use crate::{
    AccountId, NativeRealmRosterView, NativeRosterAllocation, NativeRosterError,
    NativeRosterRequest,
    native_birth_item_ledger::{BirthItemLedgerError, NativeBirthItemLedger},
    native_fresh_role::{FreshRoleProfileError, NativeFreshRoleProfile, plan_native_fresh_role},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeBirthCandidateError {
    Roster(NativeRosterError),
    Profile(FreshRoleProfileError),
    Items(BirthItemLedgerError),
    IdentityMismatch,
    RequestMismatch,
    AllocationChanged,
}

/// The original create transaction inherits a real account Cera wallet.
/// The role's own gold is not that wallet. No authoritative Cera observation
/// exists in this pure proposal; it cannot become a committed role here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeBirthCommitBlocker {
    ExistingAccountWalletNotObserved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeBirthCandidate {
    request: NativeRosterRequest,
    allocation: NativeRosterAllocation,
    profile: NativeFreshRoleProfile,
    items: NativeBirthItemLedger,
}

/// Prepare identity, original initialization and local worn item instances
/// together. The caller must supply a trusted closed synthetic roster and a
/// trusted clock sample; this does not authenticate a user or lock the realm.
pub fn plan_native_birth_candidate(
    roster: &NativeRealmRosterView,
    caller: AccountId,
    request: &NativeRosterRequest,
    created_utc_seconds: i64,
) -> Result<NativeBirthCandidate, NativeBirthCandidateError> {
    use NativeBirthCandidateError as E;
    let allocation = roster.plan_allocation(caller, request).map_err(E::Roster)?;
    let profile = plan_native_fresh_role(request.job, request.raw_branch, created_utc_seconds)
        .map_err(E::Profile)?;
    let items =
        NativeBirthItemLedger::from_starter(profile.starter_equipment()).map_err(E::Items)?;
    let candidate = NativeBirthCandidate {
        request: request.clone(),
        allocation,
        profile,
        items,
    };
    candidate.validate_components()?;
    Ok(candidate)
}

impl NativeBirthCandidate {
    fn validate_components(&self) -> Result<(), NativeBirthCandidateError> {
        use NativeBirthCandidateError as E;
        let member = self.allocation.member();
        let career = self.profile.career();
        if member.realm != self.request.realm
            || member.owner != self.request.owner
            || member.name != self.request.name
            || member.birth_career.job() != career.job()
            || member.birth_career.branch() != career.branch()
            || career.level() != 1
            || career.awakening_stage() != 0
            || self.profile.progression().level() != 1
            || self.profile.progression().total_exp() != 0
            || self.request.expected_world_revision.checked_add(1)
                != Some(self.allocation.proposed_world_revision())
            || self.request.expected_account_revision.checked_add(1)
                != Some(self.allocation.proposed_account_revision())
            || self
                .allocation
                .ordered_account_roster()
                .get(usize::from(self.allocation.roster_index()))
                != Some(member)
            || u64::from(self.allocation.proposed_next_id()) != member.id.get() + 1
        {
            return Err(E::IdentityMismatch);
        }
        self.items
            .validate_fresh_against(self.profile.starter_equipment())
            .map_err(E::Items)
    }

    pub fn request(&self) -> &NativeRosterRequest {
        &self.request
    }

    pub fn allocation(&self) -> &NativeRosterAllocation {
        &self.allocation
    }

    /// The planned fresh raw quest arrays belong only to this profile, not
    /// to an existing V5 or synthetic character and not to a committed role.
    pub fn profile(&self) -> &NativeFreshRoleProfile {
        &self.profile
    }

    pub fn items(&self) -> &NativeBirthItemLedger {
        &self.items
    }

    pub fn commit_blocker(&self) -> NativeBirthCommitBlocker {
        NativeBirthCommitBlocker::ExistingAccountWalletNotObserved
    }

    /// Recheck exact uncommitted allocation against a trusted current view.
    /// A future repository still needs an atomic transaction, current wallet
    /// and owner proof; passing this check does not reserve or commit anything.
    pub fn revalidate(
        &self,
        current: &NativeRealmRosterView,
        caller: AccountId,
        request: &NativeRosterRequest,
    ) -> Result<(), NativeBirthCandidateError> {
        use NativeBirthCandidateError as E;
        if request != &self.request {
            return Err(E::RequestMismatch);
        }
        let recomputed = current
            .plan_allocation(caller, request)
            .map_err(E::Roster)?;
        if recomputed != self.allocation {
            return Err(E::AllocationChanged);
        }
        self.validate_components()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        NativeAsciiRoleName, NativeRealmKey, NativeRosterAccount, NativeRosterCompleteness,
        NativeRosterObservation,
    };
    use std::num::NonZeroU64;

    #[test]
    fn mismatched_internal_profile_or_item_ledger_is_rejected() {
        let realm = NativeRealmKey::new(NonZeroU64::new(1).unwrap());
        let owner = AccountId::new(1).unwrap();
        let view = NativeRealmRosterView::new_trusted(NativeRosterObservation {
            completeness: NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm,
            realm,
            world_revision: 1,
            next_id: 1,
            configured_max: 50,
            accounts: vec![NativeRosterAccount { owner, revision: 1 }],
            members: vec![],
        })
        .unwrap();
        let request = NativeRosterRequest {
            realm,
            owner,
            expected_world_revision: 1,
            expected_account_revision: 1,
            name: NativeAsciiRoleName::new(b"Fresh").unwrap(),
            job: 0,
            raw_branch: 1,
        };
        let original = plan_native_birth_candidate(&view, owner, &request, 1766613600).unwrap();
        let other = plan_native_fresh_role(11, 4, 1766613600).unwrap();
        let mut invalid = original.clone();
        invalid.profile = other.clone();
        assert_eq!(
            invalid.validate_components(),
            Err(NativeBirthCandidateError::IdentityMismatch)
        );
        let mut invalid = original.clone();
        invalid.items = NativeBirthItemLedger::from_starter(other.starter_equipment()).unwrap();
        assert_eq!(
            invalid.validate_components(),
            Err(NativeBirthCandidateError::Items(
                BirthItemLedgerError::CareerMismatch
            ))
        );
        assert_eq!(original.validate_components(), Ok(()));
    }
}
