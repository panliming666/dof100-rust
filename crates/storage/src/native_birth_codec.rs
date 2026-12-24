//! Independent NRB1 birth-only codec. No legacy Character/V1-V5 decoding,
//! committed role restoration, account wallet, persistence or authentication.
use crate::memory_native_birth::NativeCommittedRoleRecord;
use dof100_domain::{
    NATIVE_ROLE_MAX_ID, NATIVE_ROSTER_CAPACITY, NativeRosterMember,
    native_birth_candidate::NativeBirthCandidate,
    native_birth_item_ledger::{BirthEquipmentPosition, NativeBirthItemLedger},
    native_fresh_role::{NativeFreshRoleProfile, plan_native_fresh_role},
    native_starter_equipment::FreshStarterAttributes,
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NRB1";
pub const NATIVE_BIRTH_CODEC_VERSION: u16 = 1;
pub const MAX_NATIVE_BIRTH_BYTES: usize = 65536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeBirthCodecError {
    TooLarge,
    Truncated,
    InvalidMagic,
    UnsupportedVersion,
    RulesMismatch,
    ChecksumMismatch,
    IdentityMismatch,
    NotFreshBirth,
    NonCanonicalPayload,
    TrailingData,
}

/// A validated input payload, not a committed role, credential or proof of
/// database provenance. Callers must separately verify the trusted record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedNativeBirthPayload {
    identity: NativeRosterMember,
    profile: NativeFreshRoleProfile,
    items: NativeBirthItemLedger,
}
impl ValidatedNativeBirthPayload {
    pub fn identity(&self) -> &NativeRosterMember {
        &self.identity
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
    /// Decoded raw fields were canonically empty. No live ledger is created.
    pub fn raw_accepted_quests(&self) -> &[u32] {
        &[]
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        &[]
    }
}

pub struct NativeBirthCodec {
    generation: NonZeroU64,
}
impl NativeBirthCodec {
    pub fn new(generation: NonZeroU64) -> Self {
        Self { generation }
    }

    /// Encode only a real committed in-memory birth record at revision zero.
    /// No changed role can be encoded by this record entry point.
    pub fn encode(
        &self,
        role: &NativeCommittedRoleRecord,
    ) -> Result<Vec<u8>, NativeBirthCodecError> {
        use NativeBirthCodecError as E;
        if role.revision() != 0
            || role.tutorial_finished()
            || role.birth_profile().tutorial_finished()
            || !role.native_quests().raw_accepted().is_empty()
            || !role.native_quests().raw_completed().is_empty()
        {
            return Err(E::NotFreshBirth);
        }
        let profile = role.birth_profile();
        let (expected_profile, expected_items) =
            canonical_birth(role.identity(), profile.created_utc_seconds())?;
        if profile != &expected_profile || role.items() != &expected_items {
            return Err(E::NonCanonicalPayload);
        }
        self.canonical_bytes(role.identity(), profile, role.items())
    }

    /// Prepare the canonical bytes of a still-uncommitted sealed candidate.
    /// Only a repository holding and revalidating its real transaction may
    /// persist these bytes. This is not a committed role or receipt.
    pub fn prepare_uncommitted(
        &self,
        candidate: &NativeBirthCandidate,
    ) -> Result<Vec<u8>, NativeBirthCodecError> {
        let identity = candidate.allocation().member();
        let profile = candidate.profile();
        let (expected_profile, expected_items) =
            canonical_birth(identity, profile.created_utc_seconds())?;
        if profile != &expected_profile || candidate.items() != &expected_items {
            return Err(NativeBirthCodecError::NonCanonicalPayload);
        }
        self.canonical_bytes(identity, profile, candidate.items())
    }

    /// Decode only against the expected complete external identity and
    /// revision. CRC detects errors, not malicious replacement. Header identity
    /// is bounded; the body is verified byte-for-byte against independently
    /// rederived actual original data, without allocating attacker-supplied
    /// counts or silently accepting a partially initialized role.
    pub fn decode(
        &self,
        bytes: &[u8],
        expected_identity: &NativeRosterMember,
        expected_revision: u64,
    ) -> Result<ValidatedNativeBirthPayload, NativeBirthCodecError> {
        use NativeBirthCodecError as E;
        if bytes.len() > MAX_NATIVE_BIRTH_BYTES {
            return Err(E::TooLarge);
        }
        let split = bytes.len().checked_sub(4).ok_or(E::Truncated)?;
        let (body, check) = bytes.split_at(split);
        if crc32(body) != u32::from_le_bytes(check.try_into().map_err(|_| E::Truncated)?) {
            return Err(E::ChecksumMismatch);
        }
        if body.get(..4).ok_or(E::Truncated)? != MAGIC {
            return Err(E::InvalidMagic);
        }
        let version = u16::from_le_bytes(
            body.get(4..6)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        );
        if version != NATIVE_BIRTH_CODEC_VERSION {
            return Err(E::UnsupportedVersion);
        }
        let generation = u64::from_le_bytes(
            body.get(6..14)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        );
        if generation != self.generation.get() {
            return Err(E::RulesMismatch);
        }
        if expected_revision != 0 {
            return Err(E::NotFreshBirth);
        }
        let revision = u64::from_le_bytes(
            body.get(38..46)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        );
        if revision != 0 {
            return Err(E::NotFreshBirth);
        }
        let header = self.header(expected_identity)?;
        if body.get(..header.len()).ok_or(E::Truncated)? != header.as_slice() {
            return Err(E::IdentityMismatch);
        }
        let created = i64::from_le_bytes(
            body.get(header.len()..header.len() + 8)
                .ok_or(E::Truncated)?
                .try_into()
                .map_err(|_| E::Truncated)?,
        );
        let (profile, items) = canonical_birth(expected_identity, created)?;
        let canonical = self.canonical_bytes(expected_identity, &profile, &items)?;
        if bytes.len() < canonical.len() {
            return Err(E::Truncated);
        }
        if bytes.len() > canonical.len() {
            return Err(E::TrailingData);
        }
        if bytes != canonical.as_slice() {
            return Err(E::NonCanonicalPayload);
        }
        Ok(ValidatedNativeBirthPayload {
            identity: expected_identity.clone(),
            profile,
            items,
        })
    }

    fn header(&self, identity: &NativeRosterMember) -> Result<Vec<u8>, NativeBirthCodecError> {
        use NativeBirthCodecError as E;
        if identity.id.get() > NATIVE_ROLE_MAX_ID || identity.slot >= NATIVE_ROSTER_CAPACITY {
            return Err(E::IdentityMismatch);
        }
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        put16(&mut bytes, NATIVE_BIRTH_CODEC_VERSION);
        put64(&mut bytes, self.generation.get());
        put64(&mut bytes, identity.realm.get());
        put64(&mut bytes, identity.owner.get());
        put64(&mut bytes, identity.id.get());
        put64(&mut bytes, 0); // role revision
        bytes.push(identity.slot);
        for name in [identity.name.raw(), identity.name.comparison_key()] {
            bytes.push(u8::try_from(name.len()).map_err(|_| E::IdentityMismatch)?);
            bytes.extend_from_slice(name.as_bytes());
        }
        bytes.extend_from_slice(&[identity.birth_career.job(), identity.birth_career.branch()]);
        Ok(bytes)
    }

    fn canonical_bytes(
        &self,
        identity: &NativeRosterMember,
        profile: &NativeFreshRoleProfile,
        items: &NativeBirthItemLedger,
    ) -> Result<Vec<u8>, NativeBirthCodecError> {
        finish_birth_bytes(self.header(identity)?, profile, items)
    }
}

/// Exact shared birth-state field layout. Separate identity headers delimit
/// NRB1 and NPB1 namespaces; this does not merge role/name authority.
pub(crate) fn finish_birth_bytes(
    mut bytes: Vec<u8>,
    profile: &NativeFreshRoleProfile,
    items: &NativeBirthItemLedger,
) -> Result<Vec<u8>, NativeBirthCodecError> {
    use NativeBirthCodecError as E;
    bytes.extend_from_slice(&profile.created_utc_seconds().to_le_bytes());
    let xp = profile.progression();
    bytes.extend_from_slice(&[xp.level(), profile.career().awakening_stage()]);
    put64(&mut bytes, xp.total_exp());
    put16(&mut bytes, xp.natural_points().sp);
    bytes.push(xp.natural_points().tp);
    put64(&mut bytes, profile.sp_spent());
    put64(&mut bytes, profile.gold());
    let loc = profile.location();
    put16(&mut bytes, loc.town());
    bytes.push(loc.area());
    put16(&mut bytes, loc.x());
    put16(&mut bytes, loc.y());
    put16(&mut bytes, profile.fatigue_limit());
    put16(&mut bytes, profile.fatigue_remaining());
    bytes.extend_from_slice(&profile.fatigue_day().ordinal().to_le_bytes());
    bytes.extend_from_slice(&[
        u8::from(profile.tutorial_finished()),
        profile.inventory_expansion_stage(),
        profile.personal_cargo_expansion_stage(),
    ]);
    put16(&mut bytes, profile.personal_cargo_capacity());

    put_count(&mut bytes, profile.career().skills().len())?;
    for skill in profile.career().skills() {
        put16(&mut bytes, skill.id);
        bytes.extend_from_slice(&[skill.rank, skill.slot]);
    }

    put_count(&mut bytes, items.instances().len())?;
    put64(&mut bytes, items.next_instance().get());
    for (item, worn) in items
        .instances()
        .iter()
        .zip(profile.starter_equipment().rows())
    {
        let BirthEquipmentPosition::Worn(slot) = item.position else {
            return Err(E::NonCanonicalPayload);
        };
        let metadata = worn.metadata;
        put64(&mut bytes, item.local_id.get());
        put64(&mut bytes, item.item.get());
        // Explicit worn-position tag and both native slot namespaces.
        bytes.extend_from_slice(&[1, slot.internal_slot(), slot.actor_slot(), item.quantity]);
        put16(&mut bytes, item.current_durability);
        bytes.extend_from_slice(&[
            metadata.rarity,
            metadata.minimum_level,
            metadata.repair_grade,
        ]);
        put16(&mut bytes, metadata.sell_price);
        put16(&mut bytes, metadata.repair_price);
        put16(&mut bytes, metadata.max_durability);
        match metadata.weapon_rule {
            None => bytes.push(0),
            Some(rule) => {
                bytes.push(1);
                put16(&mut bytes, rule.job_mask);
                bytes.push(u8::from(rule.light_skill_required));
            }
        }
        bytes.push(match item.attributes {
            FreshStarterAttributes::NoExplicitRecords => 0,
        });
        bytes.push(u8::from(item.locked));
    }
    // Every original fresh empty field is encoded explicitly, not inferred
    // from missing tail bytes. This format does not accept populated ones.
    put_count(&mut bytes, items.carried_equipment().count())?;
    put_count(&mut bytes, items.material_counts().len())?;
    bytes.push(u8::from(items.title().is_some()));
    put_count(&mut bytes, items.empty_position_locks().len())?;
    put_count(&mut bytes, profile.raw_inventory().len())?;
    put_count(&mut bytes, profile.raw_avatar_inventory().len())?;
    // Live task arrays were verified empty on the actual committed record.
    put_count(&mut bytes, 0)?;
    put_count(&mut bytes, 0)?;
    let checksum = crc32(&bytes);
    bytes.extend_from_slice(&checksum.to_le_bytes());
    if bytes.len() > MAX_NATIVE_BIRTH_BYTES {
        return Err(E::TooLarge);
    }
    Ok(bytes)
}

fn canonical_birth(
    identity: &NativeRosterMember,
    created: i64,
) -> Result<(NativeFreshRoleProfile, NativeBirthItemLedger), NativeBirthCodecError> {
    use NativeBirthCodecError as E;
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

fn put16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn put64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn put_count(out: &mut Vec<u8>, count: usize) -> Result<(), NativeBirthCodecError> {
    put16(
        out,
        u16::try_from(count).map_err(|_| NativeBirthCodecError::TooLarge)?,
    );
    Ok(())
}

pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 0 {
                crc >> 1
            } else {
                (crc >> 1) ^ 0xedb88320
            };
        }
    }
    !crc
}
