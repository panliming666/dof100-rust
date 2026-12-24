//! NPB1: fixed verified encoded-name profile birth-only payload. No migration,
//! persisted role restoration, Cera, actual client packet, or DB operations.
use crate::{
    memory_native_birth::NativePinnedCommittedRoleRecord,
    native_birth_codec::{
        MAX_NATIVE_BIRTH_BYTES, NativeBirthCodecError, crc32, finish_birth_bytes,
    },
};
use dof100_domain::{
    NATIVE_ROLE_MAX_ID, NATIVE_ROLE_NAME_BYTES, NATIVE_ROSTER_CAPACITY,
    native_birth_item_ledger::NativeBirthItemLedger,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VerifiedNativeNameProfile,
    },
    native_fresh_role::{NativeFreshRoleProfile, plan_native_fresh_role},
    native_pinned_birth_candidate::NativePinnedBirthCandidate,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_move::{NativeStarterMoveState, StarterMoveScope},
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPB1";
pub const NATIVE_PINNED_BIRTH_CODEC_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativePinnedBirthCodecError {
    Profile(NativeEncodedNameError),
    ProfileMismatch,
    Codec(NativeBirthCodecError),
}
impl From<NativeBirthCodecError> for NativePinnedBirthCodecError {
    fn from(value: NativeBirthCodecError) -> Self {
        Self::Codec(value)
    }
}
impl From<NativeEncodedNameError> for NativePinnedBirthCodecError {
    fn from(value: NativeEncodedNameError) -> Self {
        Self::Profile(value)
    }
}

/// Validated bytes only, not a persisted role, authentication or receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedNativePinnedBirthPayload {
    identity: NativePinnedRosterMember,
    profile: NativeFreshRoleProfile,
    items: NativeBirthItemLedger,
}
impl ValidatedNativePinnedBirthPayload {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        &self.identity
    }
    pub fn name_profile(&self) -> VerifiedNativeNameProfile {
        self.identity.name.profile()
    }
    pub fn revision(&self) -> u64 {
        0
    }
    pub fn profile(&self) -> &NativeFreshRoleProfile {
        &self.profile
    }
    pub fn items(&self) -> &NativeBirthItemLedger {
        &self.items
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        &[]
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        &[]
    }
}

pub struct NativePinnedBirthCodec {
    generation: NonZeroU64,
    profile: VerifiedNativeNameProfile,
}
impl NativePinnedBirthCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedBirthCodecError> {
        Ok(Self {
            generation,
            profile: VerifiedNativeNameProfile::require(profile_id)?,
        })
    }

    /// A real committed pinned Memory role must still be exactly at birth,
    /// including its actual live equipment, tutorial and native quest state.
    pub fn encode(
        &self,
        role: &NativePinnedCommittedRoleRecord,
    ) -> Result<Vec<u8>, NativePinnedBirthCodecError> {
        use NativeBirthCodecError as E;
        if role.revision() != 0
            || role.tutorial_finished()
            || role.birth_profile().tutorial_finished()
            || !role.native_quests().raw_accepted().is_empty()
            || !role.native_quests().raw_completed().is_empty()
        {
            return Err(E::NotFreshBirth.into());
        }
        let identity = role.identity();
        let profile = role.birth_profile();
        let (expected_profile, expected_items) =
            self.canonical_birth(identity, profile.created_utc_seconds())?;
        let expected_live = NativeStarterMoveState::from_birth(
            StarterMoveScope {
                owner: identity.owner,
                character: identity.id,
                revision: 0,
            },
            &expected_profile,
            &expected_items,
        )
        .map_err(|_| E::NonCanonicalPayload)?;
        if profile != &expected_profile
            || role.items() != &expected_items
            || role.live_starter() != &expected_live
        {
            return Err(E::NonCanonicalPayload.into());
        }
        self.canonical_bytes(identity, profile, role.items())
    }

    /// Immutable birth facts for a distinct validated live-role codec.
    /// This is not the committed-record encode path or a public restore.
    pub(crate) fn encode_historical_birth(
        &self,
        identity: &NativePinnedRosterMember,
        profile: &NativeFreshRoleProfile,
        items: &NativeBirthItemLedger,
    ) -> Result<Vec<u8>, NativePinnedBirthCodecError> {
        use NativeBirthCodecError as E;
        let (expected_profile, expected_items) =
            self.canonical_birth(identity, profile.created_utc_seconds())?;
        if profile != &expected_profile || items != &expected_items {
            return Err(E::NonCanonicalPayload.into());
        }
        self.canonical_bytes(identity, profile, items)
    }

    /// Only a sealed proposal's canonical uncommitted bytes. A future actual
    /// repository must revalidate the request/roster/wallet under its lock.
    pub fn prepare_uncommitted(
        &self,
        candidate: &NativePinnedBirthCandidate,
    ) -> Result<Vec<u8>, NativePinnedBirthCodecError> {
        use NativeBirthCodecError as E;
        let identity = candidate.allocation().member();
        if candidate.request().profile_id != self.profile.id()
            || candidate.request().name != identity.name
        {
            return Err(NativePinnedBirthCodecError::ProfileMismatch);
        }
        let profile = candidate.profile();
        let (expected_profile, expected_items) =
            self.canonical_birth(identity, profile.created_utc_seconds())?;
        if profile != &expected_profile || candidate.items() != &expected_items {
            return Err(E::NonCanonicalPayload.into());
        }
        self.canonical_bytes(identity, profile, candidate.items())
    }

    /// Header is checked against the complete external pinned identity/profile.
    /// Independently rederive the canonical full birth body and compare every
    /// byte rather than trusting arbitrary counts, decoded spelling or keys.
    /// CRC is corruption detection, not provenance or authentication.
    pub fn decode(
        &self,
        bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        expected_revision: u64,
    ) -> Result<ValidatedNativePinnedBirthPayload, NativePinnedBirthCodecError> {
        use NativeBirthCodecError as E;
        if bytes.len() > MAX_NATIVE_BIRTH_BYTES {
            return Err(E::TooLarge.into());
        }
        let split = bytes.len().checked_sub(4).ok_or(E::Truncated)?;
        let (body, check) = bytes.split_at(split);
        if crc32(body) != u32::from_le_bytes(check.try_into().map_err(|_| E::Truncated)?) {
            return Err(E::ChecksumMismatch.into());
        }
        if body.get(..4).ok_or(E::Truncated)? != MAGIC {
            return Err(E::InvalidMagic.into());
        }
        if u16::from_le_bytes(
            body.get(4..6)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        ) != NATIVE_PINNED_BIRTH_CODEC_VERSION
        {
            return Err(E::UnsupportedVersion.into());
        }
        if u64::from_le_bytes(
            body.get(6..14)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        ) != self.generation.get()
        {
            return Err(E::RulesMismatch.into());
        }
        let prefix = self.profile_prefix()?;
        if body.get(..prefix.len()).ok_or(E::Truncated)? != prefix.as_slice() {
            return Err(NativePinnedBirthCodecError::ProfileMismatch);
        }
        if expected_revision != 0 {
            return Err(E::NotFreshBirth.into());
        }
        let rev_offset = prefix.len() + 24;
        let revision = u64::from_le_bytes(
            body.get(rev_offset..rev_offset + 8)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        );
        if revision != 0 {
            return Err(E::NotFreshBirth.into());
        }
        let header = self.header(expected_identity)?;
        if body.get(..header.len()).ok_or(E::Truncated)? != header.as_slice() {
            return Err(E::IdentityMismatch.into());
        }
        let created = i64::from_le_bytes(
            body.get(header.len()..header.len() + 8)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        );
        let (profile, items) = self.canonical_birth(expected_identity, created)?;
        let canonical = self.canonical_bytes(expected_identity, &profile, &items)?;
        if bytes.len() < canonical.len() {
            return Err(E::Truncated.into());
        }
        if bytes.len() > canonical.len() {
            return Err(E::TrailingData.into());
        }
        if bytes != canonical.as_slice() {
            return Err(E::NonCanonicalPayload.into());
        }
        Ok(ValidatedNativePinnedBirthPayload {
            identity: expected_identity.clone(),
            profile,
            items,
        })
    }

    fn profile_prefix(&self) -> Result<Vec<u8>, NativePinnedBirthCodecError> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&NATIVE_PINNED_BIRTH_CODEC_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.generation.get().to_le_bytes());
        let id = self.profile.id();
        push_sized(&mut bytes, id.as_bytes())?;
        // The verified name-profile ID includes the exact profile.json SHA256.
        // Store both its original complete string and the binary 32-byte hash.
        let (_, hash) = id
            .rsplit_once(':')
            .ok_or(NativePinnedBirthCodecError::ProfileMismatch)?;
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(NativePinnedBirthCodecError::ProfileMismatch);
        }
        for i in 0..32 {
            bytes.push(
                u8::from_str_radix(&hash[2 * i..2 * i + 2], 16)
                    .map_err(|_| NativePinnedBirthCodecError::ProfileMismatch)?,
            );
        }
        Ok(bytes)
    }

    fn header(
        &self,
        identity: &NativePinnedRosterMember,
    ) -> Result<Vec<u8>, NativePinnedBirthCodecError> {
        use NativeBirthCodecError as E;
        if identity.name.profile() != self.profile {
            return Err(NativePinnedBirthCodecError::ProfileMismatch);
        }
        if identity.id.get() > NATIVE_ROLE_MAX_ID || identity.slot >= NATIVE_ROSTER_CAPACITY {
            return Err(E::IdentityMismatch.into());
        }
        let exact = NativeEncodedRoleName::new(self.profile, identity.name.raw())?;
        if exact != identity.name {
            return Err(E::IdentityMismatch.into());
        }
        let mut bytes = self.profile_prefix()?;
        for value in [
            identity.realm.get(),
            identity.owner.get(),
            identity.id.get(),
            0,
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.push(identity.slot);
        push_sized(&mut bytes, identity.name.raw())?;
        push_sized(&mut bytes, identity.name.decoded().as_bytes())?;
        let key = identity.name.comparison_key();
        if key.len() > NATIVE_ROLE_NAME_BYTES {
            return Err(E::IdentityMismatch.into());
        }
        bytes.push(u8::try_from(key.len()).map_err(|_| E::IdentityMismatch)?);
        for scalar in key {
            bytes.extend_from_slice(&scalar.to_le_bytes());
        }
        bytes.extend_from_slice(&[identity.birth_career.job(), identity.birth_career.branch()]);
        Ok(bytes)
    }

    fn canonical_birth(
        &self,
        identity: &NativePinnedRosterMember,
        created: i64,
    ) -> Result<(NativeFreshRoleProfile, NativeBirthItemLedger), NativePinnedBirthCodecError> {
        use NativeBirthCodecError as E;
        if identity.name.profile() != self.profile {
            return Err(NativePinnedBirthCodecError::ProfileMismatch);
        }
        let profile = plan_native_fresh_role(
            identity.birth_career.job(),
            identity.birth_career.branch(),
            created,
        )
        .map_err(|_| E::NonCanonicalPayload)?;
        let items = NativeBirthItemLedger::from_starter(profile.starter_equipment())
            .map_err(|_| E::NonCanonicalPayload)?;
        Ok((profile, items))
    }

    fn canonical_bytes(
        &self,
        identity: &NativePinnedRosterMember,
        profile: &NativeFreshRoleProfile,
        items: &NativeBirthItemLedger,
    ) -> Result<Vec<u8>, NativePinnedBirthCodecError> {
        Ok(finish_birth_bytes(self.header(identity)?, profile, items)?)
    }
}

fn push_sized(out: &mut Vec<u8>, value: &[u8]) -> Result<(), NativePinnedBirthCodecError> {
    out.push(u8::try_from(value.len()).map_err(|_| NativeBirthCodecError::TooLarge)?);
    out.extend_from_slice(value);
    Ok(())
}
