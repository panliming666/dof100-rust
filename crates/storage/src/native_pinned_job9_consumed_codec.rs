//! NTD1 closed canonical consumed-starter role evidence, not a real account
//! balance, grant, persisted receipt, authentication token or commit.
use crate::{
    native_birth_codec::crc32,
    native_pinned_job9_starter_disassembly::{
        NativeJob9StarterDisassemblyPlan, StarterDisassemblyMaterialDelta,
    },
    native_pinned_job9_town_move_codec::{
        MAX_NATIVE_PINNED_JOB9_TOWN_MOVE_BYTES, NativePinnedJob9TownMoveCodec,
        NativePinnedJob9TownMoveError, ValidatedNativePinnedJob9TownMove,
    },
};
use dof100_domain::{
    native_birth_item_ledger::{BirthEquipmentInstance, BirthEquipmentPosition as Position},
    native_disassembly_activity::{ClosedDisassemblyActivityWitness, DisassemblyActivityStamp},
    native_pinned_roster::NativePinnedRosterMember,
    native_shared_materials::{SharedMaterialKind, SharedMaterialScope},
    native_starter_equipment::StarterWearSlot,
};
use std::num::NonZeroU64;

const HEADER: usize = 72;
const ROLE_REVISION: u64 = 26;
const ASSET_REVISION: u64 = 2;
const CONSUMED_ITEM: u32 = 400180181;
const CONSUMED_SLOT: u16 = 9;
pub const MAX_NATIVE_PINNED_JOB9_CONSUMED_BYTES: usize =
    MAX_NATIVE_PINNED_JOB9_TOWN_MOVE_BYTES + HEADER + 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9ConsumedError {
    Move(NativePinnedJob9TownMoveError),
    WrongActivity,
    InvalidPlan,
    InvalidReceipt,
    InvalidPayload,
    NonCanonicalPayload,
}

/// Historical event evidence. The revision stamps and deltas never
/// represent the account's current material quantities.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStarterConsumedReceiptEvidence {
    pub material_before: SharedMaterialScope,
    pub material_after: SharedMaterialScope,
    pub activity: DisassemblyActivityStamp,
    pub earned: [StarterDisassemblyMaterialDelta; 2],
}

/// Current five-item *candidate* decoded from exactly one immutable NTW1
/// predecessor and a consumed-instance receipt. No second live asset view.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9Consumed {
    prior: ValidatedNativePinnedJob9TownMove,
    prior_bytes: Vec<u8>,
    remaining: [BirthEquipmentInstance; 5],
    consumed: BirthEquipmentInstance,
    receipt: NativeStarterConsumedReceiptEvidence,
}

impl ValidatedNativePinnedJob9Consumed {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.prior.identity()
    }

    pub fn revision(&self) -> u64 {
        ROLE_REVISION
    }

    pub fn asset_revision(&self) -> u64 {
        ASSET_REVISION
    }

    pub fn remaining(&self) -> &[BirthEquipmentInstance; 5] {
        &self.remaining
    }

    pub fn consumed(&self) -> BirthEquipmentInstance {
        self.consumed
    }

    pub fn next_instance(&self) -> NonZeroU64 {
        self.prior.live_starter().next_instance()
    }

    /// Immutable proof for revalidation, not current equipment.
    pub fn historical_move(&self) -> &ValidatedNativePinnedJob9TownMove {
        &self.prior
    }

    pub fn historical_bytes(&self) -> &[u8] {
        &self.prior_bytes
    }

    pub fn receipt_evidence(&self) -> NativeStarterConsumedReceiptEvidence {
        self.receipt
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativePinnedJob9Consumed {
    current: ValidatedNativePinnedJob9Consumed,
    bytes: Vec<u8>,
}

impl PreparedNativePinnedJob9Consumed {
    pub fn current(&self) -> &ValidatedNativePinnedJob9Consumed {
        &self.current
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

pub struct NativePinnedJob9ConsumedCodec {
    generation: NonZeroU64,
    moved: NativePinnedJob9TownMoveCodec,
}

impl NativePinnedJob9ConsumedCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9ConsumedError> {
        use NativePinnedJob9ConsumedError as E;
        Ok(Self {
            generation,
            moved: NativePinnedJob9TownMoveCodec::new(generation, profile_id).map_err(E::Move)?,
        })
    }

    fn derive(
        &self,
        prior_bytes: &[u8],
        identity: &NativePinnedRosterMember,
        cube_quantity: u32,
        before_revision: u64,
        after_revision: u64,
        activity: DisassemblyActivityStamp,
    ) -> Result<ValidatedNativePinnedJob9Consumed, NativePinnedJob9ConsumedError> {
        use NativePinnedJob9ConsumedError as E;
        if !(5..=10).contains(&cube_quantity)
            || before_revision.checked_add(1) != Some(after_revision)
        {
            return Err(E::InvalidReceipt);
        }
        if activity.realm != identity.realm
            || activity.stage != dof100_domain::content_stage::ContentStage::Level100
            || activity.revision > i64::MAX as u64
        {
            return Err(E::WrongActivity);
        }
        let prior = self
            .moved
            .decode(prior_bytes, identity, 25)
            .map_err(E::Move)?;
        let live = prior.live_starter();
        let consumed = live
            .instances()
            .iter()
            .find(|row| row.position == Position::Bag(CONSUMED_SLOT))
            .copied()
            .ok_or(E::InvalidReceipt)?;
        if consumed.local_id != prior.movement().local_id
            || prior.movement().from != Position::Worn(StarterWearSlot::Shoulder)
            || prior.movement().to != Position::Bag(CONSUMED_SLOT)
            || consumed.item.get() != u64::from(CONSUMED_ITEM)
            || consumed.quantity != 1
            || consumed.locked
            || consumed.current_durability != 32
            || live.scope().revision.checked_add(1) != Some(ASSET_REVISION)
            || prior.revision().checked_add(1) != Some(ROLE_REVISION)
            || live.next_instance().get() <= consumed.local_id.get()
        {
            return Err(E::InvalidReceipt);
        }
        let remaining: [BirthEquipmentInstance; 5] = live
            .instances()
            .iter()
            .filter(|row| row.local_id != consumed.local_id)
            .copied()
            .collect::<Vec<_>>()
            .try_into()
            .map_err(|_| E::InvalidReceipt)?;
        if remaining
            .iter()
            .any(|row| !matches!(row.position, Position::Worn(_)))
        {
            return Err(E::InvalidReceipt);
        }
        Ok(ValidatedNativePinnedJob9Consumed {
            prior,
            prior_bytes: prior_bytes.to_vec(),
            remaining,
            consumed,
            receipt: NativeStarterConsumedReceiptEvidence {
                material_before: SharedMaterialScope {
                    realm: identity.realm,
                    owner: identity.owner,
                    revision: before_revision,
                },
                material_after: SharedMaterialScope {
                    realm: identity.realm,
                    owner: identity.owner,
                    revision: after_revision,
                },
                activity,
                earned: [
                    StarterDisassemblyMaterialDelta {
                        kind: SharedMaterialKind::ColorlessCube,
                        quantity: cube_quantity,
                    },
                    StarterDisassemblyMaterialDelta {
                        kind: SharedMaterialKind::CommonSoul,
                        quantity: 1,
                    },
                ],
            },
        })
    }

    fn encode(
        &self,
        current: &ValidatedNativePinnedJob9Consumed,
    ) -> Result<Vec<u8>, NativePinnedJob9ConsumedError> {
        use NativePinnedJob9ConsumedError as E;
        let len = u32::try_from(current.prior_bytes.len()).map_err(|_| E::InvalidPayload)?;
        let mut out = Vec::with_capacity(HEADER + current.prior_bytes.len() + 4);
        out.extend_from_slice(b"NTD1");
        out.extend_from_slice(&self.generation.get().to_le_bytes());
        out.extend_from_slice(&ROLE_REVISION.to_le_bytes());
        out.extend_from_slice(&ASSET_REVISION.to_le_bytes());
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&current.consumed.local_id.get().to_le_bytes());
        out.extend_from_slice(&CONSUMED_ITEM.to_le_bytes());
        out.extend_from_slice(&CONSUMED_SLOT.to_le_bytes());
        out.push(u8::try_from(current.receipt.earned[0].quantity).map_err(|_| E::InvalidReceipt)?);
        out.push(0);
        out.extend_from_slice(&current.receipt.material_before.revision.to_le_bytes());
        out.extend_from_slice(&current.receipt.material_after.revision.to_le_bytes());
        out.extend_from_slice(&current.receipt.activity.revision.to_le_bytes());
        out.extend_from_slice(&current.prior_bytes);
        let crc = crc32(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        Ok(out)
    }

    /// Only from a sealed exact original earned candidate and an independently
    /// verified complete closed activity witness. No persisted account balances
    /// or session tokens. The caller still has to revalidate every authority and
    /// commit role/account/world atomically; this function cannot do so.
    pub fn prepare(
        &self,
        pending: &NativeJob9StarterDisassemblyPlan,
        activity: &ClosedDisassemblyActivityWitness,
        expected_activity: DisassemblyActivityStamp,
    ) -> Result<PreparedNativePinnedJob9Consumed, NativePinnedJob9ConsumedError> {
        use NativePinnedJob9ConsumedError as E;
        if activity.stamp() != expected_activity {
            return Err(E::WrongActivity);
        }
        let role = pending.role_after();
        let current = self.derive(
            role.historical_bytes(),
            role.identity(),
            pending.earned()[0].quantity,
            pending.materials_before().scope().revision,
            pending.materials_after().scope().revision,
            expected_activity,
        )?;
        if current.historical_move() != role.historical_move()
            || current.consumed() != role.consumed()
            || current.remaining() != role.remaining()
            || current.next_instance() != role.next_instance()
            || current.asset_revision() != role.asset_revision()
            || current.revision() != role.revision()
            || current.receipt.material_before != pending.materials_before().scope()
            || current.receipt.material_after != pending.materials_after().scope()
            || &current.receipt.earned != pending.earned()
        {
            return Err(E::InvalidPlan);
        }
        let bytes = self.encode(&current)?;
        if self.decode(&bytes, role.identity(), ROLE_REVISION)? != current {
            return Err(E::NonCanonicalPayload);
        }
        Ok(PreparedNativePinnedJob9Consumed { current, bytes })
    }

    /// Canonical role evidence only. Later account activity/material revisions
    /// may change; this historical event does not itself authorize any grant.
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        role_revision: u64,
    ) -> Result<ValidatedNativePinnedJob9Consumed, NativePinnedJob9ConsumedError> {
        use NativePinnedJob9ConsumedError as E;
        if !(HEADER + 4..=MAX_NATIVE_PINNED_JOB9_CONSUMED_BYTES).contains(&bytes.len())
            || &bytes[..4] != b"NTD1"
            || role_revision != ROLE_REVISION
            || u64::from_le_bytes(read(bytes, 4)?) != self.generation.get()
            || u64::from_le_bytes(read(bytes, 12)?) != ROLE_REVISION
            || u64::from_le_bytes(read(bytes, 20)?) != ASSET_REVISION
            || u32::from_le_bytes(read(bytes, 40)?) != CONSUMED_ITEM
            || u16::from_le_bytes(read(bytes, 44)?) != CONSUMED_SLOT
            || bytes[47] != 0
        {
            return Err(E::InvalidPayload);
        }
        let len =
            usize::try_from(u32::from_le_bytes(read(bytes, 28)?)).map_err(|_| E::InvalidPayload)?;
        let end = HEADER.checked_add(len).ok_or(E::InvalidPayload)?;
        if end.checked_add(4) != Some(bytes.len())
            || u32::from_le_bytes(read(bytes, end)?) != crc32(&bytes[..end])
        {
            return Err(E::InvalidPayload);
        }
        let current = self.derive(
            &bytes[HEADER..end],
            identity,
            u32::from(bytes[46]),
            u64::from_le_bytes(read(bytes, 48)?),
            u64::from_le_bytes(read(bytes, 56)?),
            DisassemblyActivityStamp {
                realm: identity.realm,
                stage: dof100_domain::content_stage::ContentStage::Level100,
                revision: u64::from_le_bytes(read(bytes, 64)?),
            },
        )?;
        if u64::from_le_bytes(read(bytes, 32)?) != current.consumed.local_id.get()
            || self.encode(&current)?.as_slice() != bytes
        {
            return Err(E::NonCanonicalPayload);
        }
        Ok(current)
    }
}

fn read<const N: usize>(bytes: &[u8], at: usize) -> Result<[u8; N], NativePinnedJob9ConsumedError> {
    use NativePinnedJob9ConsumedError as E;
    let end = at.checked_add(N).ok_or(E::InvalidPayload)?;
    bytes
        .get(at..end)
        .ok_or(E::InvalidPayload)?
        .try_into()
        .map_err(|_| E::InvalidPayload)
}
