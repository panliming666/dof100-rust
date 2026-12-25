//! Actual atomic in-memory birth for an explicitly provisioned closed synthetic realm.
//! This is not a CharacterRepository, File/MySQL adapter, C5 wire or real account service.
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, NativeRealmRosterView, NativeRosterAccount,
    NativeRosterCompleteness, NativeRosterError, NativeRosterMember, NativeRosterObservation,
    NativeRosterRequest,
    native_birth_candidate::{
        NativeBirthCandidate, NativeBirthCandidateError, plan_native_birth_candidate,
    },
    native_birth_item_ledger::NativeBirthItemLedger,
    native_fresh_role::NativeFreshRoleProfile,
    native_initial_career::InitialSkill,
    native_level_progression::OriginalLevelXp,
    native_skill179::NativeSkill179State,
    native_starter_move::{NativeStarterMoveState, StarterMoveScope},
};
use dof100_domain::{
    native_encoded_name::{NativeEncodedNameError, VerifiedNativeNameProfile},
    native_pinned_birth_candidate::NativePinnedBirthCandidateError,
    native_pinned_roster::NativePinnedRosterError,
    native_shared_materials::SharedMaterialBalances,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
    sync::RwLock,
};

#[path = "memory_native_fresh_deletion.rs"]
mod fresh_deletion;
pub use fresh_deletion::{
    FreshRoleDeletionRequest, MemoryFreshDeletionError, MemoryFreshDeletionReceipt,
    NativeFreshDeletionSelection,
};

#[path = "memory_native_pinned_birth.rs"]
mod pinned;
pub use pinned::{
    MemoryNativePendingEntryError, MemoryNativeSelectionError, MemoryNativeSharedDocumentError,
    MemoryPinnedFreshDeletionReceipt, MemoryPinnedSkill179Receipt, MemoryPinnedStarterMoveReceipt,
    MemoryPinnedTutorialLevelReceipt, MemoryPinnedTutorialReceipt, MemoryPinnedTutorialStart,
    NativePinnedBirthAccountObservation, NativePinnedBirthReceipt, NativePinnedCeraObservation,
    NativePinnedCommittedRoleRecord, NativePinnedFreshDeletionSelection,
    NativePinnedMemoryPendingEntryConnection, NativePinnedMemoryPendingEntryReservation,
    NativePinnedMemorySelectionAdmission, NativePinnedMemorySelectionList,
    NativePinnedMaterialObservation,
    NativePinnedMemorySharedDocumentObservation, NativePinnedMemorySkill179Selection,
    NativePinnedMemoryStarterSelection, NativePinnedMemoryTutorialSession,
    PinnedFreshRoleDeletionRequest, SyntheticPinnedPostTutorialTownObservation,
};

#[path = "memory_native_starter_move.rs"]
mod starter_move;
pub use starter_move::{
    MemoryStarterMoveError, MemoryStarterMoveReceipt, NativeMemoryStarterSelection,
};

#[path = "memory_native_tutorial.rs"]
mod tutorial;
pub use tutorial::{
    MemoryFixedGoldError, MemoryFixedGoldReceipt, MemorySkill179Error, MemorySkill179Receipt,
    MemoryTutorialError, MemoryTutorialLevelError, MemoryTutorialLevelReceipt,
    MemoryTutorialReceipt, MemoryTutorialStart, NativeMemorySkill179Selection,
    NativeMemoryTutorialSession, SyntheticPostTutorialTownObservation,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntheticCeraSeed {
    pub amount: i32,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntheticBirthAccount {
    pub owner: AccountId,
    pub roster_revision: u64,
    /// None is unknown, never another spelling of a known zero balance.
    pub wallet: Option<SyntheticCeraSeed>,
}

/// Explicit new synthetic realm only; no import or restore of existing roles.
pub struct SyntheticBirthRealm {
    pub realm: NativeRealmKey,
    pub world_revision: u64,
    pub next_id: i32,
    pub configured_max: i32,
    pub accounts: Vec<SyntheticBirthAccount>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryNativeBirthError {
    InvalidGenesis,
    Unavailable,
    WrongRealm,
    UnknownAccount,
    UnknownWallet,
    WalletMismatch,
    Candidate(NativeBirthCandidateError),
    Roster(NativeRosterError),
    AllocationMismatch,
    RoleNotFound,
    WrongNameMode,
    PinnedProfile(NativeEncodedNameError),
    PinnedCandidate(NativePinnedBirthCandidateError),
    PinnedRoster(NativePinnedRosterError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeCeraObservation {
    realm: NativeRealmKey,
    owner: AccountId,
    amount: i32,
    revision: u64,
}
impl NativeCeraObservation {
    pub fn realm(self) -> NativeRealmKey {
        self.realm
    }
    pub fn owner(self) -> AccountId {
        self.owner
    }
    pub fn amount(self) -> i32 {
        self.amount
    }
    pub fn revision(self) -> u64 {
        self.revision
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeBirthAccountObservation {
    realm: NativeRealmKey,
    owner: AccountId,
    world_revision: u64,
    roster_revision: u64,
    wallet: Option<NativeCeraObservation>,
    roster: Vec<NativeRosterMember>,
}
impl NativeBirthAccountObservation {
    pub fn realm(&self) -> NativeRealmKey {
        self.realm
    }
    pub fn owner(&self) -> AccountId {
        self.owner
    }
    pub fn world_revision(&self) -> u64 {
        self.world_revision
    }
    pub fn roster_revision(&self) -> u64 {
        self.roster_revision
    }
    pub fn wallet(&self) -> Option<NativeCeraObservation> {
        self.wallet
    }
    pub fn roster(&self) -> &[NativeRosterMember] {
        &self.roster
    }
}

/// Sole live raw native quest authority for a newly committed native role.
/// Not initialized by a bare birth candidate or existing legacy role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeLiveQuestLedger {
    raw_accepted: Vec<u32>,
    raw_completed: Vec<u32>,
}
impl NativeLiveQuestLedger {
    fn fresh() -> Self {
        Self {
            raw_accepted: Vec::new(),
            raw_completed: Vec::new(),
        }
    }
    pub fn raw_accepted(&self) -> &[u32] {
        &self.raw_accepted
    }
    pub fn raw_completed(&self) -> &[u32] {
        &self.raw_completed
    }
}

/// Only the successful Memory birth repository creates this record.
/// Birth profile describes immutable original initialization facts; its
/// empty planned raw arrays are not the live quest ledger. No Cera copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeCommittedRoleRecord {
    identity: NativeRosterMember,
    revision: u64,
    birth_profile: NativeFreshRoleProfile,
    items: NativeBirthItemLedger,
    live_starter: NativeStarterMoveState,
    live_progression: OriginalLevelXp,
    live_gold: u32,
    fixed_gold_receipts: BTreeSet<(NonZeroU64, u16)>,
    // None explicitly means the unchanged original Lv1 skill profile.
    // Some is the sole complete live skill ledger from actual Lv2 onward.
    live_skill179: Option<NativeSkill179State>,
    native_quests: NativeLiveQuestLedger,
    tutorial_finished: bool,
}
impl NativeCommittedRoleRecord {
    pub fn identity(&self) -> &NativeRosterMember {
        &self.identity
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn birth_profile(&self) -> &NativeFreshRoleProfile {
        &self.birth_profile
    }
    /// Immutable historical birth ledger, NOT the current equipment inventory.
    /// NRB1 encodes only a role at its original revision zero.
    pub fn items(&self) -> &NativeBirthItemLedger {
        &self.items
    }
    /// Sole current starter asset authority, read-only outside this repository.
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        &self.live_starter
    }
    /// Sole actual role gold balance, separate from account Cera and immutable birth history.
    pub fn live_gold(&self) -> u32 {
        self.live_gold
    }
    /// Actual committed run-local fixed pickup identity, not an award authorization.
    pub fn fixed_tutorial_gold_received(&self, run: NonZeroU64, key: u16) -> bool {
        self.fixed_gold_receipts.contains(&(run, key))
    }
    /// Sole current level/EXP; the birth profile remains immutable history.
    pub fn live_progression(&self) -> OriginalLevelXp {
        self.live_progression
    }
    /// Current complete skill rows: immutable initial history at Lv1 only,
    /// the sole initialized live ledger after the actual Lv2 transaction.
    pub fn current_skills(&self) -> &[InitialSkill] {
        self.live_skill179.as_ref().map_or(
            self.birth_profile.career().skills(),
            NativeSkill179State::skills,
        )
    }
    pub fn current_skill_paid_sp(&self) -> u16 {
        self.live_skill179
            .as_ref()
            .map_or(0, NativeSkill179State::paid_sp)
    }
    pub fn live_skill179(&self) -> Option<&NativeSkill179State> {
        self.live_skill179.as_ref()
    }
    /// Actual live role flag; the birth profile remains immutable historical initialization.
    pub fn tutorial_finished(&self) -> bool {
        self.tutorial_finished
    }
    pub fn native_quests(&self) -> &NativeLiveQuestLedger {
        &self.native_quests
    }
}

/// Result from an actual successful Memory publication, not a wire ACK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeBirthReceipt {
    role: NativeCommittedRoleRecord,
    account: NativeBirthAccountObservation,
    roster_index: u16,
    next_id: u32,
}
impl NativeBirthReceipt {
    pub fn role(&self) -> &NativeCommittedRoleRecord {
        &self.role
    }
    pub fn account(&self) -> &NativeBirthAccountObservation {
        &self.account
    }
    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }
    pub fn next_id(&self) -> u32 {
        self.next_id
    }
}

#[derive(Clone)]
struct RealmState<R> {
    realm: NativeRealmKey,
    world_revision: u64,
    next_id: i32,
    configured_max: i32,
    accounts: BTreeMap<AccountId, SyntheticBirthAccount>,
    roles: BTreeMap<CharacterId, R>,
    // One account-owned value under the same realm lock. None = unsupported.
    account_materials: Option<BTreeMap<AccountId, SharedMaterialBalances>>,
    // None = unsupported in this mode, never a fresh missing document.
    shared_document: Option<pinned::MemorySharedDocumentState>,
}
impl RealmState<NativeCommittedRoleRecord> {
    fn view(&self) -> Result<NativeRealmRosterView, MemoryNativeBirthError> {
        NativeRealmRosterView::new_trusted(NativeRosterObservation {
            completeness: NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm,
            realm: self.realm,
            world_revision: self.world_revision,
            next_id: self.next_id,
            configured_max: self.configured_max,
            accounts: self
                .accounts
                .values()
                .map(|account| NativeRosterAccount {
                    owner: account.owner,
                    revision: account.roster_revision,
                })
                .collect(),
            members: self
                .roles
                .values()
                .map(|role| role.identity.clone())
                .collect(),
        })
        .map_err(MemoryNativeBirthError::Roster)
    }

    fn observe(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
    ) -> Result<NativeBirthAccountObservation, MemoryNativeBirthError> {
        let account = self.account(realm, caller)?;
        let roster = self
            .view()?
            .observe_account_roster(realm, caller)
            .map_err(MemoryNativeBirthError::Roster)?;
        Ok(NativeBirthAccountObservation {
            realm,
            owner: caller,
            world_revision: self.world_revision,
            roster_revision: account.roster_revision,
            wallet: account.wallet.map(|wallet| NativeCeraObservation {
                realm,
                owner: caller,
                amount: wallet.amount,
                revision: wallet.revision,
            }),
            roster,
        })
    }
}

/// Shared realm state mechanics; each mode has exactly one typed role map.
impl<R: Clone> RealmState<R> {
    fn genesis(genesis: SyntheticBirthRealm) -> Result<Self, MemoryNativeBirthError> {
        use MemoryNativeBirthError as E;
        let mut accounts = BTreeMap::new();
        for account in genesis.accounts {
            if account.wallet.is_some_and(|wallet| wallet.amount < 0)
                || accounts.insert(account.owner, account).is_some()
            {
                return Err(E::InvalidGenesis);
            }
        }
        Ok(Self {
            realm: genesis.realm,
            world_revision: genesis.world_revision,
            next_id: genesis.next_id,
            configured_max: genesis.configured_max,
            accounts,
            roles: BTreeMap::new(),
            account_materials: None,
            shared_document: None,
        })
    }

    fn account(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
    ) -> Result<&SyntheticBirthAccount, MemoryNativeBirthError> {
        if realm != self.realm {
            return Err(MemoryNativeBirthError::WrongRealm);
        }
        self.accounts
            .get(&caller)
            .ok_or(MemoryNativeBirthError::UnknownAccount)
    }

    fn stage_birth(
        &self,
        caller: AccountId,
        change: BirthStateTransition,
        role: R,
    ) -> Result<Self, MemoryNativeBirthError> {
        use MemoryNativeBirthError as E;
        let mut staged = self.clone();
        staged.world_revision = change.world_revision;
        staged.next_id = i32::try_from(change.next_id).map_err(|_| E::AllocationMismatch)?;
        staged
            .accounts
            .get_mut(&caller)
            .ok_or(E::UnknownAccount)?
            .roster_revision = change.roster_revision;
        if staged.roles.insert(change.id, role).is_some() {
            return Err(E::AllocationMismatch);
        }
        Ok(staged)
    }
}

struct BirthStateTransition {
    id: CharacterId,
    world_revision: u64,
    next_id: u32,
    roster_revision: u64,
}

enum RealmMode {
    Ascii(RealmState<NativeCommittedRoleRecord>),
    Pinned {
        profile: VerifiedNativeNameProfile,
        state: RealmState<NativePinnedCommittedRoleRecord>,
    },
}

impl RealmMode {
    fn ascii(&self) -> Result<&RealmState<NativeCommittedRoleRecord>, MemoryNativeBirthError> {
        match self {
            Self::Ascii(state) => Ok(state),
            Self::Pinned { .. } => Err(MemoryNativeBirthError::WrongNameMode),
        }
    }

    fn ascii_mut(
        &mut self,
    ) -> Result<&mut RealmState<NativeCommittedRoleRecord>, MemoryNativeBirthError> {
        match self {
            Self::Ascii(state) => Ok(state),
            Self::Pinned { .. } => Err(MemoryNativeBirthError::WrongNameMode),
        }
    }
}

/// One Memory-only synthetic realm authority, one lock and one explicitly selected name mode.
/// There is no mode transition, generic role replacement or process-wide realm registry.
pub struct MemoryNativeBirthRepository {
    realm: RwLock<RealmMode>,
    pending_entry_leases: std::sync::Mutex<pinned::PendingEntryRegistry>,
}
impl MemoryNativeBirthRepository {
    pub fn new_synthetic(genesis: SyntheticBirthRealm) -> Result<Self, MemoryNativeBirthError> {
        let state = RealmState::<NativeCommittedRoleRecord>::genesis(genesis)?;
        state.view()?;
        Ok(Self {
            realm: RwLock::new(RealmMode::Ascii(state)),
            pending_entry_leases: Default::default(),
        })
    }

    /// caller is a trusted synthetic account identity, not authenticated here.
    pub fn observe_account(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
    ) -> Result<NativeBirthAccountObservation, MemoryNativeBirthError> {
        self.realm
            .read()
            .map_err(|_| MemoryNativeBirthError::Unavailable)?
            .ascii()?
            .observe(realm, caller)
    }

    pub fn plan_birth(
        &self,
        caller: AccountId,
        request: &NativeRosterRequest,
        trusted_utc_seconds: i64,
    ) -> Result<NativeBirthCandidate, MemoryNativeBirthError> {
        let current = self
            .realm
            .read()
            .map_err(|_| MemoryNativeBirthError::Unavailable)?;
        let current = current.ascii()?;
        plan_native_birth_candidate(&current.view()?, caller, request, trusted_utc_seconds)
            .map_err(MemoryNativeBirthError::Candidate)
    }

    /// Revalidate current full realm, candidate and previously observed Cera
    /// under the same writer lock. Build the complete replacement state before
    /// one publication. A missing wallet is not zero and creation never changes
    /// balance or wallet revision.
    pub fn commit_birth(
        &self,
        caller: AccountId,
        candidate: &NativeBirthCandidate,
        expected_wallet: Option<NativeCeraObservation>,
    ) -> Result<NativeBirthReceipt, MemoryNativeBirthError> {
        use MemoryNativeBirthError as E;
        let mut guard = self.realm.write().map_err(|_| E::Unavailable)?;
        let current = guard.ascii_mut()?;
        let request = candidate.request();
        candidate
            .revalidate(&current.view()?, caller, request)
            .map_err(E::Candidate)?;
        let observation = current.observe(request.realm, caller)?;
        let wallet = observation.wallet.ok_or(E::UnknownWallet)?;
        if expected_wallet != Some(wallet) {
            return Err(E::WalletMismatch);
        }
        let allocation = candidate.allocation();
        let identity = allocation.member();
        // Exact checked proposal; the allocator already rejects overflow and
        // exhaustion. Existing IDs and positions are never overwritten.
        if current.roles.contains_key(&identity.id) {
            return Err(E::AllocationMismatch);
        }
        let live_starter = NativeStarterMoveState::from_birth(
            StarterMoveScope {
                owner: caller,
                character: identity.id,
                revision: 0,
            },
            candidate.profile(),
            candidate.items(),
        )
        .map_err(|_| E::AllocationMismatch)?;
        let role = NativeCommittedRoleRecord {
            identity: identity.clone(),
            revision: 0,
            birth_profile: candidate.profile().clone(),
            items: candidate.items().clone(),
            live_starter,
            live_progression: candidate.profile().progression(),
            live_gold: u32::try_from(candidate.profile().gold())
                .map_err(|_| E::AllocationMismatch)?,
            fixed_gold_receipts: BTreeSet::new(),
            live_skill179: None,
            native_quests: NativeLiveQuestLedger::fresh(),
            tutorial_finished: false,
        };
        let staged = current.stage_birth(
            caller,
            BirthStateTransition {
                id: identity.id,
                world_revision: allocation.proposed_world_revision(),
                next_id: allocation.proposed_next_id(),
                roster_revision: allocation.proposed_account_revision(),
            },
            role.clone(),
        )?;
        let account = staged.observe(request.realm, caller)?;
        if account.roster() != allocation.ordered_account_roster()
            || account.roster().get(usize::from(allocation.roster_index())) != Some(identity)
            || account.wallet() != Some(wallet)
        {
            return Err(E::AllocationMismatch);
        }
        let receipt = NativeBirthReceipt {
            role,
            account,
            roster_index: allocation.roster_index(),
            next_id: allocation.proposed_next_id(),
        };
        *current = staged;
        Ok(receipt)
    }

    pub fn load_role(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<NativeCommittedRoleRecord, MemoryNativeBirthError> {
        use MemoryNativeBirthError as E;
        let guard = self.realm.read().map_err(|_| E::Unavailable)?;
        let current = guard.ascii()?;
        current.account(realm, caller)?;
        current
            .roles
            .get(&id)
            .filter(|role| role.identity.owner == caller)
            .cloned()
            .ok_or(E::RoleNotFound)
    }
}
