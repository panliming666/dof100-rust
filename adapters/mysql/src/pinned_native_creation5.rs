//! Concrete synthetic SQL C5 bridge. No client listener, real authentication,
//! C5 success from a candidate, or import of generic receipt authority.
use crate::pinned_native_skill::{
    MysqlPinnedSkillAccountObservation, MysqlPinnedSkillBirthReceipt, MysqlPinnedSkillError,
    MysqlPinnedSkillRepository, MysqlPinnedSkillWalletObservation,
};
use dof100_domain::{
    AccountId, NativeRealmKey, NativeRosterError, native_encoded_name::NativeEncodedNameError,
    native_pinned_birth_candidate::NativePinnedBirthCandidateError,
    native_pinned_roster::NativePinnedRosterError,
};
use dof100_server::{
    NativeCreation5PreparationError, NativeCreation5ReceiptFacts, NativeCreation5ReplyParts,
    NativeCreation5RequestScope, NativeCreation5WalletFacts, parse_native_creation5_request,
    project_native_creation5_parts,
};

/// Host-authorized synthetic list boundary observation, bound to this actual
/// repository instance; neither raw input nor public facts create selection.
pub struct TrustedMysqlNativeCreation5Selection<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    account: MysqlPinnedSkillAccountObservation,
}
impl TrustedMysqlNativeCreation5Selection<'_> {
    pub(crate) fn belongs_to(&self, repository: &MysqlPinnedSkillRepository) -> bool {
        std::ptr::eq(self.repository, repository)
    }

    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlNativeCreation5Error {
    WrongSelection,
    StaleSelection,
    NameProfile(NativeEncodedNameError),
    Storage(MysqlPinnedSkillError),
    /// Publication failed validation after commit; never treated as Fail20.
    /// No blind retry; a later observation can establish actual state.
    InvalidCommittedReceipt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedMysqlNativeCreation5 {
    receipt: MysqlPinnedSkillBirthReceipt,
    parts: NativeCreation5ReplyParts,
}
impl CommittedMysqlNativeCreation5 {
    pub fn receipt(&self) -> &MysqlPinnedSkillBirthReceipt {
        &self.receipt
    }
    pub fn parts(&self) -> &NativeCreation5ReplyParts {
        &self.parts
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MysqlNativeCreation5Outcome {
    Committed(Box<CommittedMysqlNativeCreation5>),
    Rejected20,
}

pub struct MysqlNativeCreation5Service<'a> {
    repository: &'a MysqlPinnedSkillRepository,
}
impl<'a> MysqlNativeCreation5Service<'a> {
    pub fn new(repository: &'a MysqlPinnedSkillRepository) -> Self {
        Self { repository }
    }

    /// Caller identity and list-boundary authorization are trusted host
    /// observations, not an authentication endpoint or part of the C5 body.
    pub fn observe_trusted_character_list(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        authorized_caller: AccountId,
    ) -> Result<TrustedMysqlNativeCreation5Selection<'a>, MysqlNativeCreation5Error> {
        let account = self
            .repository
            .observe_account(realm, profile_id, authorized_caller)
            .map_err(MysqlNativeCreation5Error::Storage)?;
        Ok(TrustedMysqlNativeCreation5Selection {
            repository: self.repository,
            account,
        })
    }

    pub fn create(
        &self,
        authorized_caller: AccountId,
        selected: &TrustedMysqlNativeCreation5Selection<'_>,
        body: &[u8],
        trusted_utc_seconds: i64,
    ) -> Result<MysqlNativeCreation5Outcome, MysqlNativeCreation5Error> {
        use MysqlNativeCreation5Error as E;
        use MysqlNativeCreation5Outcome as O;
        if !std::ptr::eq(self.repository, selected.repository)
            || selected.account.owner != authorized_caller
        {
            return Err(E::WrongSelection);
        }
        let before = &selected.account;
        let current = self
            .repository
            .observe_account(before.realm, before.profile.id(), authorized_caller)
            .map_err(E::Storage)?;
        if &current != before {
            return Err(E::StaleSelection);
        }
        let wallet = before
            .wallet
            .ok_or(E::Storage(MysqlPinnedSkillError::UnknownWallet))?;
        let request = match parse_native_creation5_request(scope(before), body) {
            Ok(request) => request,
            Err(NativeCreation5PreparationError::Rejected20) => return Ok(O::Rejected20),
            Err(NativeCreation5PreparationError::NameProfile(e)) => return Err(E::NameProfile(e)),
        };
        // The candidate is created from an independently locked actual SQL
        // observation. Its world/account versions are from the issued list.
        let candidate =
            match self
                .repository
                .plan_birth(authorized_caller, &request, trusted_utc_seconds)
            {
                Ok(candidate) => candidate,
                Err(MysqlPinnedSkillError::Candidate(NativePinnedBirthCandidateError::Roster(
                    NativePinnedRosterError::Roster(
                        NativeRosterError::UnsupportedCareer
                        | NativeRosterError::NameTaken
                        | NativeRosterError::RosterFull
                        | NativeRosterError::IdExhausted,
                    ),
                ))) => return Ok(O::Rejected20),
                Err(e) => return Err(E::Storage(e)),
            };
        let allocation = candidate.allocation();
        // Exact C5 ACK bounds are known before any actual publication. The
        // complete snapshot is validated by the actual SQL transaction.
        if allocation.roster_index() >= 50
            || !(1..=12).contains(&allocation.member().name.raw().len())
        {
            return Err(E::InvalidCommittedReceipt);
        }
        // Existing concrete SQL commit revalidates under realm/account lock,
        // checks actual wallet, uses unique constraints and version CAS,
        // complete locked readback, then only actual COMMIT returns receipt.
        // A concurrency failure or unknown commit remains an error, not Fail20.
        let receipt = self
            .repository
            .commit_birth(authorized_caller, &candidate, Some(wallet))
            .map_err(E::Storage)?;
        let role = receipt.role();
        let account = receipt.account();
        let parts = project_native_creation5_parts(
            &candidate,
            wallet_facts(wallet),
            NativeCreation5ReceiptFacts {
                scope: scope(account),
                wallet: account.wallet.map(wallet_facts),
                role_identity: role.identity(),
                role_revision: role.revision(),
                role_profile: role.birth().profile(),
                role_items: role.birth().items(),
                roster_index: receipt.roster_index(),
                next_id: receipt.next_id(),
                roster: &account.roster,
                live_roster: receipt.live_roster(),
            },
        )
        .map_err(|_| E::InvalidCommittedReceipt)?;
        Ok(O::Committed(Box::new(CommittedMysqlNativeCreation5 {
            receipt,
            parts,
        })))
    }
}
fn scope(account: &MysqlPinnedSkillAccountObservation) -> NativeCreation5RequestScope {
    NativeCreation5RequestScope {
        realm: account.realm,
        owner: account.owner,
        profile: account.profile,
        world_revision: account.world_revision,
        roster_revision: account.roster_revision,
    }
}
fn wallet_facts(wallet: MysqlPinnedSkillWalletObservation) -> NativeCreation5WalletFacts {
    NativeCreation5WalletFacts {
        realm: wallet.realm(),
        owner: wallet.owner(),
        profile: wallet.profile(),
        amount: wallet.amount(),
        revision: wallet.revision(),
    }
}
