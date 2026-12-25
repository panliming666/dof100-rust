//! Pure shared C5 request/response shapes. Public descriptions are not account authority,
//! a commit receipt, or authorization to issue a successful reply. Each concrete repository
//! service must acquire and validate its own trusted selection and sealed committed receipt.
use dof100_domain::{
    AccountId, NativeBirthCareer, NativeRealmKey,
    native_birth_item_ledger::NativeBirthItemLedger,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VerifiedNativeNameProfile,
    },
    native_fresh_role::NativeFreshRoleProfile,
    native_pinned_birth_candidate::NativePinnedBirthCandidate,
    native_pinned_roster::{NativePinnedRosterMember, NativePinnedRosterRequest},
};
use dof100_storage::native_live_roster::NativeLiveRosterSnapshot;
use dof100_wire::{
    NativeCreation5Accepted, NativeCreation5Reply, NativeCreation5Request, NativeRoster2,
    NativeRoster2Row,
};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct NativeCreation5RequestScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub profile: VerifiedNativeNameProfile,
    pub world_revision: u64,
    pub roster_revision: u64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct NativeCreation5WalletFacts {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub profile: VerifiedNativeNameProfile,
    pub amount: i32,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeCreation5PreparationError {
    Rejected20,
    NameProfile(NativeEncodedNameError),
}

pub fn parse_native_creation5_request(
    scope: NativeCreation5RequestScope,
    body: &[u8],
) -> Result<NativePinnedRosterRequest, NativeCreation5PreparationError> {
    use NativeCreation5PreparationError as E;
    let raw = NativeCreation5Request::decode(body).map_err(|_| E::Rejected20)?;
    let name = NativeEncodedRoleName::new(scope.profile, raw.name()).map_err(|err| match err {
        NativeEncodedNameError::InvalidLength
        | NativeEncodedNameError::NonCanonicalEncoding
        | NativeEncodedNameError::Control
        | NativeEncodedNameError::Blank => E::Rejected20,
        other => E::NameProfile(other),
    })?;
    NativeBirthCareer::from_raw_creation(raw.job(), raw.raw_branch()).map_err(|_| E::Rejected20)?;
    Ok(NativePinnedRosterRequest {
        realm: scope.realm,
        profile_id: scope.profile.id().to_owned(),
        owner: scope.owner,
        expected_world_revision: scope.world_revision,
        expected_account_revision: scope.roster_revision,
        name,
        job: raw.job(),
        raw_branch: raw.raw_branch(),
    })
}

pub struct NativeCreation5ReceiptFacts<'a> {
    pub scope: NativeCreation5RequestScope,
    pub wallet: Option<NativeCreation5WalletFacts>,
    pub role_identity: &'a NativePinnedRosterMember,
    pub role_revision: u64,
    pub role_profile: &'a NativeFreshRoleProfile,
    pub role_items: &'a NativeBirthItemLedger,
    pub roster_index: u16,
    pub next_id: u32,
    pub roster: &'a [NativePinnedRosterMember],
    pub live_roster: &'a NativeLiveRosterSnapshot,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeCreation5ProjectionError {
    InconsistentFacts,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NativeCreation5ReplyParts {
    ack: NativeCreation5Reply,
    roster: NativeRoster2,
}

impl NativeCreation5ReplyParts {
    pub fn ack(&self) -> &NativeCreation5Reply {
        &self.ack
    }

    pub fn roster(&self) -> &NativeRoster2 {
        &self.roster
    }
}

/// Checks representable C5/N2 bodies against the candidate and descriptive receipt facts.
/// This pure result is not evidence of a real commit. It must never authorize a reply by
/// itself; only a concrete service holding the same actual committed receipt may publish it.
pub fn project_native_creation5_parts(
    candidate: &NativePinnedBirthCandidate,
    expected_wallet: NativeCreation5WalletFacts,
    actual: NativeCreation5ReceiptFacts<'_>,
) -> Result<NativeCreation5ReplyParts, NativeCreation5ProjectionError> {
    use NativeCreation5ProjectionError::InconsistentFacts as E;
    let request = candidate.request();
    let allocation = candidate.allocation();
    if expected_wallet.realm != request.realm
        || expected_wallet.owner != request.owner
        || expected_wallet.profile != request.name.profile()
        || expected_wallet.amount < 0
        || actual.scope.realm != request.realm
        || actual.scope.owner != request.owner
        || actual.scope.profile != request.name.profile()
        || actual.scope.world_revision != allocation.proposed_world_revision()
        || actual.scope.roster_revision != allocation.proposed_account_revision()
        || actual.wallet != Some(expected_wallet)
        || actual.role_identity != allocation.member()
        || actual.role_revision != 0
        || actual.role_profile != candidate.profile()
        || actual.role_items != candidate.items()
        || actual.roster_index != allocation.roster_index()
        || actual.next_id != allocation.proposed_next_id()
        || actual.roster != allocation.ordered_account_roster()
    {
        return Err(E);
    }
    let snapshot = actual.live_roster;
    snapshot.validate().map_err(|_| E)?;
    if snapshot.realm != actual.scope.realm
        || snapshot.owner != actual.scope.owner
        || snapshot.profile != actual.scope.profile
        || snapshot.world_revision != actual.scope.world_revision
        || snapshot.roster_revision != actual.scope.roster_revision
        || snapshot
            .rows
            .iter()
            .map(|row| &row.identity)
            .ne(actual.roster)
    {
        return Err(E);
    }
    let created = snapshot
        .rows
        .get(usize::from(actual.roster_index))
        .ok_or(E)?;
    let mut expected_wear: Vec<_> = candidate
        .profile()
        .starter_equipment()
        .rows()
        .iter()
        .map(|row| (row.metadata.slot.actor_slot(), row.metadata.template))
        .collect();
    expected_wear.sort_unstable_by_key(|row| row.0);
    if &created.identity != actual.role_identity
        || created.role_revision != actual.role_revision
        || created.level != 1
        || created.worn != expected_wear
    {
        return Err(E);
    }
    // All names are already canonical in the actual pinned profile; the wire layer checks shape.
    let accepted =
        NativeCreation5Accepted::new(actual.roster_index, actual.role_identity.name.raw())
            .map_err(|_| E)?;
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
        .map_err(|_| E)?;
    let roster = NativeRoster2::new(u16::from(snapshot.configured_slots), rows).map_err(|_| E)?;
    Ok(NativeCreation5ReplyParts {
        ack: NativeCreation5Reply::Accepted(accepted),
        roster,
    })
}
