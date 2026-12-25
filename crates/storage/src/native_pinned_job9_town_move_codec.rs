//! Closed NTW1 terminal job9 Town starter-move witness. No live store,
//! role selection/authentication, disassembly, shared-material or wallet mutation.
use crate::{
    native_birth_codec::crc32,
    native_pinned_job9_tutorial_codec::{
        MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES, NativePinnedJob9TutorialCodec,
        NativePinnedJob9TutorialCodecError, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use dof100_domain::{
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_equipment::StarterWearSlot,
    native_starter_move::{
        NativeStarterMoveState, StarterMoveError, StarterMoveReceipt, StarterMoveRequest,
        StarterMoveTarget,
    },
};
use std::num::NonZeroU64;

const HEADER: usize = 40;
const BEFORE_REVISION: u64 = 24;
const AFTER_REVISION: u64 = 25;
const SHOULDER: u32 = 400180181;
const BAG_CELL: u16 = 9;
pub const MAX_NATIVE_PINNED_JOB9_TOWN_MOVE_BYTES: usize =
    MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES + HEADER + 4;

/// An independent repository/host must bind the already-returned, currently
/// selected role to its real Town phase. These fields are not client inputs
/// or a self-authenticating selection lease.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedNativeJob9TownMove {
    pub selection: NativePinnedLiveSelection,
    pub selection_generation: NonZeroU64,
    pub entry_revision: u64,
    pub town: u16,
    pub area: u16,
    pub ready: bool,
    pub no_active_run: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9TownMoveError {
    Tutorial(NativePinnedJob9TutorialCodecError),
    Move(StarterMoveError),
    WrongScope,
    WrongGate,
    WrongRequest,
    UnsupportedState,
    InvalidPayload,
    NonCanonicalPayload,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9TownMove {
    historical: ValidatedNativePinnedJob9TutorialPayload,
    historical_bytes: Vec<u8>,
    starter: NativeStarterMoveState,
    movement: StarterMoveReceipt,
}

impl ValidatedNativePinnedJob9TownMove {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.historical.identity()
    }

    pub fn revision(&self) -> u64 {
        AFTER_REVISION
    }

    pub fn historical_terminal(&self) -> &ValidatedNativePinnedJob9TutorialPayload {
        &self.historical
    }

    pub fn historical_bytes(&self) -> &[u8] {
        &self.historical_bytes
    }

    /// This derived state is the only current starter-asset view. The
    /// historical terminal remains an immutable proof, not another live bag.
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        &self.starter
    }

    pub fn movement(&self) -> StarterMoveReceipt {
        self.movement
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedJob9TownMove {
    trusted: TrustedNativeJob9TownMove,
    request: StarterMoveRequest,
    after: ValidatedNativePinnedJob9TownMove,
    after_bytes: Vec<u8>,
}

impl PendingNativePinnedJob9TownMove {
    pub fn after(&self) -> &ValidatedNativePinnedJob9TownMove {
        &self.after
    }

    pub fn after_bytes(&self) -> &[u8] {
        &self.after_bytes
    }
}

pub struct NativePinnedJob9TownMoveCodec {
    generation: NonZeroU64,
    tutorial: NativePinnedJob9TutorialCodec,
}

impl NativePinnedJob9TownMoveCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9TownMoveError> {
        use NativePinnedJob9TownMoveError as E;
        Ok(Self {
            generation,
            tutorial: NativePinnedJob9TutorialCodec::new(generation, profile_id)
                .map_err(E::Tutorial)?,
        })
    }

    fn derive(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
    ) -> Result<
        (ValidatedNativePinnedJob9TownMove, StarterMoveRequest),
        NativePinnedJob9TownMoveError,
    > {
        use NativePinnedJob9TownMoveError as E;
        let historical = self
            .tutorial
            .decode(bytes, identity, BEFORE_REVISION)
            .map_err(E::Tutorial)?;
        let ledger = historical.ledger().ok_or(E::UnsupportedState)?;
        if historical.birth().profile().career().job() != 9
            || historical.birth().profile().career().branch() != 0
            || !historical.tutorial_finished()
            || !ledger.is_complete()
            || ledger.revision() != 23
            || historical.live_progression().level() != 2
            || historical.live_progression().total_exp() != 1248
            || historical.current_skill_paid_sp() != 0
            || historical.current_skills().len() != 22
            || !historical.raw_accepted_quests().is_empty()
            || !historical.raw_completed_quests().is_empty()
            || historical.live_starter().scope().revision != 0
            || historical.live_starter().instances() != historical.birth().items().instances()
        {
            return Err(E::UnsupportedState);
        }
        let mut starter = historical.live_starter().clone();
        let source = Position::Worn(StarterWearSlot::Shoulder);
        let shoulder = starter
            .instances()
            .iter()
            .find(|row| row.position == source && row.item.get() == u64::from(SHOULDER))
            .copied()
            .ok_or(E::UnsupportedState)?;
        if shoulder.quantity != 1 || shoulder.locked || shoulder.current_durability != 32 {
            return Err(E::UnsupportedState);
        }
        let request = StarterMoveRequest {
            scope: starter.scope(),
            local_id: shoulder.local_id,
            item: shoulder.item,
            source,
            target: StarterMoveTarget::AutoBag,
        };
        let movement = starter.apply(request).map_err(E::Move)?;
        if movement.to != Position::Bag(BAG_CELL)
            || movement.after.revision != 1
            || starter.next_instance() != historical.live_starter().next_instance()
        {
            return Err(E::UnsupportedState);
        }
        Ok((
            ValidatedNativePinnedJob9TownMove {
                historical,
                historical_bytes: bytes.to_vec(),
                starter,
                movement,
            },
            request,
        ))
    }

    fn encode(
        &self,
        value: &ValidatedNativePinnedJob9TownMove,
    ) -> Result<Vec<u8>, NativePinnedJob9TownMoveError> {
        use NativePinnedJob9TownMoveError as E;
        let len = u32::try_from(value.historical_bytes.len()).map_err(|_| E::InvalidPayload)?;
        let mut out = Vec::with_capacity(HEADER + value.historical_bytes.len() + 4);
        out.extend_from_slice(b"NTW1");
        out.extend_from_slice(&self.generation.get().to_le_bytes());
        out.extend_from_slice(&AFTER_REVISION.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&value.movement.local_id.get().to_le_bytes());
        out.extend_from_slice(&SHOULDER.to_le_bytes());
        out.push(StarterWearSlot::Shoulder.actor_slot());
        out.extend_from_slice(&BAG_CELL.to_le_bytes());
        out.push(0);
        out.extend_from_slice(&value.historical_bytes);
        let crc = crc32(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(out)
    }

    /// Trusted entry state stays in its existing authority. This candidate
    /// only changes precisely one current equipment position in the role.
    pub fn plan(
        &self,
        historical_bytes: &[u8],
        historical: &ValidatedNativePinnedJob9TutorialPayload,
        trusted: TrustedNativeJob9TownMove,
        request: StarterMoveRequest,
    ) -> Result<PendingNativePinnedJob9TownMove, NativePinnedJob9TownMoveError> {
        use NativePinnedJob9TownMoveError as E;
        let identity = historical.identity();
        if trusted.selection.realm != identity.realm
            || trusted.selection.owner != identity.owner
            || trusted.selection.character != identity.id
            || trusted.selection.expected_role_revision != historical.revision()
            || historical.revision() != BEFORE_REVISION
        {
            return Err(E::WrongScope);
        }
        if trusted.town != 38
            || trusted.area != 0
            || trusted.entry_revision != 0
            || !trusted.ready
            || !trusted.no_active_run
        {
            return Err(E::WrongGate);
        }
        let (after, expected) = self.derive(historical_bytes, identity)?;
        if after.historical_terminal() != historical {
            return Err(E::UnsupportedState);
        }
        if request != expected {
            return Err(E::WrongRequest);
        }
        let after_bytes = self.encode(&after)?;
        if self.decode(&after_bytes, identity, AFTER_REVISION)? != after {
            return Err(E::NonCanonicalPayload);
        }
        Ok(PendingNativePinnedJob9TownMove {
            trusted,
            request,
            after,
            after_bytes,
        })
    }

    pub fn revalidate(
        &self,
        historical_bytes: &[u8],
        historical: &ValidatedNativePinnedJob9TutorialPayload,
        trusted: TrustedNativeJob9TownMove,
        request: StarterMoveRequest,
        pending: &PendingNativePinnedJob9TownMove,
    ) -> Result<(), NativePinnedJob9TownMoveError> {
        use NativePinnedJob9TownMoveError as E;
        if &self.plan(historical_bytes, historical, trusted, request)? != pending {
            return Err(E::WrongRequest);
        }
        Ok(())
    }

    /// Canonical role codec, not proof of a current Town session by itself.
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        role_revision: u64,
    ) -> Result<ValidatedNativePinnedJob9TownMove, NativePinnedJob9TownMoveError> {
        use NativePinnedJob9TownMoveError as E;
        if !(HEADER + 4..=MAX_NATIVE_PINNED_JOB9_TOWN_MOVE_BYTES).contains(&bytes.len())
            || &bytes[..4] != b"NTW1"
            || role_revision != AFTER_REVISION
            || read_u64(bytes, 4)? != self.generation.get()
            || read_u64(bytes, 12)? != AFTER_REVISION
            || bytes[39] != 0
        {
            return Err(E::InvalidPayload);
        }
        let len = usize::try_from(read_u32(bytes, 20)?).map_err(|_| E::InvalidPayload)?;
        let end = HEADER.checked_add(len).ok_or(E::InvalidPayload)?;
        if end.checked_add(4) != Some(bytes.len()) || read_u32(bytes, end)? != crc32(&bytes[..end])
        {
            return Err(E::InvalidPayload);
        }
        let (value, request) = self.derive(&bytes[HEADER..end], identity)?;
        if read_u64(bytes, 24)? != request.local_id.get()
            || read_u32(bytes, 32)? != SHOULDER
            || bytes[36] != StarterWearSlot::Shoulder.actor_slot()
            || bytes[37..39] != BAG_CELL.to_le_bytes()
            || self.encode(&value)?.as_slice() != bytes
        {
            return Err(E::NonCanonicalPayload);
        }
        Ok(value)
    }
}

fn read_u32(bytes: &[u8], at: usize) -> Result<u32, NativePinnedJob9TownMoveError> {
    let end = at
        .checked_add(4)
        .ok_or(NativePinnedJob9TownMoveError::InvalidPayload)?;
    let raw = bytes
        .get(at..end)
        .ok_or(NativePinnedJob9TownMoveError::InvalidPayload)?;
    Ok(u32::from_le_bytes(raw.try_into().map_err(|_| {
        NativePinnedJob9TownMoveError::InvalidPayload
    })?))
}

fn read_u64(bytes: &[u8], at: usize) -> Result<u64, NativePinnedJob9TownMoveError> {
    let end = at
        .checked_add(8)
        .ok_or(NativePinnedJob9TownMoveError::InvalidPayload)?;
    let raw = bytes
        .get(at..end)
        .ok_or(NativePinnedJob9TownMoveError::InvalidPayload)?;
    Ok(u64::from_le_bytes(raw.try_into().map_err(|_| {
        NativePinnedJob9TownMoveError::InvalidPayload
    })?))
}
