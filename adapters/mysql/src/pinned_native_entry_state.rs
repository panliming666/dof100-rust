//! Closed schema11 entry data, disjoint from NPL3 but in the SAME actual
//! role/account rows. No legacy import, arbitrary flags, or entry-state writer.
use super::{
    MysqlPinnedSkillError as E, MysqlPinnedSkillRepository, MysqlPinnedSkillSelectionAdmission,
    MysqlPinnedSkillSelectionError as S4, MysqlPinnedSkillSelectionList,
};
use dof100_domain::{
    AccountId, CharacterId, FatigueDay, NativeRealmKey,
    native_entry_state::{
        NativeEntryAccountState, NativeEntryPhasePlan, NativeEntryRoleState, NativeLegacyEntryPerks,
    },
    native_fresh_role::NativeFreshRoleProfile,
    native_pinned_roster::NativePinnedRosterMember,
};
use mysql::{Transaction, prelude::Queryable};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU64,
};

const ROLE_MAGIC: &[u8; 4] = b"NER1";
const ACCOUNT_MAGIC: &[u8; 4] = b"NEA1";
const ROLE_LEN: usize = 61;
const PAID_ROLE_MAGIC: &[u8; 4] = b"NER2";
const PAID_ROLE_LEN: usize = 69;
const ACCOUNT_LEN: usize = 36;
const MAX_CREATION_UTC_SECONDS: i64 = 253402271999;

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((0u32.wrapping_sub(crc & 1)) & 0xedb88320);
        }
    }
    !crc
}
fn checked_crc(bytes: &[u8], len: usize, magic: &[u8; 4]) -> Result<(), E> {
    if bytes.len() != len || &bytes[..4] != magic {
        return Err(E::EntryStateInvalid);
    }
    let end = bytes.len() - 4;
    let actual = u32::from_le_bytes(bytes[end..].try_into().map_err(|_| E::EntryStateInvalid)?);
    if crc32(&bytes[..end]) != actual {
        return Err(E::EntryStateInvalid);
    }
    Ok(())
}
fn u64_at(bytes: &[u8], at: usize) -> Result<u64, E> {
    Ok(u64::from_le_bytes(
        bytes
            .get(at..at + 8)
            .ok_or(E::EntryStateInvalid)?
            .try_into()
            .map_err(|_| E::EntryStateInvalid)?,
    ))
}
fn i64_at(bytes: &[u8], at: usize) -> Result<i64, E> {
    Ok(i64::from_le_bytes(
        bytes
            .get(at..at + 8)
            .ok_or(E::EntryStateInvalid)?
            .try_into()
            .map_err(|_| E::EntryStateInvalid)?,
    ))
}
fn u16_at(bytes: &[u8], at: usize) -> Result<u16, E> {
    Ok(u16::from_le_bytes(
        bytes
            .get(at..at + 2)
            .ok_or(E::EntryStateInvalid)?
            .try_into()
            .map_err(|_| E::EntryStateInvalid)?,
    ))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct RoleEntryRecord {
    revision: u64,
    state: NativeEntryRoleState,
    bytes: Vec<u8>,
}
impl RoleEntryRecord {
    fn canonical(
        identity: &NativePinnedRosterMember,
        birth: &NativeFreshRoleProfile,
        state: &NativeEntryRoleState,
        revision: u64,
    ) -> Result<Vec<u8>, E> {
        // This schema has no authorized actual entry-state mutation. The
        // exact current closed state must be revision0, not a plausible
        // invented future refresh imported without commit proof.
        if revision != 0 || state.refresh_count() != 0 || !state.second_notices().is_empty() {
            return Err(E::EntryStateUnsupported);
        }
        let fatigue = state.fatigue();
        let day = fatigue.day().ok_or(E::EntryStateInvalid)?;
        NativeEntryRoleState::validate_closed(
            birth,
            day,
            fatigue.limit(),
            fatigue.remaining(),
            0,
            &[],
        )
        .map_err(|_| E::EntryStateInvalid)?;
        let mut b = Vec::with_capacity(ROLE_LEN);
        b.extend(ROLE_MAGIC);
        b.extend(identity.realm.get().to_le_bytes());
        b.extend(identity.owner.get().to_le_bytes());
        b.extend(identity.id.get().to_le_bytes());
        b.extend(birth.created_utc_seconds().to_le_bytes());
        b.extend(revision.to_le_bytes());
        b.extend(day.ordinal().to_le_bytes());
        b.extend(fatigue.limit().to_le_bytes());
        b.extend(fatigue.remaining().to_le_bytes());
        b.push(0); // explicit current empty role notice set, no missing fallback.
        b.extend(crc32(&b).to_le_bytes());
        Ok(b)
    }
    pub(super) fn fresh(
        identity: &NativePinnedRosterMember,
        birth: &NativeFreshRoleProfile,
    ) -> Result<Self, E> {
        let state = NativeEntryRoleState::from_birth(birth);
        let bytes = Self::canonical(identity, birth, &state, 0)?;
        Ok(Self {
            revision: 0,
            state,
            bytes,
        })
    }
    fn decode(
        identity: &NativePinnedRosterMember,
        birth: &NativeFreshRoleProfile,
        revision: u64,
        bytes: Vec<u8>,
    ) -> Result<Self, E> {
        checked_crc(&bytes, ROLE_LEN, ROLE_MAGIC)?;
        if (
            u64_at(&bytes, 4)?,
            u64_at(&bytes, 12)?,
            u64_at(&bytes, 20)?,
            i64_at(&bytes, 28)?,
            u64_at(&bytes, 36)?,
        ) != (
            identity.realm.get(),
            identity.owner.get(),
            identity.id.get(),
            birth.created_utc_seconds(),
            revision,
        ) || bytes[56] != 0
        {
            return Err(E::EntryStateInvalid);
        }
        if revision != 0 {
            return Err(E::EntryStateUnsupported);
        }
        let state = NativeEntryRoleState::validate_closed(
            birth,
            FatigueDay::from_ordinal(i64_at(&bytes, 44)?),
            u16_at(&bytes, 52)?,
            u16_at(&bytes, 54)?,
            revision,
            &[],
        )
        .map_err(|_| E::EntryStateInvalid)?;
        if Self::canonical(identity, birth, &state, revision)? != bytes {
            return Err(E::EntryStateInvalid);
        }
        Ok(Self {
            revision,
            state,
            bytes,
        })
    }
    fn paid_canonical(
        identity: &NativePinnedRosterMember,
        birth: &NativeFreshRoleProfile,
        state: &NativeEntryRoleState,
        day: FatigueDay,
        run: NonZeroU64,
    ) -> Result<Vec<u8>, E> {
        let expected = NativeEntryRoleState::validate_first_story_entry(birth, day, 156, 155, run)
            .map_err(|_| E::EntryStateInvalid)?;
        if *state != expected {
            return Err(E::EntryStateInvalid);
        }
        let mut b = Vec::with_capacity(PAID_ROLE_LEN);
        b.extend(PAID_ROLE_MAGIC);
        b.extend(identity.realm.get().to_le_bytes());
        b.extend(identity.owner.get().to_le_bytes());
        b.extend(identity.id.get().to_le_bytes());
        b.extend(birth.created_utc_seconds().to_le_bytes());
        b.extend(1u64.to_le_bytes());
        b.extend(day.ordinal().to_le_bytes());
        b.extend(156u16.to_le_bytes());
        b.extend(155u16.to_le_bytes());
        b.push(0);
        b.extend(run.get().to_le_bytes());
        b.extend(crc32(&b).to_le_bytes());
        Ok(b)
    }
    pub(super) fn plan_paid(
        &self,
        identity: &NativePinnedRosterMember,
        birth: &NativeFreshRoleProfile,
        day: FatigueDay,
        run: NonZeroU64,
    ) -> Result<Self, E> {
        if self.revision != 0 || self.bytes != Self::canonical(identity, birth, &self.state, 0)? {
            return Err(E::EntryStateInvalid);
        }
        let state = self
            .state
            .plan_first_story_entry(day, run)
            .map_err(|_| E::EntryStateUnsupported)?;
        let bytes = Self::paid_canonical(identity, birth, &state, day, run)?;
        Ok(Self {
            revision: 1,
            state,
            bytes,
        })
    }
    fn decode_paid(
        identity: &NativePinnedRosterMember,
        birth: &NativeFreshRoleProfile,
        revision: u64,
        bytes: Vec<u8>,
        day: FatigueDay,
        run: NonZeroU64,
    ) -> Result<Self, E> {
        checked_crc(&bytes, PAID_ROLE_LEN, PAID_ROLE_MAGIC)?;
        if revision != 1 {
            return Err(E::EntryStateInvalid);
        }
        let state = NativeEntryRoleState::validate_first_story_entry(birth, day, 156, 155, run)
            .map_err(|_| E::EntryStateInvalid)?;
        if Self::paid_canonical(identity, birth, &state, day, run)? != bytes {
            return Err(E::EntryStateInvalid);
        }
        Ok(Self {
            revision,
            state,
            bytes,
        })
    }
    pub(super) fn state(&self) -> &NativeEntryRoleState {
        &self.state
    }
    pub(super) fn revision(&self) -> u64 {
        self.revision
    }
    pub(super) fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct AccountEntryRecord {
    revision: u64,
    state: NativeEntryAccountState,
    perks: NativeLegacyEntryPerks,
    bytes: Vec<u8>,
}
impl AccountEntryRecord {
    fn decode(
        realm: NativeRealmKey,
        owner: AccountId,
        revision: u64,
        bytes: Vec<u8>,
    ) -> Result<Self, E> {
        checked_crc(&bytes, ACCOUNT_LEN, ACCOUNT_MAGIC)?;
        if (u64_at(&bytes, 4)?, u64_at(&bytes, 12)?, u64_at(&bytes, 20)?)
            != (realm.get(), owner.get(), revision)
            || bytes[28] != 0
            || bytes[29] != 1
            || u16_at(&bytes, 30)? != 0
        {
            return Err(E::EntryStateInvalid);
        }
        // Only explicitly provisioned pristine account flags and known absent
        // room control are modeled; never treat unknown old data as empty.
        let state = NativeEntryAccountState::validate_closed(&[], revision)
            .map_err(|_| E::EntryStateUnsupported)?;
        let perks = NativeLegacyEntryPerks::closed_absent_launcher();
        let mut canonical = Vec::with_capacity(ACCOUNT_LEN);
        canonical.extend(ACCOUNT_MAGIC);
        canonical.extend(realm.get().to_le_bytes());
        canonical.extend(owner.get().to_le_bytes());
        canonical.extend(revision.to_le_bytes());
        canonical.extend([0, 1]); // flags count0; explicit known absent RoomControl.
        canonical.extend(0u16.to_le_bytes());
        canonical.extend(crc32(&canonical).to_le_bytes());
        if canonical != bytes {
            return Err(E::EntryStateInvalid);
        }
        Ok(Self {
            revision,
            state,
            perks,
            bytes,
        })
    }
}
/// Actual selected role/account entry state from the same database read.
/// Public getters are descriptive, not a game entry or publication receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedCurrentEntryState {
    role: RoleEntryRecord,
    account: AccountEntryRecord,
}
impl MysqlPinnedCurrentEntryState {
    pub fn role_revision(&self) -> u64 {
        self.role.revision
    }
    pub fn role(&self) -> &NativeEntryRoleState {
        &self.role.state
    }
    pub fn account_revision(&self) -> u64 {
        self.account.revision
    }
    pub fn account(&self) -> &NativeEntryAccountState {
        &self.account.state
    }
    pub fn perks(&self) -> &NativeLegacyEntryPerks {
        &self.account.perks
    }
    pub(super) fn role_record(&self) -> &RoleEntryRecord {
        &self.role
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct LockedEntryState {
    account: AccountEntryRecord,
    roles: BTreeMap<CharacterId, RoleEntryRecord>,
}
impl LockedEntryState {
    pub(super) fn current(&self, id: CharacterId) -> Result<MysqlPinnedCurrentEntryState, E> {
        Ok(MysqlPinnedCurrentEntryState {
            role: self.roles.get(&id).ok_or(E::EntryStateInvalid)?.clone(),
            account: self.account.clone(),
        })
    }
    pub(super) fn same_account(&self, other: &Self) -> bool {
        self.account == other.account
    }
    pub(super) fn same_except_paid_role(
        &self,
        other: &Self,
        id: CharacterId,
        paid: &RoleEntryRecord,
    ) -> bool {
        self.account == other.account
            && self.roles.len() == other.roles.len()
            && other.roles.get(&id) == Some(paid)
            && self
                .roles
                .iter()
                .all(|(key, row)| *key == id || other.roles.get(key) == Some(row))
    }
    pub(super) fn roles_preserved_in(&self, other: &Self) -> bool {
        self.roles
            .iter()
            .all(|(id, row)| other.roles.get(id) == Some(row))
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct AdminEntryState {
    accounts: BTreeMap<AccountId, AccountEntryRecord>,
    roles: BTreeMap<CharacterId, RoleEntryRecord>,
}
type RawRoleRow = (AccountId, u64, Vec<u8>);
pub(super) struct EntryRows {
    accounts: BTreeMap<AccountId, AccountEntryRecord>,
    unvalidated: BTreeMap<CharacterId, RawRoleRow>,
    caller_validated: BTreeMap<CharacterId, RoleEntryRecord>,
}
impl EntryRows {
    /// The caller already holds the actual realm + owner row locks.
    /// All entry data comes from the SAME physical role/account tables.
    /// Two set reads, no per-role query sequence or second role repository.
    pub(super) fn read_locked(
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        known_accounts: impl Iterator<Item = AccountId>,
    ) -> Result<Self, E> {
        let policy: u8 = tx
            .exec_first_opt(
                "SELECT entry_legacy_policy FROM pinned_skill_realms WHERE realm_id=? FOR UPDATE",
                (realm.get(),),
            )
            .map_err(|_| E::Unavailable)?
            .ok_or(E::EntryStateInvalid)?
            .map_err(|_| E::EntryStateInvalid)?;
        if policy != 1 {
            return Err(E::EntryStateUnsupported);
        } // explicit fresh absent-launcher Legacy mode
        let mut accounts = BTreeMap::new();
        for next in tx.exec_iter(
            "SELECT owner_id,entry_flags_revision,entry_account_payload FROM pinned_skill_accounts WHERE realm_id=? ORDER BY owner_id",(realm.get(),)
        ).map_err(|_|E::Unavailable)?{
            let (owner,revision,bytes):(u64,u64,Vec<u8>)=mysql::from_row_opt(next.map_err(|_|E::Unavailable)?)
                .map_err(|_|E::EntryStateInvalid)?;
            let owner=AccountId::new(owner).map_err(|_|E::EntryStateInvalid)?;
            let record=AccountEntryRecord::decode(realm,owner,revision,bytes)?;
            if accounts.insert(owner,record).is_some(){return Err(E::EntryStateInvalid);}
        }
        if accounts.keys().copied().collect::<BTreeSet<_>>()
            != known_accounts.collect::<BTreeSet<_>>()
        {
            return Err(E::EntryStateInvalid);
        }
        let mut unvalidated = BTreeMap::new();
        for next in tx.exec_iter(
            "SELECT role_id,owner_id,entry_revision,entry_payload FROM pinned_skill_roles WHERE realm_id=? ORDER BY role_id",(realm.get(),)
        ).map_err(|_|E::Unavailable)?{
            let (id,owner,revision,bytes):(u64,u64,u64,Vec<u8>)=mysql::from_row_opt(next.map_err(|_|E::Unavailable)?)
                .map_err(|_|E::EntryStateInvalid)?;
            let id=CharacterId::new(id).map_err(|_|E::EntryStateInvalid)?;
            let owner=AccountId::new(owner).map_err(|_|E::EntryStateInvalid)?;
            if !accounts.contains_key(&owner)||unvalidated.insert(id,(owner,revision,bytes)).is_some(){
                return Err(E::EntryStateInvalid);
            }
        }
        Ok(Self {
            accounts,
            unvalidated,
            caller_validated: BTreeMap::new(),
        })
    }
    pub(super) fn validate_role(
        &mut self,
        identity: &NativePinnedRosterMember,
        birth: &NativeFreshRoleProfile,
        caller: Option<AccountId>,
        paid: Option<(FatigueDay, NonZeroU64)>,
    ) -> Result<(), E> {
        let (owner, revision, bytes) = self
            .unvalidated
            .remove(&identity.id)
            .ok_or(E::EntryStateInvalid)?;
        if owner != identity.owner {
            return Err(E::EntryStateInvalid);
        }
        let state = match paid {
            Some((day, run)) => {
                RoleEntryRecord::decode_paid(identity, birth, revision, bytes, day, run)?
            }
            None => RoleEntryRecord::decode(identity, birth, revision, bytes)?,
        };
        if caller.is_none_or(|caller| owner == caller)
            && self.caller_validated.insert(identity.id, state).is_some()
        {
            return Err(E::EntryStateInvalid);
        }
        Ok(())
    }
    pub(super) fn finish(mut self, caller: AccountId) -> Result<LockedEntryState, E> {
        if !self.unvalidated.is_empty() {
            return Err(E::EntryStateInvalid);
        }
        Ok(LockedEntryState {
            account: self.accounts.remove(&caller).ok_or(E::EntryStateInvalid)?,
            roles: self.caller_validated,
        })
    }
    pub(super) fn finish_admin(self) -> Result<AdminEntryState, E> {
        if !self.unvalidated.is_empty() {
            return Err(E::EntryStateInvalid);
        }
        Ok(AdminEntryState {
            accounts: self.accounts,
            roles: self.caller_validated,
        })
    }
}

/// Read-only pre-ACK and hypothetical post-refresh facts. No actual ACK,
/// day-state commit, online registration or selected character is inferred.
pub struct MysqlPinnedEntryPhaseAdmission<'a> {
    pending: MysqlPinnedSkillSelectionAdmission<'a>,
    plan: NativeEntryPhasePlan,
}
impl MysqlPinnedEntryPhaseAdmission<'_> {
    pub fn pending(&self) -> &MysqlPinnedSkillSelectionAdmission<'_> {
        &self.pending
    }
    pub fn plan(&self) -> &NativeEntryPhasePlan {
        &self.plan
    }
}
impl MysqlPinnedSkillRepository {
    pub fn observe_selection_entry_phase<'a>(
        &'a self,
        caller: AccountId,
        issued: &MysqlPinnedSkillSelectionList<'a>,
        index: u16,
        trusted_utc_seconds: i64,
    ) -> Result<MysqlPinnedEntryPhaseAdmission<'a>, S4> {
        if !self.config.namespace.has_entry_state() {
            return Err(S4::Storage(E::EntryStateWrongNamespace));
        }
        if !(0..=MAX_CREATION_UTC_SECONDS).contains(&trusted_utc_seconds) {
            return Err(S4::Storage(E::EntryStateClock));
        }
        let pending = self.observe_selection_admission(caller, issued, index)?;
        let state = pending
            .entry_state()
            .ok_or(S4::Storage(E::EntryStateInvalid))?;
        let plan = NativeEntryPhasePlan::prepare(
            state.role(),
            *state.account(),
            *state.perks(),
            FatigueDay::from_unix_seconds(trusted_utc_seconds),
        )
        .map_err(|_| S4::Storage(E::EntryStateInvalid))?;
        Ok(MysqlPinnedEntryPhaseAdmission { pending, plan })
    }
}

/// A read-only actual schema11 admission and three authority-backed prepared
/// bodies from that exact snapshot. Not online, selected, a C4 reply or a
/// permission to publish any entry sequence.
pub struct MysqlPinnedPreparedEntrySubset<'a> {
    phase: MysqlPinnedEntryPhaseAdmission<'a>,
    parts: dof100_server::NativeSameDayEntryStateParts,
}
impl MysqlPinnedPreparedEntrySubset<'_> {
    pub fn phase(&self) -> &MysqlPinnedEntryPhaseAdmission<'_> {
        &self.phase
    }

    pub fn parts(&self) -> &dof100_server::NativeSameDayEntryStateParts {
        &self.parts
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MysqlPinnedPreparedEntrySubsetError {
    Selection(S4),
    WrongAuthority,
    Projection(dof100_server::NativeSameDayEntryPartsError),
}

impl MysqlPinnedSkillRepository {
    /// Revalidate the original issued complete list under the actual SQL
    /// realm/account lock, including NPL3 role/version, shared Present
    /// document, role/account entry records, and current wallet/scope.
    /// Prepare only those three actual entry facts if no day refresh is
    /// needed. This returns a snapshot, not a durable or online lease and
    /// cannot authorize a later send. There is no second authority/read.
    pub fn observe_prepared_entry_subset<'a>(
        &'a self,
        caller: AccountId,
        issued: &MysqlPinnedSkillSelectionList<'a>,
        index: u16,
        trusted_utc_seconds: i64,
    ) -> Result<MysqlPinnedPreparedEntrySubset<'a>, MysqlPinnedPreparedEntrySubsetError> {
        use MysqlPinnedPreparedEntrySubsetError as P;
        let phase = self
            .observe_selection_entry_phase(caller, issued, index, trusted_utc_seconds)
            .map_err(P::Selection)?;
        let pending = phase.pending();
        let observed = pending.entry_state().ok_or(P::WrongAuthority)?;
        let account = pending.account();
        let role = pending.role();
        if !pending.belongs_to(issued)
            || account.owner != caller
            || role.identity().owner != caller
            || role.identity().realm != account.realm
            || !matches!(
                pending.shared_document_revision(),
                Some(
                    dof100_storage::native_shared_document::NativeSharedDocumentRevision::Present(
                        _
                    )
                )
            )
            || pending.roster_index() != index
            || observed.role() != phase.plan().pre_ack()
            || *observed.account() != phase.plan().account()
            || *observed.perks() != phase.plan().perks()
        {
            return Err(P::WrongAuthority);
        }
        let parts = dof100_server::project_same_day_native_entry_state_parts(
            phase.plan(),
            FatigueDay::from_unix_seconds(trusted_utc_seconds),
        )
        .map_err(P::Projection)?;
        // Timed premium contracts, actual claim records and every other
        // required initializer are absent from this sealed schema11 scope.
        // Do not infer known-empty contracts or attach any more packets.
        Ok(MysqlPinnedPreparedEntrySubset { phase, parts })
    }
}
