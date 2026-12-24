//! Sealed uncommitted birth proposal for the complete pinned-profile synthetic realm.
//! Never a writable authority, reservation, wallet observation, C5 or persistence entry point.
use crate::{
    AccountId,
    native_birth_candidate::NativeBirthCommitBlocker,
    native_birth_item_ledger::{BirthItemLedgerError, NativeBirthItemLedger},
    native_fresh_role::{FreshRoleProfileError, NativeFreshRoleProfile, plan_native_fresh_role},
    native_pinned_roster::{
        NativePinnedRosterAllocation, NativePinnedRosterError, NativePinnedRosterRequest,
        NativePinnedRosterView,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativePinnedBirthCandidateError {
    Roster(NativePinnedRosterError),
    Profile(FreshRoleProfileError),
    Items(BirthItemLedgerError),
    IdentityMismatch,
    ProfileMismatch,
}

/// All identity, raw spelling, original profile and role-local starter instances are frozen together.
/// There is intentionally no committed-role conversion and no account Cera amount here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePinnedBirthCandidate {
    allocation: NativePinnedRosterAllocation,
    profile: NativeFreshRoleProfile,
    items: NativeBirthItemLedger,
}

/// The trusted host supplies the clock and complete pinned-name realm observation.
/// This does not authenticate the caller or lock the world.
pub fn plan_native_pinned_birth_candidate(
    roster: &NativePinnedRosterView,
    caller: AccountId,
    request: &NativePinnedRosterRequest,
    created_utc_seconds: i64,
) -> Result<NativePinnedBirthCandidate, NativePinnedBirthCandidateError> {
    use NativePinnedBirthCandidateError as E;
    let allocation = roster.plan_allocation(caller, request).map_err(E::Roster)?;
    let profile = plan_native_fresh_role(request.job, request.raw_branch, created_utc_seconds)
        .map_err(E::Profile)?;
    let items =
        NativeBirthItemLedger::from_starter(profile.starter_equipment()).map_err(E::Items)?;
    let candidate = NativePinnedBirthCandidate {
        allocation,
        profile,
        items,
    };
    candidate.validate_components()?;
    Ok(candidate)
}

impl NativePinnedBirthCandidate {
    fn validate_components(&self) -> Result<(), NativePinnedBirthCandidateError> {
        use NativePinnedBirthCandidateError as E;
        let request = self.allocation.request();
        let member = self.allocation.member();
        let career = self.profile.career();
        if member.realm != request.realm
            || member.owner != request.owner
            || member.name != request.name
            || member.name.profile().id() != request.profile_id
            || member.birth_career.job() != career.job()
            || member.birth_career.branch() != career.branch()
            || career.level() != 1
            || career.awakening_stage() != 0
            || self.profile.progression().level() != 1
            || self.profile.progression().total_exp() != 0
            || request.expected_world_revision.checked_add(1)
                != Some(self.allocation.proposed_world_revision())
            || request.expected_account_revision.checked_add(1)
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
        // The entire sealed profile (including frozen clock, skills and original starter kit)
        // must remain the actual plan for this exact raw career, not just a level or job match.
        if plan_native_fresh_role(
            request.job,
            request.raw_branch,
            self.profile.created_utc_seconds(),
        )
        .map_err(E::Profile)?
            != self.profile
        {
            return Err(E::ProfileMismatch);
        }
        self.items
            .validate_fresh_against(self.profile.starter_equipment())
            .map_err(E::Items)
    }

    pub fn request(&self) -> &NativePinnedRosterRequest {
        self.allocation.request()
    }

    pub fn allocation(&self) -> &NativePinnedRosterAllocation {
        &self.allocation
    }

    /// The original freshly planned raw arrays do not describe any existing persisted role.
    pub fn profile(&self) -> &NativeFreshRoleProfile {
        &self.profile
    }

    pub fn items(&self) -> &NativeBirthItemLedger {
        &self.items
    }

    pub fn commit_blocker(&self) -> NativeBirthCommitBlocker {
        NativeBirthCommitBlocker::ExistingAccountWalletNotObserved
    }

    /// Recheck exact request/profile/realm/owner/world and account revisions against an
    /// authoritative current complete view, including the actual resulting slot and ID.
    /// This only verifies the uncommitted proposal, never the account wallet or any commit.
    pub fn revalidate(
        &self,
        current: &NativePinnedRosterView,
        caller: AccountId,
        request: &NativePinnedRosterRequest,
    ) -> Result<(), NativePinnedBirthCandidateError> {
        self.allocation
            .revalidate(current, caller, request)
            .map_err(NativePinnedBirthCandidateError::Roster)?;
        self.validate_components()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        NativeRealmKey, NativeRosterAccount,
        native_encoded_name::{
            NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
        },
        native_pinned_roster::{NativePinnedRosterCompleteness, NativePinnedRosterObservation},
    };
    use std::num::NonZeroU64;

    #[test]
    fn internal_mismatched_profile_or_ledger_is_never_accepted() {
        let realm = NativeRealmKey::new(NonZeroU64::new(1).unwrap());
        let owner = AccountId::new(1).unwrap();
        let view = NativePinnedRosterView::new_trusted(NativePinnedRosterObservation {
            completeness: NativePinnedRosterCompleteness::CompleteClosedPinnedSyntheticRealm,
            realm,
            profile_id: VERIFIED_NATIVE_NAME_PROFILE_ID.to_owned(),
            world_revision: 1,
            next_id: 1,
            configured_max: 50,
            accounts: vec![NativeRosterAccount { owner, revision: 1 }],
            members: vec![],
        })
        .unwrap();
        let req = NativePinnedRosterRequest {
            realm,
            profile_id: VERIFIED_NATIVE_NAME_PROFILE_ID.to_owned(),
            owner,
            expected_world_revision: 1,
            expected_account_revision: 1,
            name: NativeEncodedRoleName::new(
                VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
                &[0xbd, 0xc7, 0xc9, 0xab],
            )
            .unwrap(),
            job: 0,
            raw_branch: 1,
        };
        let original = plan_native_pinned_birth_candidate(&view, owner, &req, 1766613600).unwrap();
        let mut wrong_profile = original.clone();
        wrong_profile.profile = plan_native_fresh_role(1, 0, 1766613600).unwrap();
        assert_eq!(
            wrong_profile.revalidate(&view, owner, &req),
            Err(NativePinnedBirthCandidateError::IdentityMismatch)
        );
        let mut wrong_items = original.clone();
        wrong_items.items =
            NativeBirthItemLedger::from_starter(wrong_profile.profile.starter_equipment()).unwrap();
        assert!(matches!(
            wrong_items.revalidate(&view, owner, &req),
            Err(NativePinnedBirthCandidateError::Items(_))
        ));
        assert_eq!(original.revalidate(&view, owner, &req), Ok(()));
    }
}
