//! Original C19 count0/list0 ordinary-material drag, only four production-verified templates.
//! No client routing, warehouse, reward, attribute mutation or persistence.
use crate::{
    Character, ExpectedNativeSlot, NativeBagError, NativeMoveOutcome, NativeMoveRequest,
    NativeSortEvidence, SeriaOffer, SeriaTab,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeMaterialDragRequest {
    pub source_list: u8,
    pub destination_list: u8,
    pub movement: NativeMoveRequest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDragTripleEvidence {
    Unknown,
    ExtendedOrUnsupported,
    ConfirmedExact,
}

/// Exact original source and target tuple identities and absence of unmodeled fields.
/// Trusted host must independently verify the whole container (not just two visible rows).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeMaterialDragProof {
    pub source: ExpectedNativeSlot,
    pub destination: ExpectedNativeSlot,
    pub metadata: NativeSortEvidence,
    pub references: NativeSortEvidence,
    pub unknown_container_fields: NativeSortEvidence,
    pub source_triple: NativeDragTripleEvidence,
    pub destination_triple: NativeDragTripleEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeMaterialDragError {
    UnsupportedRequest,
    EvidenceRequired,
    Bag(NativeBagError),
}
impl From<NativeBagError> for NativeMaterialDragError {
    fn from(error: NativeBagError) -> Self {
        Self::Bag(error)
    }
}

impl NativeMaterialDragRequest {
    pub fn validate_shape(self) -> Result<(), NativeMaterialDragError> {
        if self.source_list != 0 || self.destination_list != 0 || self.movement.quantity != 0 {
            return Err(NativeMaterialDragError::UnsupportedRequest);
        }
        if self.movement.source.slot == self.movement.destination.slot {
            return Err(NativeBagError::SameSlot.into());
        }
        if self.movement.source.identity.is_none() || self.movement.destination.identity.is_none() {
            return Err(NativeBagError::IdentityMismatch.into());
        }
        Ok(())
    }
}

impl NativeMaterialDragProof {
    pub fn validates(self, request: NativeMaterialDragRequest) -> bool {
        self.source == request.movement.source
            && self.destination == request.movement.destination
            && self.metadata == NativeSortEvidence::ConfirmedAbsent
            && self.references == NativeSortEvidence::ConfirmedAbsent
            && self.unknown_container_fields == NativeSortEvidence::ConfirmedAbsent
            && self.source_triple == NativeDragTripleEvidence::ConfirmedExact
            && self.destination_triple == NativeDragTripleEvidence::ConfirmedExact
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeMaterialDragPlan {
    pub merged: bool,
    pub outcome: NativeMoveOutcome,
    replacement: Character,
}
impl NativeMaterialDragPlan {
    pub fn replacement(&self) -> &Character {
        &self.replacement
    }
}

/// Pure candidate. A bounded transfer reuses the existing positive-count recipe; if the target
/// is already at cap, the original whole-slot swap fallback is used with move_value=0.
pub fn plan_native_material_drag(
    character: &Character,
    request: NativeMaterialDragRequest,
    proof: NativeMaterialDragProof,
) -> Result<NativeMaterialDragPlan, NativeMaterialDragError> {
    request.validate_shape()?;
    if !proof.validates(request) {
        return Err(NativeMaterialDragError::EvidenceRequired);
    }
    let bag = character.native_bag().ok_or(NativeBagError::MissingState)?;
    bag.verify_inventory(character.inventory())?;
    let movement = request.movement;
    let from = movement.source.slot;
    let to = movement.destination.slot;
    let legal = 121..=152 + bag.extra_slots();
    if !legal.contains(&from) || !legal.contains(&to) {
        return Err(NativeBagError::InvalidSlot.into());
    }
    if bag.locked_slots().any(|s| s == from || s == to) {
        return Err(NativeBagError::LockedSlot.into());
    }
    let source = bag.slot_identity(from).ok_or(NativeBagError::EmptySlots)?;
    let target = bag.slot_identity(to).ok_or(NativeBagError::EmptySlots)?;
    if Some(source) != movement.source.identity || Some(target) != movement.destination.identity {
        return Err(NativeBagError::IdentityMismatch.into());
    }
    if source.item != target.item || source.instance.is_some() || target.instance.is_some() {
        return Err(NativeBagError::DifferentItems.into());
    }
    let id = u32::try_from(source.item.get()).map_err(|_| NativeBagError::UnsupportedItem)?;
    // Exact C# production oracle: only these four recognized ordinary material templates.
    if !matches!(id, 2680313 | 2680314 | 2680328 | 2680329) {
        return Err(NativeBagError::UnsupportedItem.into());
    }
    let offer = SeriaOffer::lookup(id).map_err(|_| NativeBagError::UnsupportedItem)?;
    if offer.tab != SeriaTab::Material || offer.stack_limit != 1000 {
        return Err(NativeBagError::UnsupportedItem.into());
    }
    if source.quantity == 0 || source.quantity > offer.stack_limit || target.quantity == 0 {
        return Err(NativeBagError::InvalidQuantity.into());
    }
    let room = offer
        .stack_limit
        .checked_sub(target.quantity)
        .ok_or(NativeBagError::StackLimit)?;
    let amount =
        u32::try_from(source.quantity.min(room)).map_err(|_| NativeBagError::InvalidQuantity)?;
    // Existing planner preserves exact C# remove-both, append source remainder and destination
    // order for positive moves, and existing swap behavior for a full target.
    let mut replacement = character.clone();
    let outcome = replacement.move_native_bag(NativeMoveRequest {
        quantity: amount,
        ..movement
    })?;
    Ok(NativeMaterialDragPlan {
        merged: amount > 0,
        outcome,
        replacement,
    })
}
