//! Closed earned-material candidate for the source-proven job9 starter C26.
//! Not a persisted NTD1 codec, active handler, general credit API or ACK.
//! The same role/account/world authority must commit all side effects later.
use crate::{
    native_pinned_job9_town_move_codec::{
        NativePinnedJob9TownMoveCodec, NativePinnedJob9TownMoveError,
        ValidatedNativePinnedJob9TownMove,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use dof100_domain::{
    native_birth_item_ledger::{BirthEquipmentInstance, BirthEquipmentPosition as Position},
    native_pinned_roster::NativePinnedRosterMember,
    native_shared_materials::{
        SHARED_MATERIAL_MAX, SharedMaterialBalances, SharedMaterialError, SharedMaterialKind,
        SharedMaterialScope,
    },
    native_starter_equipment::StarterWearSlot,
};
use std::num::NonZeroU64;

/// Exact supported ordinary C26 fixture: list0, tool=FFFF, NPC11,
/// count1, actual bag9. No tool, self-machine or other equipment route.
pub const STARTER_DISASSEMBLY_C26_BODY: [u8; 10] = [0, 255, 255, 11, 0, 0, 0, 1, 9, 0];

/// Host/repository description of already current original selected role
/// and source-proven C36 Town40/1 disassembly context. Not client authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedNativeStarterDisassembly {
    pub selection: NativePinnedLiveSelection,
    pub selection_generation: NonZeroU64,
    pub expected_material_scope: SharedMaterialScope,
    pub entry_revision: u64,
    pub town: u16,
    pub area: u16,
    pub npc: u32,
    pub ready: bool,
    pub no_active_run: bool,
    pub area_report_confirmed: bool,
    pub source_unlocked: bool,
    pub crystal_slot_unlocked: bool,
    pub soul_slot_unlocked: bool,
}

/// A result from the server's trusted randomness source, not a client field.
/// The exact actual oracle observed 9; original reward range is 5..=10.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedStarterDisassemblyRoll {
    pub colorless_quantity: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeStarterDisassemblyError {
    TownMove(NativePinnedJob9TownMoveError),
    Material(SharedMaterialError),
    WrongScope,
    WrongGate,
    WrongRequest,
    UnverifiedState,
    Locked,
    InvalidRoll,
    Overflow,
    RevisionOverflow,
    StalePlan,
}

/// Receipt-shaped descriptive deltas only; no balance or authority to send
/// a wire response. A future repository must emit only after actual commit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterDisassemblyMaterialDelta {
    pub kind: SharedMaterialKind,
    pub quantity: u32,
}

/// The original other observations are required in the eventual authoritative
/// commit even though this pure candidate cannot resolve their active status.
/// Do not silently skip Pass17 or Journey389, or award epic pieces/extra items
/// absent the exact source. No activity credit is performed here.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequiredStarterDisassemblyActivityResolution {
    pub battle_pass_fact_type: u32,
    pub accepted_input_count: u32,
    pub journey_activity: u32,
}

/// The five remaining current equipment instances and spent identity.
/// The historical NTW1 is immutably retained as provenance, never another
/// current six-item bag. No account material pool lives inside this role.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9ConsumedStarterCandidate {
    prior: ValidatedNativePinnedJob9TownMove,
    prior_bytes: Vec<u8>,
    remaining: [BirthEquipmentInstance; 5],
    consumed: BirthEquipmentInstance,
    next_instance: NonZeroU64,
    asset_revision: u64,
    role_revision: u64,
}

impl NativeJob9ConsumedStarterCandidate {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.prior.identity()
    }

    pub fn revision(&self) -> u64 {
        self.role_revision
    }

    pub fn asset_revision(&self) -> u64 {
        self.asset_revision
    }

    pub fn remaining(&self) -> &[BirthEquipmentInstance; 5] {
        &self.remaining
    }

    pub fn consumed(&self) -> BirthEquipmentInstance {
        self.consumed
    }

    pub fn next_instance(&self) -> NonZeroU64 {
        self.next_instance
    }

    /// Immutable provenance, not a current equipment or material view.
    pub fn historical_move(&self) -> &ValidatedNativePinnedJob9TownMove {
        &self.prior
    }

    pub fn historical_bytes(&self) -> &[u8] {
        &self.prior_bytes
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9StarterDisassemblyPlan {
    trusted: TrustedNativeStarterDisassembly,
    roll: TrustedStarterDisassemblyRoll,
    role_after: NativeJob9ConsumedStarterCandidate,
    materials_before: SharedMaterialBalances,
    materials_after: SharedMaterialBalances,
    earned: [StarterDisassemblyMaterialDelta; 2],
}

impl NativeJob9StarterDisassemblyPlan {
    pub fn role_after(&self) -> &NativeJob9ConsumedStarterCandidate {
        &self.role_after
    }

    pub fn materials_before(&self) -> &SharedMaterialBalances {
        &self.materials_before
    }

    pub fn materials_after(&self) -> &SharedMaterialBalances {
        &self.materials_after
    }

    pub fn earned(&self) -> &[StarterDisassemblyMaterialDelta; 2] {
        &self.earned
    }

    pub fn required_activity_resolution(&self) -> RequiredStarterDisassemblyActivityResolution {
        RequiredStarterDisassemblyActivityResolution {
            battle_pass_fact_type: 17,
            accepted_input_count: 1,
            journey_activity: 389,
        }
    }
}

/// Prepare the exact original earned asset *candidate* only. The caller must
/// independently own selection/role bytes/materials/NPC/locks/RNG, resolve
/// all original activity side effects and revalidate under one actual realm
/// transaction. This API performs no persistence or real grants.
pub fn plan_native_job9_starter_disassembly(
    codec: &NativePinnedJob9TownMoveCodec,
    before_bytes: &[u8],
    before: &ValidatedNativePinnedJob9TownMove,
    materials: &SharedMaterialBalances,
    trusted: TrustedNativeStarterDisassembly,
    request: &[u8],
    roll: TrustedStarterDisassemblyRoll,
) -> Result<NativeJob9StarterDisassemblyPlan, NativeStarterDisassemblyError> {
    use NativeStarterDisassemblyError as E;
    let identity = before.identity();
    let scope = materials.scope();
    if (
        identity.realm,
        identity.owner,
        identity.id,
        before.revision(),
    ) != (
        trusted.selection.realm,
        trusted.selection.owner,
        trusted.selection.character,
        trusted.selection.expected_role_revision,
    ) || before.revision() != 25
        || scope.realm != identity.realm
        || scope.owner != identity.owner
        || scope != trusted.expected_material_scope
    {
        return Err(E::WrongScope);
    }
    if trusted.town != 40
        || trusted.area != 1
        || trusted.npc != 11
        || trusted.entry_revision != 0
        || !trusted.ready
        || !trusted.no_active_run
        || !trusted.area_report_confirmed
    {
        return Err(E::WrongGate);
    }
    if request != STARTER_DISASSEMBLY_C26_BODY {
        return Err(E::WrongRequest);
    }
    if !(5..=10).contains(&roll.colorless_quantity) {
        return Err(E::InvalidRoll);
    }
    if !trusted.source_unlocked || !trusted.crystal_slot_unlocked || !trusted.soul_slot_unlocked {
        return Err(E::Locked);
    }
    if codec
        .decode(before_bytes, identity, before.revision())
        .map_err(E::TownMove)?
        != *before
    {
        return Err(E::UnverifiedState);
    }
    let live = before.live_starter();
    let consumed = live
        .instances()
        .iter()
        .find(|row| row.position == Position::Bag(9))
        .copied()
        .ok_or(E::UnverifiedState)?;
    if consumed.item.get() != 400180181
        || consumed.quantity != 1
        || consumed.current_durability != 32
        || consumed.locked
        || before.movement().local_id != consumed.local_id
        || before.movement().from != Position::Worn(StarterWearSlot::Shoulder)
        || before.movement().to != Position::Bag(9)
        || live.scope().revision != 1
    {
        return Err(E::UnverifiedState);
    }
    let remaining: [BirthEquipmentInstance; 5] = live
        .instances()
        .iter()
        .filter(|row| row.local_id != consumed.local_id)
        .copied()
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| E::UnverifiedState)?;
    if remaining
        .iter()
        .any(|row| !matches!(row.position, Position::Worn(_)))
        || live.next_instance().get() <= consumed.local_id.get()
    {
        return Err(E::UnverifiedState);
    }
    let earned = [
        StarterDisassemblyMaterialDelta {
            kind: SharedMaterialKind::ColorlessCube,
            quantity: roll.colorless_quantity,
        },
        StarterDisassemblyMaterialDelta {
            kind: SharedMaterialKind::CommonSoul,
            quantity: 1,
        },
    ];
    let mut rows = materials.rows();
    for grant in earned {
        let row = rows
            .iter_mut()
            .find(|row| row.item == grant.kind.item())
            .ok_or(E::UnverifiedState)?;
        row.quantity = row
            .quantity
            .checked_add(u64::from(grant.quantity))
            .filter(|&value| value <= u64::from(SHARED_MATERIAL_MAX))
            .ok_or(E::Overflow)?;
    }
    let material_revision = scope.revision.checked_add(1).ok_or(E::RevisionOverflow)?;
    let materials_after = SharedMaterialBalances::restore_complete(
        SharedMaterialScope {
            revision: material_revision,
            ..scope
        },
        &rows,
    )
    .map_err(E::Material)?;
    Ok(NativeJob9StarterDisassemblyPlan {
        trusted,
        roll,
        role_after: NativeJob9ConsumedStarterCandidate {
            prior: before.clone(),
            prior_bytes: before_bytes.to_vec(),
            remaining,
            consumed,
            next_instance: live.next_instance(),
            asset_revision: live
                .scope()
                .revision
                .checked_add(1)
                .ok_or(E::RevisionOverflow)?,
            role_revision: before
                .revision()
                .checked_add(1)
                .ok_or(E::RevisionOverflow)?,
        },
        materials_before: materials.clone(),
        materials_after,
        earned,
    })
}

/// An eventual commit must use the original generated roll, not roll again
/// on a stale/replayed request. Equality includes independent selection
/// generation, full role and full account pool snapshot.
pub fn revalidate_native_job9_starter_disassembly(
    codec: &NativePinnedJob9TownMoveCodec,
    before_bytes: &[u8],
    before: &ValidatedNativePinnedJob9TownMove,
    materials: &SharedMaterialBalances,
    trusted: TrustedNativeStarterDisassembly,
    request: &[u8],
    pending: &NativeJob9StarterDisassemblyPlan,
) -> Result<(), NativeStarterDisassemblyError> {
    use NativeStarterDisassemblyError as E;
    if &plan_native_job9_starter_disassembly(
        codec,
        before_bytes,
        before,
        materials,
        trusted,
        request,
        pending.roll,
    )? != pending
    {
        return Err(E::StalePlan);
    }
    Ok(())
}
