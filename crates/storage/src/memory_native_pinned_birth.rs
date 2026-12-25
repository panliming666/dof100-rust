//! Fixed-profile mode of the same Memory native birth repository. No second store or lock.
use super::{
    BirthStateTransition, MemoryNativeBirthError as E, MemoryNativeBirthRepository,
    NativeCeraObservation, NativeLiveQuestLedger, RealmMode, RealmState, SyntheticBirthRealm,
};
use crate::native_live_roster::{NativeLiveRosterRow, NativeLiveRosterSnapshot};
use dof100_domain::native_birth_item_ledger::BirthEquipmentPosition;
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, NativeRosterAccount,
    native_birth_item_ledger::NativeBirthItemLedger,
    native_encoded_name::{NativeEncodedNameError, VerifiedNativeNameProfile},
    native_fresh_role::NativeFreshRoleProfile,
    native_initial_career::InitialSkill,
    native_level_progression::OriginalLevelXp,
    native_pinned_birth_candidate::{
        NativePinnedBirthCandidate, plan_native_pinned_birth_candidate,
    },
    native_pinned_roster::{
        NativePinnedRosterCompleteness, NativePinnedRosterMember, NativePinnedRosterObservation,
        NativePinnedRosterRequest, NativePinnedRosterView,
    },
    native_shared_materials::{
        SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow, SharedMaterialScope,
    },
    native_skill179::NativeSkill179State,
    native_starter_move::{NativeStarterMoveState, StarterMoveScope},
};
use std::{collections::BTreeMap, sync::RwLock};

#[path = "memory_native_pinned_shared_document.rs"]
mod shared_document;
pub(super) use shared_document::MemorySharedDocumentState;
pub use shared_document::{
    MemoryNativeSharedDocumentError, NativePinnedMemorySharedDocumentObservation,
};

#[path = "memory_native_pinned_selection.rs"]
mod selection;
pub(super) use selection::PendingEntryRegistry;
pub use selection::{
    MemoryNativePendingEntryError, MemoryNativeSelectionError,
    NativePinnedMemoryPendingEntryConnection, NativePinnedMemoryPendingEntryReservation,
    NativePinnedMemorySelectionAdmission, NativePinnedMemorySelectionList,
};

#[path = "memory_native_pinned_fresh_deletion.rs"]
mod fresh_deletion;
pub use fresh_deletion::{
    MemoryPinnedFreshDeletionReceipt, NativePinnedFreshDeletionSelection,
    PinnedFreshRoleDeletionRequest,
};

#[path = "memory_native_pinned_starter_move.rs"]
mod starter_move;
pub use starter_move::{MemoryPinnedStarterMoveReceipt, NativePinnedMemoryStarterSelection};

#[path = "memory_native_pinned_tutorial.rs"]
mod tutorial;
pub use tutorial::{
    MemoryPinnedSkill179Receipt, MemoryPinnedTutorialLevelReceipt, MemoryPinnedTutorialReceipt,
    MemoryPinnedTutorialStart, NativePinnedMemorySkill179Selection,
    NativePinnedMemoryTutorialSession, SyntheticPinnedPostTutorialTownObservation,
};

/// Observed pinned-mode wallet identity/value/version. Cannot be constructed from an ASCII receipt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativePinnedCeraObservation {
    profile: VerifiedNativeNameProfile,
    wallet: NativeCeraObservation,
}
impl NativePinnedCeraObservation {
    pub fn profile(self) -> VerifiedNativeNameProfile {
        self.profile
    }
    pub fn realm(self) -> NativeRealmKey {
        self.wallet.realm()
    }
    pub fn owner(self) -> AccountId {
        self.wallet.owner()
    }
    pub fn amount(self) -> i32 {
        self.wallet.amount()
    }
    pub fn revision(self) -> u64 {
        self.wallet.revision()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePinnedBirthAccountObservation {
    realm: NativeRealmKey,
    profile: VerifiedNativeNameProfile,
    owner: AccountId,
    world_revision: u64,
    roster_revision: u64,
    wallet: Option<NativePinnedCeraObservation>,
    roster: Vec<NativePinnedRosterMember>,
}
impl NativePinnedBirthAccountObservation {
    pub fn realm(&self) -> NativeRealmKey {
        self.realm
    }
    pub fn profile(&self) -> VerifiedNativeNameProfile {
        self.profile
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
    pub fn wallet(&self) -> Option<NativePinnedCeraObservation> {
        self.wallet
    }
    pub fn roster(&self) -> &[NativePinnedRosterMember] {
        &self.roster
    }
}

/// Published only by the pinned realm transaction; no conversion to ASCII/NRB1.
/// No persisted Cera mirror, and no mutation method for the initial live ledgers yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePinnedCommittedRoleRecord {
    identity: NativePinnedRosterMember,
    revision: u64,
    birth_profile: NativeFreshRoleProfile,
    items: NativeBirthItemLedger,
    live_starter: NativeStarterMoveState,
    live_progression: OriginalLevelXp,
    // None is exactly the immutable initial Lv1 profile; Some is the sole live complete Lv2 ledger.
    live_skill179: Option<NativeSkill179State>,
    native_quests: NativeLiveQuestLedger,
    tutorial_finished: bool,
}
impl NativePinnedCommittedRoleRecord {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        &self.identity
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn birth_profile(&self) -> &NativeFreshRoleProfile {
        &self.birth_profile
    }
    pub fn items(&self) -> &NativeBirthItemLedger {
        &self.items
    }
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        &self.live_starter
    }
    /// Actual live progression, separate from immutable level-one birth history.
    pub fn live_progression(&self) -> OriginalLevelXp {
        self.live_progression
    }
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
    pub fn native_quests(&self) -> &NativeLiveQuestLedger {
        &self.native_quests
    }
    pub fn tutorial_finished(&self) -> bool {
        self.tutorial_finished
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePinnedBirthReceipt {
    role: NativePinnedCommittedRoleRecord,
    account: NativePinnedBirthAccountObservation,
    roster_index: u16,
    next_id: u32,
    live_roster: NativeLiveRosterSnapshot,
}
impl NativePinnedBirthReceipt {
    pub fn role(&self) -> &NativePinnedCommittedRoleRecord {
        &self.role
    }
    pub fn account(&self) -> &NativePinnedBirthAccountObservation {
        &self.account
    }
    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }
    pub fn next_id(&self) -> u32 {
        self.next_id
    }
    /// Complete actual current role roster from the same locked staged publication.
    pub fn live_roster(&self) -> &NativeLiveRosterSnapshot {
        &self.live_roster
    }
}

impl RealmMode {
    fn pinned(
        &self,
    ) -> Result<
        (
            VerifiedNativeNameProfile,
            &RealmState<NativePinnedCommittedRoleRecord>,
        ),
        E,
    > {
        match self {
            Self::Ascii(_) => Err(E::WrongNameMode),
            Self::Pinned { profile, state } => Ok((*profile, state)),
        }
    }
    fn pinned_mut(
        &mut self,
    ) -> Result<
        (
            VerifiedNativeNameProfile,
            &mut RealmState<NativePinnedCommittedRoleRecord>,
        ),
        E,
    > {
        match self {
            Self::Ascii(_) => Err(E::WrongNameMode),
            Self::Pinned { profile, state } => Ok((*profile, state)),
        }
    }
}

fn check_profile(profile: VerifiedNativeNameProfile, profile_id: &str) -> Result<(), E> {
    if profile.id() != profile_id {
        return Err(E::PinnedProfile(NativeEncodedNameError::UnsupportedProfile));
    }
    Ok(())
}

impl RealmState<NativePinnedCommittedRoleRecord> {
    fn pinned_view(&self, profile: VerifiedNativeNameProfile) -> Result<NativePinnedRosterView, E> {
        NativePinnedRosterView::new_trusted(NativePinnedRosterObservation {
            completeness: NativePinnedRosterCompleteness::CompleteClosedPinnedSyntheticRealm,
            realm: self.realm,
            profile_id: profile.id().to_owned(),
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
        .map_err(E::PinnedRoster)
    }

    /// Project every actual current role in the account's ordered roster from this very state.
    /// A prepublication failure aborts the transaction; no postcommit re-read race.
    fn project_live_roster(
        &self,
        account: &NativePinnedBirthAccountObservation,
    ) -> Result<NativeLiveRosterSnapshot, E> {
        let mut rows = Vec::with_capacity(account.roster().len());
        for member in account.roster() {
            let role = self.roles.get(&member.id).ok_or(E::AllocationMismatch)?;
            let scope = role.live_starter().scope();
            let live = role.live_progression();
            if role.identity() != member
                || scope.character != member.id
                || scope.owner != member.owner
                || !matches!((live.level(), live.total_exp()), (1, 0) | (2, 1000))
                || role.birth_profile().career().branch() != member.birth_career.branch()
                || role.birth_profile().career().job() != member.birth_career.job()
            {
                return Err(E::AllocationMismatch);
            }
            let mut worn = Vec::new();
            for item in role.live_starter().instances() {
                match item.position {
                    BirthEquipmentPosition::Worn(slot) => {
                        if item.quantity != 1 {
                            return Err(E::AllocationMismatch);
                        }
                        worn.push((
                            slot.actor_slot(),
                            u32::try_from(item.item.get()).map_err(|_| E::AllocationMismatch)?,
                        ));
                    }
                    BirthEquipmentPosition::Bag(_) => {}
                    BirthEquipmentPosition::WornTitle => return Err(E::AllocationMismatch),
                }
            }
            worn.sort_unstable_by_key(|row| row.0);
            rows.push(NativeLiveRosterRow {
                identity: member.clone(),
                role_revision: role.revision(),
                level: live.level(),
                grow: member.birth_career.branch(),
                worn,
            });
        }
        let snapshot = NativeLiveRosterSnapshot {
            realm: account.realm(),
            owner: account.owner(),
            profile: account.profile(),
            world_revision: account.world_revision(),
            roster_revision: account.roster_revision(),
            configured_slots: self.pinned_view(account.profile())?.limit(),
            rows,
        };
        snapshot.validate().map_err(E::Roster)?;
        Ok(snapshot)
    }

    fn observe_pinned(
        &self,
        realm: NativeRealmKey,
        profile: VerifiedNativeNameProfile,
        caller: AccountId,
    ) -> Result<NativePinnedBirthAccountObservation, E> {
        let account = self.account(realm, caller)?;
        let roster = self
            .pinned_view(profile)?
            .observe_account_roster(realm, profile.id(), caller)
            .map_err(E::PinnedRoster)?;
        Ok(NativePinnedBirthAccountObservation {
            realm,
            profile,
            owner: caller,
            world_revision: self.world_revision,
            roster_revision: account.roster_revision,
            wallet: account.wallet.map(|wallet| NativePinnedCeraObservation {
                profile,
                wallet: NativeCeraObservation {
                    realm,
                    owner: caller,
                    amount: wallet.amount,
                    revision: wallet.revision,
                },
            }),
            roster,
        })
    }
}

/// Owned role/account snapshot obtained under the original realm read lock.
/// This is not proof of a selected client session or permission to spend.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativePinnedMaterialObservation {
    role: CharacterId,
    role_revision: u64,
    balances: SharedMaterialBalances,
}

impl NativePinnedMaterialObservation {
    pub fn role(&self) -> CharacterId {
        self.role
    }

    pub fn role_revision(&self) -> u64 {
        self.role_revision
    }

    pub fn balances(&self) -> &SharedMaterialBalances {
        &self.balances
    }
}

impl RealmState<NativePinnedCommittedRoleRecord> {
    fn material_account(
        &self,
        realm: NativeRealmKey,
        caller: AccountId,
    ) -> Result<&SharedMaterialBalances, E> {
        self.account(realm, caller)?;
        let balances = self
            .account_materials
            .as_ref()
            .and_then(|accounts| accounts.get(&caller))
            .ok_or(E::Unavailable)?;
        if balances.scope().realm != realm || balances.scope().owner != caller {
            return Err(E::Unavailable);
        }
        Ok(balances)
    }
}

impl MemoryNativeBirthRepository {
    /// Fresh empty synthetic realm in the approved profile only; no import, mode change or real login.
    pub fn new_pinned_synthetic(genesis: SyntheticBirthRealm, profile_id: &str) -> Result<Self, E> {
        let profile = VerifiedNativeNameProfile::require(profile_id).map_err(E::PinnedProfile)?;
        let mut state = RealmState::<NativePinnedCommittedRoleRecord>::genesis(genesis)?;
        // This constructor is a genuine new empty closed realm; no legacy/import path exists.
        state.shared_document = Some(MemorySharedDocumentState::FreshAbsent);
        // Genuine new account provisioning: twelve explicit zero rows, never
        // infer zero from absent persisted data or import role mirrors.
        let mut materials = BTreeMap::new();
        for &owner in state.accounts.keys() {
            let balances = SharedMaterialBalances::restore_complete(
                SharedMaterialScope {
                    realm: state.realm,
                    owner,
                    revision: 0,
                },
                &SharedMaterialKind::ALL.map(|kind| SharedMaterialRow {
                    item: kind.item(),
                    quantity: 0,
                }),
            )
            .map_err(|_| E::InvalidGenesis)?;
            materials.insert(owner, balances);
        }
        state.account_materials = Some(materials);
        state.pinned_view(profile)?;
        Ok(Self {
            realm: RwLock::new(RealmMode::Pinned { profile, state }),
            pending_entry_leases: Default::default(),
        })
    }

    pub fn observe_pinned_account(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
    ) -> Result<NativePinnedBirthAccountObservation, E> {
        let current = self.realm.read().map_err(|_| E::Unavailable)?;
        let (profile, state) = current.pinned()?;
        check_profile(profile, profile_id)?;
        state.observe_pinned(realm, profile, caller)
    }

    /// Trusted internal account identity, same original native realm authority.
    /// No selection or client authentication is performed here.
    pub fn observe_pinned_account_materials(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
    ) -> Result<SharedMaterialBalances, E> {
        let guard = self.realm.read().map_err(|_| E::Unavailable)?;
        let (profile, current) = guard.pinned()?;
        check_profile(profile, profile_id)?;
        Ok(current.material_account(realm, caller)?.clone())
    }

    /// Role-scoped read of the very same account value, not a role balance.
    pub fn observe_pinned_role_materials(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<NativePinnedMaterialObservation, E> {
        let guard = self.realm.read().map_err(|_| E::Unavailable)?;
        let (profile, current) = guard.pinned()?;
        check_profile(profile, profile_id)?;
        let balances = current.material_account(realm, caller)?;
        let role = current
            .roles
            .get(&id)
            .filter(|role| role.identity.owner == caller)
            .ok_or(E::RoleNotFound)?;
        Ok(NativePinnedMaterialObservation {
            role: id,
            role_revision: role.revision(),
            balances: balances.clone(),
        })
    }

    pub fn plan_pinned_birth(
        &self,
        caller: AccountId,
        request: &NativePinnedRosterRequest,
        trusted_utc_seconds: i64,
    ) -> Result<NativePinnedBirthCandidate, E> {
        let current = self.realm.read().map_err(|_| E::Unavailable)?;
        let (profile, state) = current.pinned()?;
        check_profile(profile, &request.profile_id)?;
        plan_native_pinned_birth_candidate(
            &state.pinned_view(profile)?,
            caller,
            request,
            trusted_utc_seconds,
        )
        .map_err(E::PinnedCandidate)
    }

    /// One writer lock, one mode, one checked state publication, no account Cera delta.
    pub fn commit_pinned_birth(
        &self,
        caller: AccountId,
        candidate: &NativePinnedBirthCandidate,
        expected_wallet: Option<NativePinnedCeraObservation>,
    ) -> Result<NativePinnedBirthReceipt, E> {
        let mut guard = self.realm.write().map_err(|_| E::Unavailable)?;
        let (profile, current) = guard.pinned_mut()?;
        let request = candidate.request();
        check_profile(profile, &request.profile_id)?;
        candidate
            .revalidate(&current.pinned_view(profile)?, caller, request)
            .map_err(E::PinnedCandidate)?;
        let observation = current.observe_pinned(request.realm, profile, caller)?;
        let wallet = observation.wallet.ok_or(E::UnknownWallet)?;
        if expected_wallet != Some(wallet) {
            return Err(E::WalletMismatch);
        }
        let allocation = candidate.allocation();
        let identity = allocation.member();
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
        let role = NativePinnedCommittedRoleRecord {
            identity: identity.clone(),
            revision: 0,
            birth_profile: candidate.profile().clone(),
            items: candidate.items().clone(),
            live_starter,
            live_progression: candidate.profile().progression(),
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
        let account = staged.observe_pinned(request.realm, profile, caller)?;
        if account.roster() != allocation.ordered_account_roster()
            || account.roster().get(usize::from(allocation.roster_index())) != Some(identity)
            || account.wallet() != Some(wallet)
        {
            return Err(E::AllocationMismatch);
        }
        let live_roster = staged.project_live_roster(&account)?;
        let receipt = NativePinnedBirthReceipt {
            role,
            account,
            roster_index: allocation.roster_index(),
            next_id: allocation.proposed_next_id(),
            live_roster,
        };
        *current = staged;
        Ok(receipt)
    }

    pub fn load_pinned_role(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<NativePinnedCommittedRoleRecord, E> {
        let guard = self.realm.read().map_err(|_| E::Unavailable)?;
        let (profile, current) = guard.pinned()?;
        check_profile(profile, profile_id)?;
        current.account(realm, caller)?;
        current
            .roles
            .get(&id)
            .filter(|role| role.identity.owner == caller)
            .cloned()
            .ok_or(E::RoleNotFound)
    }
}
