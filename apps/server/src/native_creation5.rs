//! Closed, already-authorized synthetic account creation bridge, not authentication or networking.
use crate::{
    NativeCreation5PreparationError, NativeCreation5ReceiptFacts, NativeCreation5ReplyParts,
    NativeCreation5RequestScope, NativeCreation5WalletFacts, parse_native_creation5_request,
    project_native_creation5_parts,
};
use dof100_domain::{
    AccountId, NativeRealmKey, NativeRosterError, native_encoded_name::NativeEncodedNameError,
    native_pinned_birth_candidate::NativePinnedBirthCandidateError,
    native_pinned_roster::NativePinnedRosterError,
};
use dof100_storage::memory_native_birth::{
    MemoryNativeBirthError, MemoryNativeBirthRepository, NativePinnedBirthAccountObservation,
    NativePinnedBirthReceipt, NativePinnedCeraObservation,
};
use dof100_wire::{NativeCreation5Accepted, NativeCreation5Reply, NativeRoster2};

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

    pub(crate) fn belongs_to(&self, repository: &MemoryNativeBirthRepository) -> bool {
        std::ptr::eq(self.repository, repository)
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
    parts: NativeCreation5ReplyParts,
}

impl CommittedNativeCreation5 {
    pub fn receipt(&self) -> &NativePinnedBirthReceipt {
        &self.receipt
    }

    pub fn ack(&self) -> &NativeCreation5Reply {
        self.parts.ack()
    }

    pub fn roster(&self) -> &NativeRoster2 {
        self.parts.roster()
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
        let wallet = before
            .wallet()
            .ok_or(E::Storage(MemoryNativeBirthError::UnknownWallet))?;
        let request = match parse_native_creation5_request(scope(before), body) {
            Ok(request) => request,
            Err(NativeCreation5PreparationError::Rejected20) => return Ok(O::Rejected20),
            Err(NativeCreation5PreparationError::NameProfile(error)) => {
                return Err(E::NameProfile(error));
            }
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
        NativeCreation5Accepted::new(allocation.roster_index(), allocation.member().name.raw())
            .map_err(|_| E::InvalidCommittedReceipt)?;
        let receipt = self
            .repository
            .commit_pinned_birth(authorized_caller, &candidate, before.wallet())
            .map_err(E::Storage)?;
        // Only the actual sealed publication licenses the reply. A projection mismatch
        // after publication is never Fail20 or permission to retry as a rejection.
        if receipt.account().wallet() != Some(wallet) {
            return Err(E::InvalidCommittedReceipt);
        }
        let parts = project_native_creation5_parts(
            &candidate,
            wallet_facts(wallet),
            NativeCreation5ReceiptFacts {
                scope: scope(receipt.account()),
                wallet: receipt.account().wallet().map(wallet_facts),
                role_identity: receipt.role().identity(),
                role_revision: receipt.role().revision(),
                role_profile: receipt.role().birth_profile(),
                role_items: receipt.role().items(),
                roster_index: receipt.roster_index(),
                next_id: receipt.next_id(),
                roster: receipt.account().roster(),
                live_roster: receipt.live_roster(),
            },
        )
        .map_err(|_| E::InvalidCommittedReceipt)?;
        Ok(O::Committed(Box::new(CommittedNativeCreation5 {
            receipt,
            parts,
        })))
    }
}

fn scope(account: &NativePinnedBirthAccountObservation) -> NativeCreation5RequestScope {
    NativeCreation5RequestScope {
        realm: account.realm(),
        owner: account.owner(),
        profile: account.profile(),
        world_revision: account.world_revision(),
        roster_revision: account.roster_revision(),
    }
}

fn wallet_facts(wallet: NativePinnedCeraObservation) -> NativeCreation5WalletFacts {
    NativeCreation5WalletFacts {
        realm: wallet.realm(),
        owner: wallet.owner(),
        profile: wallet.profile(),
        amount: wallet.amount(),
        revision: wallet.revision(),
    }
}
