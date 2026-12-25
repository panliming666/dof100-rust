//! Closed, already-authorized synthetic account creation bridge, not authentication or networking.
use dof100_domain::{
    AccountId, NativeBirthCareer, NativeRealmKey, NativeRosterError,
    native_encoded_name::{NativeEncodedNameError, NativeEncodedRoleName},
    native_pinned_birth_candidate::NativePinnedBirthCandidateError,
    native_pinned_roster::{NativePinnedRosterError, NativePinnedRosterRequest},
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, NativePinnedBirthAccountObservation,
    NativePinnedBirthReceipt,
};
use dof100_wire::{
    NativeCreation5Accepted, NativeCreation5Reply, NativeCreation5Request, NativeRoster2,
    NativeRoster2Row,
};

/// The trusted host, not any C5 bytes, supplies this observation after independently authorizing
/// the caller and placing it at the synthetic character-list boundary.
pub struct TrustedNativeCreation5Selection<'a> {
    repository: &'a MemoryNativeBirthRepository,
    account: NativePinnedBirthAccountObservation,
}

impl TrustedNativeCreation5Selection<'_> {
    pub fn account(&self) -> &NativePinnedBirthAccountObservation {
        &self.account
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeCreation5Error {
    WrongSelection,
    StaleSelection,
    NameProfile(NativeEncodedNameError),
    Storage(MemoryNativeBirthError),
    InvalidCommittedReceipt,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CommittedNativeCreation5 {
    receipt: NativePinnedBirthReceipt,
    ack: NativeCreation5Reply,
    roster: NativeRoster2,
}

impl CommittedNativeCreation5 {
    pub fn receipt(&self) -> &NativePinnedBirthReceipt {
        &self.receipt
    }

    pub fn ack(&self) -> &NativeCreation5Reply {
        &self.ack
    }

    pub fn roster(&self) -> &NativeRoster2 {
        &self.roster
    }
}

/// Source-proven offline C5 ACK and ordinary N2 from the same committed complete roster.
/// No additional roster notifications, real authentication or network dispatch.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NativeCreation5Outcome {
    Committed(Box<CommittedNativeCreation5>),
    Rejected20,
}

pub struct NativeCreation5Service<'a> {
    repository: &'a MemoryNativeBirthRepository,
}

impl<'a> NativeCreation5Service<'a> {
    pub fn new(repository: &'a MemoryNativeBirthRepository) -> Self {
        Self { repository }
    }

    pub fn observe_trusted_character_list(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        authorized_caller: AccountId,
    ) -> Result<TrustedNativeCreation5Selection<'a>, NativeCreation5Error> {
        let account = self
            .repository
            .observe_pinned_account(realm, profile_id, authorized_caller)
            .map_err(NativeCreation5Error::Storage)?;
        Ok(TrustedNativeCreation5Selection {
            repository: self.repository,
            account,
        })
    }

    pub fn create(
        &self,
        authorized_caller: AccountId,
        selected: &TrustedNativeCreation5Selection<'_>,
        body: &[u8],
        trusted_utc_seconds: i64,
    ) -> Result<NativeCreation5Outcome, NativeCreation5Error> {
        use NativeCreation5Error as E;
        use NativeCreation5Outcome as O;
        if !std::ptr::eq(self.repository, selected.repository)
            || selected.account.owner() != authorized_caller
        {
            return Err(E::WrongSelection);
        }
        let before = &selected.account;
        let current = self
            .repository
            .observe_pinned_account(before.realm(), before.profile().id(), authorized_caller)
            .map_err(E::Storage)?;
        if &current != before {
            return Err(E::StaleSelection);
        }
        if before.wallet().is_none() {
            return Err(E::Storage(MemoryNativeBirthError::UnknownWallet));
        }
        let Ok(raw) = NativeCreation5Request::decode(body) else {
            return Ok(O::Rejected20);
        };
        let name = match NativeEncodedRoleName::new(before.profile(), raw.name()) {
            Ok(name) => name,
            Err(
                NativeEncodedNameError::InvalidLength
                | NativeEncodedNameError::NonCanonicalEncoding
                | NativeEncodedNameError::Control
                | NativeEncodedNameError::Blank,
            ) => return Ok(O::Rejected20),
            Err(err) => return Err(E::NameProfile(err)),
        };
        if NativeBirthCareer::from_raw_creation(raw.job(), raw.raw_branch()).is_err() {
            return Ok(O::Rejected20);
        }
        let request = NativePinnedRosterRequest {
            realm: before.realm(),
            profile_id: before.profile().id().to_owned(),
            owner: authorized_caller,
            expected_world_revision: before.world_revision(),
            expected_account_revision: before.roster_revision(),
            name,
            job: raw.job(),
            raw_branch: raw.raw_branch(),
        };
        let candidate = match self.repository.plan_pinned_birth(
            authorized_caller,
            &request,
            trusted_utc_seconds,
        ) {
            Ok(candidate) => candidate,
            Err(MemoryNativeBirthError::PinnedCandidate(
                NativePinnedBirthCandidateError::Roster(NativePinnedRosterError::Roster(
                    NativeRosterError::UnsupportedCareer
                    | NativeRosterError::NameTaken
                    | NativeRosterError::RosterFull
                    | NativeRosterError::IdExhausted,
                )),
            )) => return Ok(O::Rejected20),
            Err(err) => return Err(E::Storage(err)),
        };
        let allocation = candidate.allocation();
        // Prove the reply is representable before publication. Do not expose this proposal.
        let accepted =
            NativeCreation5Accepted::new(allocation.roster_index(), allocation.member().name.raw())
                .map_err(|_| E::InvalidCommittedReceipt)?;
        let receipt = self
            .repository
            .commit_pinned_birth(authorized_caller, &candidate, before.wallet())
            .map_err(E::Storage)?;
        // The actual sealed publication, not the client or candidate alone, licenses the ACK.
        if receipt.role().identity() != allocation.member()
            || receipt.role().revision() != 0
            || receipt.role().birth_profile() != candidate.profile()
            || receipt.role().items() != candidate.items()
            || receipt.roster_index() != accepted.roster_index()
            || receipt.role().identity().name.raw() != accepted.name()
            || receipt.next_id() != allocation.proposed_next_id()
            || receipt.account().realm() != before.realm()
            || receipt.account().owner() != authorized_caller
            || receipt.account().profile() != before.profile()
            || receipt.account().wallet() != before.wallet()
            || receipt.account().world_revision() != allocation.proposed_world_revision()
            || receipt.account().roster_revision() != allocation.proposed_account_revision()
            || receipt.account().roster() != allocation.ordered_account_roster()
        {
            return Err(E::InvalidCommittedReceipt);
        }
        // Projection is from the same prevalidated, locked actual publication. An unexpected
        // mismatch after publication is not Fail20 and must never be retried as a rejection.
        let snapshot = receipt.live_roster();
        if snapshot.realm != receipt.account().realm()
            || snapshot.owner != receipt.account().owner()
            || snapshot.profile != receipt.account().profile()
            || snapshot.world_revision != receipt.account().world_revision()
            || snapshot.roster_revision != receipt.account().roster_revision()
            || snapshot
                .rows
                .iter()
                .map(|row| &row.identity)
                .ne(receipt.account().roster())
        {
            return Err(E::InvalidCommittedReceipt);
        }
        let rows = snapshot
            .rows
            .iter()
            .map(|row| {
                NativeRoster2Row::new(
                    row.identity.name.raw().to_vec(),
                    row.identity.birth_career.job(),
                    row.grow,
                    row.level,
                    row.worn.clone(),
                )
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| E::InvalidCommittedReceipt)?;
        let roster = NativeRoster2::new(u16::from(snapshot.configured_slots), rows)
            .map_err(|_| E::InvalidCommittedReceipt)?;
        Ok(O::Committed(Box::new(CommittedNativeCreation5 {
            receipt,
            ack: NativeCreation5Reply::Accepted(accepted),
            roster,
        })))
    }
}
