//! Pure original roster allocation for one fully observed synthetic pinned-profile realm.
//! The old closed ASCII roster remains separate; this is not a writable world, C5 or migration.
use crate::{
    AccountId, CharacterId, NATIVE_ROLE_MAX_ID, NATIVE_ROSTER_CAPACITY, NativeBirthCareer,
    NativeRealmKey, NativeRosterAccount, NativeRosterError,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VerifiedNativeNameProfile,
    },
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedRosterCompleteness {
    Unknown,
    CompleteClosedPinnedSyntheticRealm,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedRosterError {
    Profile(NativeEncodedNameError),
    Roster(NativeRosterError),
    RequestMismatch,
    AllocationChanged,
}

impl From<NativeRosterError> for NativePinnedRosterError {
    fn from(value: NativeRosterError) -> Self {
        Self::Roster(value)
    }
}

impl From<NativeEncodedNameError> for NativePinnedRosterError {
    fn from(value: NativeEncodedNameError) -> Self {
        Self::Profile(value)
    }
}

/// The exact verified raw spelling and pinned profile are part of the member's identity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativePinnedRosterMember {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub id: CharacterId,
    pub slot: u8,
    pub name: NativeEncodedRoleName,
    pub birth_career: NativeBirthCareer,
}

/// This input must come from a trusted, complete synthetic realm observer, never mixed imports.
/// The profile string is validated before any lookup; it is not a separate realm namespace.
pub struct NativePinnedRosterObservation {
    pub completeness: NativePinnedRosterCompleteness,
    pub realm: NativeRealmKey,
    pub profile_id: String,
    pub world_revision: u64,
    pub next_id: i32,
    pub configured_max: i32,
    pub accounts: Vec<NativeRosterAccount>,
    pub members: Vec<NativePinnedRosterMember>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativePinnedRosterRequest {
    pub realm: NativeRealmKey,
    pub profile_id: String,
    pub owner: AccountId,
    pub expected_world_revision: u64,
    pub expected_account_revision: u64,
    pub name: NativeEncodedRoleName,
    pub job: u8,
    pub raw_branch: u8,
}

/// Immutable complete view with one fixed name profile; never a second writable authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativePinnedRosterView {
    realm: NativeRealmKey,
    profile: VerifiedNativeNameProfile,
    world_revision: u64,
    next_id: i32,
    limit: u8,
    accounts: BTreeMap<AccountId, u64>,
    members: Vec<NativePinnedRosterMember>,
}

/// A sealed uncommitted proposal. Its source request includes exact raw bytes, not only the key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativePinnedRosterAllocation {
    request: NativePinnedRosterRequest,
    member: NativePinnedRosterMember,
    ordered_account_roster: Vec<NativePinnedRosterMember>,
    roster_index: u16,
    proposed_next_id: u32,
    proposed_world_revision: u64,
    proposed_account_revision: u64,
}

impl NativePinnedRosterAllocation {
    pub fn request(&self) -> &NativePinnedRosterRequest {
        &self.request
    }
    pub fn member(&self) -> &NativePinnedRosterMember {
        &self.member
    }
    pub fn ordered_account_roster(&self) -> &[NativePinnedRosterMember] {
        &self.ordered_account_roster
    }
    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }
    pub fn proposed_next_id(&self) -> u32 {
        self.proposed_next_id
    }
    pub fn proposed_world_revision(&self) -> u64 {
        self.proposed_world_revision
    }
    pub fn proposed_account_revision(&self) -> u64 {
        self.proposed_account_revision
    }

    /// Exact immutable request and current complete observation recheck; no reservation or commit.
    pub fn revalidate(
        &self,
        current: &NativePinnedRosterView,
        caller: AccountId,
        request: &NativePinnedRosterRequest,
    ) -> Result<(), NativePinnedRosterError> {
        if &self.request != request {
            return Err(NativePinnedRosterError::RequestMismatch);
        }
        if current.plan_allocation(caller, request)? != *self {
            return Err(NativePinnedRosterError::AllocationChanged);
        }
        Ok(())
    }
}

impl NativePinnedRosterView {
    pub fn new_trusted(
        observation: NativePinnedRosterObservation,
    ) -> Result<Self, NativePinnedRosterError> {
        use NativeRosterError as R;
        if observation.completeness
            != NativePinnedRosterCompleteness::CompleteClosedPinnedSyntheticRealm
        {
            return Err(R::IncompleteAuthority.into());
        }
        let profile = VerifiedNativeNameProfile::require(&observation.profile_id)?;
        let limit = if observation.configured_max == 32 {
            NATIVE_ROSTER_CAPACITY
        } else {
            observation
                .configured_max
                .clamp(0, i32::from(NATIVE_ROSTER_CAPACITY)) as u8
        };
        let mut accounts = BTreeMap::new();
        for account in observation.accounts {
            if accounts.insert(account.owner, account.revision).is_some() {
                return Err(R::InvalidRoster.into());
            }
        }
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut slots = BTreeSet::new();
        for member in &observation.members {
            if member.name.profile() != profile {
                return Err(NativeEncodedNameError::UnsupportedProfile.into());
            }
            // Validate every observed member (even above a reduced create limit).
            if member.realm != observation.realm
                || !accounts.contains_key(&member.owner)
                || member.id.get() > NATIVE_ROLE_MAX_ID
                || member.slot >= NATIVE_ROSTER_CAPACITY
                || !ids.insert(member.id)
                || !names.insert(member.name.comparison_key().to_vec())
                || !slots.insert((member.owner, member.slot))
            {
                return Err(R::InvalidRoster.into());
            }
        }
        Ok(Self {
            realm: observation.realm,
            profile,
            world_revision: observation.world_revision,
            next_id: observation.next_id,
            limit,
            accounts,
            members: observation.members,
        })
    }

    pub fn profile(&self) -> VerifiedNativeNameProfile {
        self.profile
    }

    pub fn limit(&self) -> u8 {
        self.limit
    }

    fn check_scope(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        owner: AccountId,
    ) -> Result<u64, NativePinnedRosterError> {
        use NativeRosterError as R;
        if realm != self.realm {
            return Err(R::WrongRealm.into());
        }
        if profile_id != self.profile.id() {
            return Err(NativeEncodedNameError::UnsupportedProfile.into());
        }
        self.accounts
            .get(&owner)
            .copied()
            .ok_or(R::UnknownAccount.into())
    }

    /// C684-style bool only, not a reserve or another account's identity.
    pub fn observe_name_available(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        name: &NativeEncodedRoleName,
    ) -> Result<bool, NativePinnedRosterError> {
        self.check_scope(realm, profile_id, caller)?;
        if name.profile() != self.profile {
            return Err(NativeEncodedNameError::UnsupportedProfile.into());
        }
        Ok(!self
            .members
            .iter()
            .any(|m| m.name.ordinal_ignore_case_eq(name)))
    }

    pub fn observe_account_roster(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
    ) -> Result<Vec<NativePinnedRosterMember>, NativePinnedRosterError> {
        self.check_scope(realm, profile_id, caller)?;
        let mut roster: Vec<_> = self
            .members
            .iter()
            .filter(|m| m.owner == caller)
            .cloned()
            .collect();
        roster.sort_unstable_by_key(|m| m.slot);
        Ok(roster)
    }

    pub fn observe_roster_index(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<Option<u16>, NativePinnedRosterError> {
        Ok(self
            .observe_account_roster(realm, profile_id, caller)?
            .iter()
            .position(|member| member.id == id)
            .and_then(|i| u16::try_from(i).ok()))
    }

    /// Reuse the original proved career/capacity/ID rules; the complete pinned realm's
    /// global equivalence key replaces the old ASCII-only comparison. No mutation.
    pub fn plan_allocation(
        &self,
        caller: AccountId,
        request: &NativePinnedRosterRequest,
    ) -> Result<NativePinnedRosterAllocation, NativePinnedRosterError> {
        use NativeRosterError as R;
        if request.owner != caller {
            return Err(R::WrongOwner.into());
        }
        let account_revision = self.check_scope(request.realm, &request.profile_id, caller)?;
        if request.name.profile() != self.profile {
            return Err(NativeEncodedNameError::UnsupportedProfile.into());
        }
        if request.expected_world_revision != self.world_revision
            || request.expected_account_revision != account_revision
        {
            return Err(R::StaleVersion.into());
        }
        let birth_career = NativeBirthCareer::from_raw_creation(request.job, request.raw_branch)?;
        let mut roster = self.observe_account_roster(request.realm, &request.profile_id, caller)?;
        let occupied: BTreeSet<_> = roster.iter().map(|m| m.slot).collect();
        let slot = (0..self.limit)
            .find(|s| !occupied.contains(s))
            .ok_or(R::RosterFull)?;
        if !self.observe_name_available(
            request.realm,
            &request.profile_id,
            caller,
            &request.name,
        )? {
            return Err(R::NameTaken.into());
        }
        let highest = self.members.iter().map(|m| m.id.get()).max().unwrap_or(0);
        let next = u64::try_from(self.next_id.max(1)).map_err(|_| R::IdExhausted)?;
        let id = next.max(highest + 1);
        if id > NATIVE_ROLE_MAX_ID {
            return Err(R::IdExhausted.into());
        }
        let member = NativePinnedRosterMember {
            realm: self.realm,
            owner: caller,
            id: CharacterId::new(id).map_err(|_| R::IdExhausted)?,
            slot,
            name: request.name.clone(),
            birth_career,
        };
        roster.push(member.clone());
        roster.sort_unstable_by_key(|m| m.slot);
        let roster_index = roster
            .iter()
            .position(|m| m.id == member.id)
            .and_then(|i| u16::try_from(i).ok())
            .ok_or(R::InvalidRoster)?;
        Ok(NativePinnedRosterAllocation {
            request: request.clone(),
            member,
            ordered_account_roster: roster,
            roster_index,
            proposed_next_id: u32::try_from(id + 1).map_err(|_| R::IdExhausted)?,
            proposed_world_revision: self
                .world_revision
                .checked_add(1)
                .ok_or(R::RevisionOverflow)?,
            proposed_account_revision: account_revision
                .checked_add(1)
                .ok_or(R::RevisionOverflow)?,
        })
    }
}
