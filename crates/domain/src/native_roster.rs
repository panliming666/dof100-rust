//! Original ordinary role identity allocation, pure plan in a closed synthetic ASCII realm.
//! Not C5 creation, a reservation, authentication, a character constructor or a persistence API.
use crate::{AccountId, CharacterId};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

pub const NATIVE_ROSTER_CAPACITY: u8 = 50;
pub const NATIVE_ROLE_NAME_BYTES: usize = 12;
pub const NATIVE_ROLE_MAX_ID: u64 = u16::MAX as u64;
const CREATION_BRANCH_COUNTS: [u8; 16] = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct NativeRealmKey(NonZeroU64);
impl NativeRealmKey {
    /// Independent trusted world identity, not a C5 field or a client server-group value.
    pub fn new(value: NonZeroU64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0.get()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeRosterCompleteness {
    Unknown,
    CompleteClosedAsciiSyntheticRealm,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeRosterError {
    IncompleteAuthority,
    UnsupportedName,
    UnsupportedCareer,
    InvalidRoster,
    UnknownAccount,
    WrongRealm,
    WrongOwner,
    StaleVersion,
    NameTaken,
    RosterFull,
    IdExhausted,
    RevisionOverflow,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeAsciiRoleName {
    raw: String,
    comparison_key: String,
}
impl NativeAsciiRoleName {
    /// Exact printable ASCII subset of the original roundtripped GB18030 1..12-byte name.
    /// Non-ASCII names are unsupported, not assumed invalid in the original Chinese client.
    pub fn new(raw: &[u8]) -> Result<Self, NativeRosterError> {
        if raw.is_empty()
            || raw.len() > NATIVE_ROLE_NAME_BYTES
            || !raw.iter().all(|b| (0x20..=0x7e).contains(b))
            || raw.iter().all(|&b| b == b' ')
        {
            return Err(NativeRosterError::UnsupportedName);
        }
        let raw = std::str::from_utf8(raw)
            .map_err(|_| NativeRosterError::UnsupportedName)?
            .to_owned();
        let comparison_key = raw.to_ascii_uppercase();
        Ok(Self {
            raw,
            comparison_key,
        })
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    /// Exact ASCII-only OrdinalIgnoreCase equivalence in this closed realm, not a Unicode key.
    pub fn comparison_key(&self) -> &str {
        &self.comparison_key
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeBirthCareer {
    job: u8,
    branch: u8,
}
impl NativeBirthCareer {
    /// Canonical 77 branches from CharacterStats growth count intersected with actual nonempty
    /// initial-job-skills groups. C5 raw 1 for single-career job9/10 normalizes to branch0.
    pub fn from_raw_creation(job: u8, raw_branch: u8) -> Result<Self, NativeRosterError> {
        let count = *CREATION_BRANCH_COUNTS
            .get(usize::from(job))
            .ok_or(NativeRosterError::UnsupportedCareer)?;
        if raw_branch > 5 {
            return Err(NativeRosterError::UnsupportedCareer);
        }
        let branch = if matches!(job, 9 | 10) && raw_branch == 1 {
            0
        } else {
            raw_branch
        };
        if branch >= count {
            return Err(NativeRosterError::UnsupportedCareer);
        }
        Ok(Self { job, branch })
    }
    pub fn job(self) -> u8 {
        self.job
    }
    pub fn branch(self) -> u8 {
        self.branch
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeRosterAccount {
    pub owner: AccountId,
    pub revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeRosterMember {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub id: CharacterId,
    pub slot: u8,
    pub name: NativeAsciiRoleName,
    /// Birth identity, not a claim about current level, awakening, gear or skills.
    pub birth_career: NativeBirthCareer,
}

pub struct NativeRosterObservation {
    pub completeness: NativeRosterCompleteness,
    pub realm: NativeRealmKey,
    pub world_revision: u64,
    /// The original signed next-id field may be stale/nonpositive. Allocation normalizes it
    /// against existing highest ID and starts at >=1. 65536 is the permanent exhausted sentinel.
    pub next_id: i32,
    /// Original config: legacy value32 means50, others clamped0..50.
    pub configured_max: i32,
    pub accounts: Vec<NativeRosterAccount>,
    pub members: Vec<NativeRosterMember>,
}

/// Immutable, fully scoped synthetic observation. No mutation/apply/reserve or generic store bridge.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeRealmRosterView {
    realm: NativeRealmKey,
    world_revision: u64,
    next_id: i32,
    limit: u8,
    accounts: BTreeMap<AccountId, u64>,
    members: Vec<NativeRosterMember>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeRosterRequest {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub expected_world_revision: u64,
    pub expected_account_revision: u64,
    pub name: NativeAsciiRoleName,
    pub job: u8,
    pub raw_branch: u8,
}

/// Uncommitted identity candidate only. No actual role, reservation, wire ACK or valid receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeRosterAllocation {
    member: NativeRosterMember,
    ordered_account_roster: Vec<NativeRosterMember>,
    roster_index: u16,
    proposed_next_id: u32,
    proposed_world_revision: u64,
    proposed_account_revision: u64,
}

impl NativeRosterAllocation {
    pub fn member(&self) -> &NativeRosterMember {
        &self.member
    }
    pub fn ordered_account_roster(&self) -> &[NativeRosterMember] {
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
}

impl NativeRealmRosterView {
    /// Trusted synthetic caller must certify the complete closed ASCII realm, including all
    /// existing accounts and roles. Unknown/non-ASCII real data cannot be imported by this API.
    pub fn new_trusted(observation: NativeRosterObservation) -> Result<Self, NativeRosterError> {
        use NativeRosterError as E;
        if observation.completeness != NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm {
            return Err(E::IncompleteAuthority);
        }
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
                return Err(E::InvalidRoster);
            }
        }
        let mut ids = BTreeSet::new();
        let mut names = BTreeSet::new();
        let mut slots = BTreeSet::new();
        for member in &observation.members {
            // A reduced create limit does not hide already-existing legal slots.
            if member.realm != observation.realm
                || !accounts.contains_key(&member.owner)
                || member.id.get() > NATIVE_ROLE_MAX_ID
                || member.slot >= NATIVE_ROSTER_CAPACITY
                || !ids.insert(member.id)
                || !names.insert(member.name.comparison_key().to_owned())
                || !slots.insert((member.owner, member.slot))
            {
                return Err(E::InvalidRoster);
            }
        }
        Ok(Self {
            realm: observation.realm,
            world_revision: observation.world_revision,
            next_id: observation.next_id,
            limit,
            accounts,
            members: observation.members,
        })
    }

    pub fn limit(&self) -> u8 {
        self.limit
    }

    fn check_scope(
        &self,
        realm: NativeRealmKey,
        owner: AccountId,
    ) -> Result<u64, NativeRosterError> {
        if self.realm != realm {
            return Err(NativeRosterError::WrongRealm);
        }
        self.accounts
            .get(&owner)
            .copied()
            .ok_or(NativeRosterError::UnknownAccount)
    }

    /// C684-style observation only: no owner's data is revealed, no name is reserved.
    pub fn observe_name_available(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        name: &NativeAsciiRoleName,
    ) -> Result<bool, NativeRosterError> {
        self.check_scope(realm, caller)?;
        Ok(!self
            .members
            .iter()
            .any(|m| m.name.comparison_key() == name.comparison_key()))
    }

    pub fn observe_account_roster(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
    ) -> Result<Vec<NativeRosterMember>, NativeRosterError> {
        self.check_scope(realm, caller)?;
        let mut roster: Vec<_> = self
            .members
            .iter()
            .filter(|m| m.owner == caller)
            .cloned()
            .collect();
        roster.sort_unstable_by_key(|m| m.slot);
        Ok(roster)
    }

    /// Sparse existing roster positions illustrate that roster index is not a slot or character ID.
    pub fn observe_roster_index(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<Option<u16>, NativeRosterError> {
        Ok(self
            .observe_account_roster(realm, caller)?
            .iter()
            .position(|m| m.id == id)
            .and_then(|i| u16::try_from(i).ok()))
    }

    /// Entire allocation is a pure proposal, version bound. Two stale proposals cannot reserve
    /// anything here. Actual creation must later recheck and persist the full fresh profile atomically.
    pub fn plan_allocation(
        &self,
        caller: AccountId,
        request: &NativeRosterRequest,
    ) -> Result<NativeRosterAllocation, NativeRosterError> {
        use NativeRosterError as E;
        if request.owner != caller {
            return Err(E::WrongOwner);
        }
        let account_revision = self.check_scope(request.realm, caller)?;
        if request.expected_world_revision != self.world_revision
            || request.expected_account_revision != account_revision
        {
            return Err(E::StaleVersion);
        }
        let birth_career = NativeBirthCareer::from_raw_creation(request.job, request.raw_branch)?;
        let mut roster = self.observe_account_roster(request.realm, caller)?;
        let occupied: BTreeSet<_> = roster.iter().map(|m| m.slot).collect();
        let slot = (0..self.limit)
            .find(|s| !occupied.contains(s))
            .ok_or(E::RosterFull)?;
        if !self.observe_name_available(request.realm, caller, &request.name)? {
            return Err(E::NameTaken);
        }
        let highest = self.members.iter().map(|m| m.id.get()).max().unwrap_or(0);
        let next = u64::try_from(self.next_id.max(1)).map_err(|_| E::IdExhausted)?;
        let id = next.max(highest + 1);
        if id > NATIVE_ROLE_MAX_ID {
            return Err(E::IdExhausted);
        }
        let member = NativeRosterMember {
            realm: self.realm,
            owner: caller,
            id: CharacterId::new(id).map_err(|_| E::IdExhausted)?,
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
            .ok_or(E::InvalidRoster)?;
        Ok(NativeRosterAllocation {
            member,
            ordered_account_roster: roster,
            roster_index,
            proposed_next_id: u32::try_from(id + 1).map_err(|_| E::IdExhausted)?,
            proposed_world_revision: self
                .world_revision
                .checked_add(1)
                .ok_or(E::RevisionOverflow)?,
            proposed_account_revision: account_revision
                .checked_add(1)
                .ok_or(E::RevisionOverflow)?,
        })
    }
}
