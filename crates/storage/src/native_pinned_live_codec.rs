//! NPL1: closed pinned-role live state payload, not an actual role restoration.
//! Only the known birth + tutorial + starter position transitions are supported.
use crate::{
    memory_native_birth::NativePinnedCommittedRoleRecord,
    native_birth_codec::crc32,
    native_pinned_birth_codec::{
        NativePinnedBirthCodec, NativePinnedBirthCodecError, ValidatedNativePinnedBirthPayload,
    },
};
use dof100_domain::{
    AccountId, CharacterId,
    native_birth_item_ledger::{
        BirthEquipmentInstance, BirthEquipmentPosition as Position, NativeBirthItemLedger,
    },
    native_fresh_role::NativeFreshRoleProfile,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_equipment::FreshStarterAttributes,
    native_starter_move::{
        NativeStarterMoveState, StarterMoveRequest, StarterMoveScope, StarterMoveTarget,
    },
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPL1";
pub const NATIVE_PINNED_LIVE_CODEC_VERSION: u16 = 1;
pub const MAX_NATIVE_PINNED_LIVE_BYTES: usize = 131072;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativePinnedLiveCodecError {
    Birth(NativePinnedBirthCodecError),
    TooLarge,
    Truncated,
    InvalidMagic,
    UnsupportedVersion,
    RulesMismatch,
    ChecksumMismatch,
    RevisionMismatch,
    ScopeMismatch,
    UnsupportedState,
    TrailingData,
    NonCanonicalPayload,
}
impl From<NativePinnedBirthCodecError> for NativePinnedLiveCodecError {
    fn from(value: NativePinnedBirthCodecError) -> Self {
        Self::Birth(value)
    }
}

/// Validated internal representation, not an imported or committed live role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedNativePinnedLivePayload {
    birth: ValidatedNativePinnedBirthPayload,
    revision: u64,
    tutorial_finished: bool,
    live_starter: NativeStarterMoveState,
}
impl ValidatedNativePinnedLivePayload {
    pub fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        &self.birth
    }
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.birth.identity()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn tutorial_finished(&self) -> bool {
        self.tutorial_finished
    }
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        &self.live_starter
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        &[]
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        &[]
    }
}

pub struct NativePinnedLiveCodec {
    generation: NonZeroU64,
    birth_codec: NativePinnedBirthCodec,
}
impl NativePinnedLiveCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedLiveCodecError> {
        Ok(Self {
            generation,
            birth_codec: NativePinnedBirthCodec::new(generation, profile_id)?,
        })
    }

    /// Only the actual committed pinned Memory role's complete known state.
    /// Immutable historic birth facts are not the live asset authority.
    pub fn encode(
        &self,
        role: &NativePinnedCommittedRoleRecord,
    ) -> Result<Vec<u8>, NativePinnedLiveCodecError> {
        use NativePinnedLiveCodecError as E;
        if !role.native_quests().raw_accepted().is_empty()
            || !role.native_quests().raw_completed().is_empty()
        {
            return Err(E::UnsupportedState);
        }
        let identity = role.identity();
        let history = self.birth_codec.encode_historical_birth(
            identity,
            role.birth_profile(),
            role.items(),
        )?;
        let scope = role.live_starter().scope();
        let witness = verify_live(
            identity,
            role.birth_profile(),
            role.items(),
            LiveFacts {
                role_revision: role.revision(),
                tutorial_finished: role.tutorial_finished(),
                scope,
                next: role.live_starter().next_instance(),
                rows: role.live_starter().instances(),
            },
        )?;
        // This equality also checks hidden pure-state fields such as the
        // bound profile and any empty-position locks. No unknown attributes.
        if &witness != role.live_starter() {
            return Err(E::UnsupportedState);
        }
        self.canonical(
            &history,
            role.revision(),
            role.tutorial_finished(),
            &witness,
        )
    }

    /// Expected identity/profile and revision are supplied by the caller;
    /// byte checks are not provenance or authority to publish a role.
    pub fn decode(
        &self,
        bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        expected_revision: u64,
    ) -> Result<ValidatedNativePinnedLivePayload, NativePinnedLiveCodecError> {
        use NativePinnedLiveCodecError as E;
        if bytes.len() > MAX_NATIVE_PINNED_LIVE_BYTES {
            return Err(E::TooLarge);
        }
        let end = bytes.len().checked_sub(4).ok_or(E::Truncated)?;
        let (body, check) = bytes.split_at(end);
        if crc32(body) != u32::from_le_bytes(check.try_into().map_err(|_| E::Truncated)?) {
            return Err(E::ChecksumMismatch);
        }
        let mut r = Reader(body);
        if r.take(4)? != MAGIC {
            return Err(E::InvalidMagic);
        }
        if r.u16()? != NATIVE_PINNED_LIVE_CODEC_VERSION {
            return Err(E::UnsupportedVersion);
        }
        if r.u64()? != self.generation.get() {
            return Err(E::RulesMismatch);
        }
        let revision = r.u64()?;
        if revision != expected_revision {
            return Err(E::RevisionMismatch);
        }
        let history_len = usize::try_from(r.u32()?).map_err(|_| E::TooLarge)?;
        if history_len > crate::native_birth_codec::MAX_NATIVE_BIRTH_BYTES {
            return Err(E::TooLarge);
        }
        let history = r.take(history_len)?;
        let birth = self.birth_codec.decode(history, expected_identity, 0)?;
        let scope = StarterMoveScope {
            owner: AccountId::new(r.u64()?).map_err(|_| E::ScopeMismatch)?,
            character: CharacterId::new(r.u64()?).map_err(|_| E::ScopeMismatch)?,
            revision: r.u64()?,
        };
        let next = NonZeroU64::new(r.u64()?).ok_or(E::UnsupportedState)?;
        let tutorial_finished = match r.byte()? {
            0 => false,
            1 => true,
            _ => return Err(E::UnsupportedState),
        };
        if r.byte()? != 6 {
            return Err(E::UnsupportedState);
        }
        let mut rows = *birth.items().instances();
        // Each record is bound to its independently verified historical
        // local ID/item/metadata and original iteration order.
        for row in &mut rows {
            if r.u64()? != row.local_id.get() || r.u64()? != row.item.get() {
                return Err(E::UnsupportedState);
            }
            let kind = r.byte()?;
            let position = r.u16()?;
            row.position = match (kind, row.position) {
                (1, Position::Worn(slot)) if position == u16::from(slot.internal_slot()) => {
                    Position::Worn(slot)
                }
                (2, Position::Worn(_)) if (3..=40).contains(&position) => Position::Bag(position),
                _ => return Err(E::UnsupportedState),
            };
            if r.byte()? != row.quantity
                || r.u16()? != row.current_durability
                || r.byte()? != attributes_tag(row.attributes)
                || r.byte()? != u8::from(row.locked)
            {
                return Err(E::UnsupportedState);
            }
        }
        // These three explicit counts are the only supported live empty
        // position-lock / raw accepted / raw completed fields.
        if r.u16()? != 0 || r.u16()? != 0 || r.u16()? != 0 {
            return Err(E::UnsupportedState);
        }
        if !r.0.is_empty() {
            return Err(E::TrailingData);
        }
        let live_starter = verify_live(
            expected_identity,
            birth.profile(),
            birth.items(),
            LiveFacts {
                role_revision: revision,
                tutorial_finished,
                scope,
                next,
                rows: &rows,
            },
        )?;
        if self
            .canonical(history, revision, tutorial_finished, &live_starter)?
            .as_slice()
            != bytes
        {
            return Err(E::NonCanonicalPayload);
        }
        Ok(ValidatedNativePinnedLivePayload {
            birth,
            revision,
            tutorial_finished,
            live_starter,
        })
    }

    fn canonical(
        &self,
        history: &[u8],
        revision: u64,
        tutorial_finished: bool,
        live: &NativeStarterMoveState,
    ) -> Result<Vec<u8>, NativePinnedLiveCodecError> {
        use NativePinnedLiveCodecError as E;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&NATIVE_PINNED_LIVE_CODEC_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.generation.get().to_le_bytes());
        bytes.extend_from_slice(&revision.to_le_bytes());
        bytes.extend_from_slice(
            &u32::try_from(history.len())
                .map_err(|_| E::TooLarge)?
                .to_le_bytes(),
        );
        bytes.extend_from_slice(history);
        let scope = live.scope();
        for value in [
            scope.owner.get(),
            scope.character.get(),
            scope.revision,
            live.next_instance().get(),
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.push(u8::from(tutorial_finished));
        bytes.push(6);
        for row in live.instances() {
            bytes.extend_from_slice(&row.local_id.get().to_le_bytes());
            bytes.extend_from_slice(&row.item.get().to_le_bytes());
            let (kind, position) = match row.position {
                Position::Worn(slot) => (1, u16::from(slot.internal_slot())),
                Position::Bag(slot) => (2, slot),
                _ => return Err(E::UnsupportedState),
            };
            bytes.push(kind);
            bytes.extend_from_slice(&position.to_le_bytes());
            bytes.push(row.quantity);
            bytes.extend_from_slice(&row.current_durability.to_le_bytes());
            bytes.push(attributes_tag(row.attributes));
            bytes.push(u8::from(row.locked));
        }
        // Closed live state: explicit empty locks and raw task lists.
        bytes.extend_from_slice(&[0; 6]);
        let checksum = crc32(&bytes);
        bytes.extend_from_slice(&checksum.to_le_bytes());
        if bytes.len() > MAX_NATIVE_PINNED_LIVE_BYTES {
            return Err(E::TooLarge);
        }
        Ok(bytes)
    }
}

fn attributes_tag(attributes: FreshStarterAttributes) -> u8 {
    match attributes {
        FreshStarterAttributes::NoExplicitRecords => 0,
    }
}

/// In this exact closed domain, each asset move toggles Worn↔Bag, and one
/// tutorial commit increments only the role revision. k bagged items require
/// k moves; every extra reachable move is part of a two-step cycle. This is
/// a bounded *state reachability witness*, not a reconstructed event history.
struct LiveFacts<'a> {
    role_revision: u64,
    tutorial_finished: bool,
    scope: StarterMoveScope,
    next: NonZeroU64,
    rows: &'a [BirthEquipmentInstance; 6],
}

fn verify_live(
    identity: &NativePinnedRosterMember,
    profile: &NativeFreshRoleProfile,
    items: &NativeBirthItemLedger,
    facts: LiveFacts<'_>,
) -> Result<NativeStarterMoveState, NativePinnedLiveCodecError> {
    use NativePinnedLiveCodecError as E;
    let LiveFacts {
        role_revision,
        tutorial_finished,
        scope,
        next,
        rows,
    } = facts;
    if scope.owner != identity.owner || scope.character != identity.id {
        return Err(E::ScopeMismatch);
    }
    if scope
        .revision
        .checked_add(u64::from(u8::from(tutorial_finished)))
        != Some(role_revision)
    {
        return Err(E::RevisionMismatch);
    }
    if next != items.next_instance() {
        return Err(E::UnsupportedState);
    }
    let mut bagged = 0_u64;
    for (row, birth) in rows.iter().zip(items.instances()) {
        // Every immutable item field must match the complete historical
        // starter instance, currently only positions may change.
        if (BirthEquipmentInstance {
            position: birth.position,
            ..*row
        }) != *birth
        {
            return Err(E::UnsupportedState);
        }
        match row.position {
            Position::Worn(_) if row.position == birth.position => {}
            Position::Bag(bag) if (3..=40).contains(&bag) => bagged += 1,
            _ => return Err(E::UnsupportedState),
        }
    }
    let remaining = scope
        .revision
        .checked_sub(bagged)
        .ok_or(E::RevisionMismatch)?;
    if remaining % 2 != 0 {
        return Err(E::RevisionMismatch);
    }
    // The remaining even revision is accounted for by possible wear/bag
    // cycles. Do not replay them or fabricate an event log. Use this
    // revision label only for the ≤6 actual pure transitions of the witness.
    let mut witness = NativeStarterMoveState::from_birth(
        StarterMoveScope {
            revision: remaining,
            ..scope
        },
        profile,
        items,
    )
    .map_err(|_| E::UnsupportedState)?;
    for row in rows {
        if let Position::Bag(bag) = row.position {
            let birth = witness
                .instances()
                .iter()
                .find(|item| item.local_id == row.local_id)
                .copied()
                .ok_or(E::UnsupportedState)?;
            witness
                .apply(StarterMoveRequest {
                    scope: witness.scope(),
                    local_id: birth.local_id,
                    item: birth.item,
                    source: birth.position,
                    target: StarterMoveTarget::EmptyBag(bag),
                })
                .map_err(|_| E::UnsupportedState)?;
        }
    }
    if witness.scope() != scope || witness.instances() != rows || witness.next_instance() != next {
        return Err(E::UnsupportedState);
    }
    Ok(witness)
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], NativePinnedLiveCodecError> {
        if count > self.0.len() {
            return Err(NativePinnedLiveCodecError::Truncated);
        }
        let (front, rest) = self.0.split_at(count);
        self.0 = rest;
        Ok(front)
    }
    fn byte(&mut self) -> Result<u8, NativePinnedLiveCodecError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, NativePinnedLiveCodecError> {
        Ok(u16::from_le_bytes(
            self.take(2)?
                .try_into()
                .map_err(|_| NativePinnedLiveCodecError::Truncated)?,
        ))
    }
    fn u32(&mut self) -> Result<u32, NativePinnedLiveCodecError> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| NativePinnedLiveCodecError::Truncated)?,
        ))
    }
    fn u64(&mut self) -> Result<u64, NativePinnedLiveCodecError> {
        Ok(u64::from_le_bytes(
            self.take(8)?
                .try_into()
                .map_err(|_| NativePinnedLiveCodecError::Truncated)?,
        ))
    }
}
